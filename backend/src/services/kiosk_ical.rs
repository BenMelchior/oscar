//! External iCal calendars (`calendars.kind = 'ical'`): fetch, parse, cache, and serve events to
//! kiosk displays and the overview widget. Calendar rows themselves are managed by
//! `CalendarService`; this service owns the feed cache and the kiosk display links.

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use std::collections::HashSet;
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::services::calendar_window::{
    apply_calendar_window_to_tagged, CalendarWindowConfig, CalendarWindowMode,
};
use crate::services::ics;
use crate::services::kiosk_display::{
    KioskCalendarWindowMode, KioskDisplayIcalFeedDetail, KioskDisplayIcalFeedInput,
    KioskDisplaySettings,
};
use crate::services::user_preferences::UserOverviewCalendarPreferences;

const FETCH_HORIZON_DAYS: i64 = 30;
const HTTP_TIMEOUT_SECS: u64 = 30;
/// Largest feed body kept in the cache (mirrors the CalDAV client bound).
const MAX_FEED_BYTES: usize = 8 * 1024 * 1024;
/// iCal calendars not linked to any kiosk display are refreshed this often for the web page.
const UNLINKED_REFRESH_SECS: i64 = 900;

fn is_blocked_ipv6(v6: std::net::Ipv6Addr) -> bool {
    // IPv4-mapped / -compatible addresses are judged by the IPv4 rules.
    if let Some(v4) = v6.to_ipv4_mapped() {
        return is_blocked_target_ip(std::net::IpAddr::V4(v4));
    }
    if v6.is_loopback() || v6.is_unspecified() || v6.is_multicast() {
        return true;
    }
    let seg = v6.segments();
    // NAT64 (64:ff9b::/96) embeds an IPv4 address in the last 32 bits.
    if seg[0] == 0x0064 && seg[1] == 0xff9b && seg[2..6].iter().all(|s| *s == 0) {
        let o = v6.octets();
        return is_blocked_target_ip(std::net::IpAddr::V4(std::net::Ipv4Addr::new(
            o[12], o[13], o[14], o[15],
        )));
    }
    // unique-local fc00::/7, link-local fe80::/10, documentation 2001:db8::/32
    (seg[0] & 0xfe00) == 0xfc00
        || (seg[0] & 0xffc0) == 0xfe80
        || (seg[0] == 0x2001 && seg[1] == 0x0db8)
}

fn is_blocked_target_ip(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(v4) => {
            let o = v4.octets();
            v4.is_private()
                || v4.is_loopback()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_broadcast()
                || v4.is_multicast()
                || v4.is_documentation()
                || o[0] == 0
                // 100.64.0.0/10 carrier-grade NAT (also Tailscale and cloud metadata proxies)
                || (o[0] == 100 && (o[1] & 0xc0) == 64)
                // 192.0.0.0/24 IETF protocol assignments, 198.18.0.0/15 benchmarking
                || (o[0] == 192 && o[1] == 0 && o[2] == 0)
                || (o[0] == 198 && (o[1] & 0xfe) == 18)
                // 240.0.0.0/4 reserved
                || o[0] >= 240
        }
        std::net::IpAddr::V6(v6) => is_blocked_ipv6(v6),
    }
}

fn parse_https_authority(url: &str) -> AppResult<(String, u16)> {
    let url = url.trim();
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| AppError::Validation("url must be a valid HTTPS URL".into()))?;
    if rest.is_empty() {
        return Err(AppError::Validation("url must be a valid HTTPS URL".into()));
    }

    let authority = rest.split(&['/', '?', '#'][..]).next().unwrap_or(rest);
    if authority.is_empty() {
        return Err(AppError::Validation("url must be a valid HTTPS URL".into()));
    }

    let (host, port) = if let Some(stripped) = authority.strip_prefix('[') {
        let end = stripped
            .find(']')
            .ok_or_else(|| AppError::Validation("url must be a valid HTTPS URL".into()))?;
        let port_part = stripped[end + 1..].split_once(':').map(|(_, p)| p);
        let host = format!("[{}]", &stripped[..end]);
        let port = port_part
            .map(|p| {
                p.parse::<u16>()
                    .map_err(|_| AppError::Validation("url must be a valid HTTPS URL".into()))
            })
            .transpose()?
            .unwrap_or(443);
        (host, port)
    } else if let Some((host, port_str)) = authority.rsplit_once(':') {
        if host.contains(':') {
            (authority.to_string(), 443)
        } else {
            let port = port_str
                .parse::<u16>()
                .map_err(|_| AppError::Validation("url must be a valid HTTPS URL".into()))?;
            (host.to_string(), port)
        }
    } else {
        (authority.to_string(), 443)
    };

    let host_lower = host.to_lowercase();
    if host_lower == "localhost"
        || host_lower.ends_with(".localhost")
        || host_lower.ends_with(".local")
    {
        return Err(AppError::Validation(
            "calendar URL must not target localhost".into(),
        ));
    }

    Ok((host, port))
}

/// Resolves the URL's host and returns its addresses, all of which are public. Fails when the
/// host cannot be resolved or any address is private. The caller connects to exactly these
/// addresses, so a second DNS lookup cannot return a different (internal) one.
async fn resolve_public_addrs(url: &str) -> AppResult<(String, Vec<std::net::SocketAddr>)> {
    let (host, port) = parse_https_authority(url)?;

    let ip_literal = host
        .strip_prefix('[')
        .and_then(|h| h.strip_suffix(']'))
        .unwrap_or(host.as_str());
    if let Ok(ip) = ip_literal.parse::<std::net::IpAddr>() {
        if is_blocked_target_ip(ip) {
            return Err(AppError::Validation(
                "calendar URL must not point to a private network address".into(),
            ));
        }
        return Ok((host, vec![std::net::SocketAddr::new(ip, port)]));
    }

    let addrs: Vec<std::net::SocketAddr> = tokio::net::lookup_host((host.as_str(), port))
        .await
        .map_err(|e| AppError::Validation(format!("calendar URL host could not be resolved: {e}")))?
        .collect();
    if addrs.is_empty() {
        return Err(AppError::Validation(
            "calendar URL host could not be resolved".into(),
        ));
    }
    if addrs.iter().any(|a| is_blocked_target_ip(a.ip())) {
        return Err(AppError::Validation(
            "calendar URL resolves to a private network address".into(),
        ));
    }
    Ok((host, addrs))
}

pub(crate) async fn assert_url_resolves_to_public_host(url: &str) -> AppResult<()> {
    resolve_public_addrs(url).await.map(|_| ())
}
pub(crate) const DEFAULT_FEED_ICON: &str = "calendar";

pub(crate) const ALLOWED_FEED_ICONS: &[&str] = &[
    "calendar",
    "calendar-days",
    "briefcase",
    "users",
    "home",
    "car",
    "plane",
    "heart",
    "stethoscope",
    "graduation-cap",
    "wrench",
    "flame",
    "star",
    "trophy",
    "party-popper",
    "map-pin",
    "clock",
];

#[derive(Clone)]
pub struct KioskIcalService {
    pool: PgPool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KioskIcalEvent {
    pub id: String,
    /// UID of the stored VEVENT; recurring instances share it while `id` is unique per instance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uid: Option<String>,
    pub summary: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub start_at: DateTime<Utc>,
    pub end_at: DateTime<Utc>,
    pub all_day: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KioskIcalFeedListItem {
    pub id: Uuid,
    pub name: String,
    pub url: String,
    pub kind: String,
    pub color: String,
    pub icon: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub fetched_at: Option<DateTime<Utc>>,
    pub last_error: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KioskPublicCalendarFeed {
    pub feed_id: Uuid,
    pub name: String,
    pub color: String,
    pub icon: String,
    pub events: Vec<KioskIcalEvent>,
    pub fetched_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KioskCalendarsPayload {
    pub calendars: Vec<KioskPublicCalendarFeed>,
    pub settings: KioskCalendarPublicSettings,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KioskCalendarPublicSettings {
    pub calendar_column_width_percent: u8,
    pub calendar_window_mode: KioskCalendarWindowMode,
    pub calendar_window_days: i32,
    pub calendar_window_events: i32,
    pub min_refresh_interval_seconds: i32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverviewCalendarsPayload {
    pub calendars: Vec<KioskPublicCalendarFeed>,
    pub settings: OverviewCalendarPublicSettings,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverviewCalendarPublicSettings {
    pub calendar_window_mode: CalendarWindowMode,
    pub calendar_window_days: i32,
    pub calendar_window_events: i32,
}

/// `id, name, url, color, icon, created_at, updated_at, fetched_at, last_error` of an iCal
/// calendar joined with its feed cache.
type IcalAdminRow = (
    Uuid,
    String,
    String,
    String,
    String,
    DateTime<Utc>,
    DateTime<Utc>,
    Option<DateTime<Utc>>,
    Option<String>,
);

/// `feed_id, name, color, icon, fetched_at` of a feed shown on a kiosk board.
type FeedMeta = (Uuid, String, String, String, Option<DateTime<Utc>>);

#[derive(Debug, sqlx::FromRow)]
struct CacheRow {
    events: serde_json::Value,
    fetched_at: Option<DateTime<Utc>>,
    last_error: Option<String>,
}
impl KioskIcalService {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub fn clamp_refresh_interval(seconds: i32) -> i32 {
        seconds.clamp(60, 3600)
    }

    /// External calendars in the legacy feed shape, for the kiosk display admin page
    /// (`kiosk_displays:manage` holders need not have `calendars:manage`).
    pub async fn list_ical_for_kiosk_admin(&self) -> AppResult<Vec<KioskIcalFeedListItem>> {
        let rows: Vec<IcalAdminRow> = sqlx::query_as(
            r#"SELECT c.id, c.name, c.url, c.color, c.icon, c.created_at, c.updated_at,
                          k.fetched_at, k.last_error
                   FROM calendars c
                   LEFT JOIN kiosk_ical_feed_cache k ON k.feed_id = c.id
                   WHERE c.kind = 'ical'
                   ORDER BY c.name ASC"#,
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(
                |(id, name, url, color, icon, created_at, updated_at, fetched_at, last_error)| {
                    KioskIcalFeedListItem {
                        id,
                        name,
                        url,
                        kind: "ical".to_string(),
                        color,
                        icon,
                        created_at,
                        updated_at,
                        fetched_at,
                        last_error,
                    }
                },
            )
            .collect())
    }

    pub async fn list_display_feeds_admin(
        &self,
        display_id: Uuid,
    ) -> AppResult<Vec<KioskDisplayIcalFeedDetail>> {
        let rows: Vec<(Uuid, String, String, String, i32, i32)> = sqlx::query_as(
            r#"SELECT df.feed_id, c.name, c.color, c.icon, df.refresh_interval_seconds, df.sort_order
               FROM kiosk_display_ical_feeds df
               JOIN calendars c ON c.id = df.feed_id AND c.kind = 'ical'
               WHERE df.display_id = $1
               ORDER BY df.sort_order ASC, c.name ASC"#,
        )
        .bind(display_id)
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::new();
        for (feed_id, name, color, icon, refresh_interval_seconds, sort_order) in rows {
            let cache = self.get_cache_row(feed_id).await?;
            out.push(KioskDisplayIcalFeedDetail {
                feed_id,
                name,
                color,
                icon,
                refresh_interval_seconds,
                sort_order,
                fetched_at: cache.as_ref().and_then(|c| c.fetched_at),
                last_error: cache.as_ref().and_then(|c| c.last_error.clone()),
            });
        }
        Ok(out)
    }

    pub async fn set_display_feeds(
        &self,
        display_id: Uuid,
        feeds: &[KioskDisplayIcalFeedInput],
    ) -> AppResult<()> {
        let mut seen = HashSet::new();
        for f in feeds {
            if !seen.insert(f.feed_id) {
                return Err(AppError::Validation("duplicate feed in list".into()));
            }
        }
        let ids: Vec<Uuid> = feeds.iter().map(|f| f.feed_id).collect();

        let mut tx = self.pool.begin().await?;
        let known: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM calendars WHERE id = ANY($1) AND kind = 'ical'",
        )
        .bind(&ids)
        .fetch_one(&mut *tx)
        .await?;
        if known as usize != ids.len() {
            return Err(AppError::Validation("unknown feed id in list".into()));
        }
        sqlx::query("DELETE FROM kiosk_display_ical_feeds WHERE display_id = $1")
            .bind(display_id)
            .execute(&mut *tx)
            .await?;

        for f in feeds {
            let interval = Self::clamp_refresh_interval(f.refresh_interval_seconds);
            sqlx::query(
                r#"INSERT INTO kiosk_display_ical_feeds (display_id, feed_id, refresh_interval_seconds, sort_order)
                   VALUES ($1, $2, $3, $4)"#,
            )
            .bind(display_id)
            .bind(f.feed_id)
            .bind(interval)
            .bind(f.sort_order)
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;
        Ok(())
    }

    /// Feeds due for a refresh: display-linked ones by their shortest display interval, every
    /// other iCal calendar by `UNLINKED_REFRESH_SECS`.
    pub async fn list_stale_feeds(&self) -> AppResult<Vec<Uuid>> {
        let ids: Vec<Uuid> = sqlx::query_scalar(
            r#"SELECT c.id
               FROM calendars c
               LEFT JOIN kiosk_ical_feed_cache k ON k.feed_id = c.id
               LEFT JOIN (
                   SELECT feed_id, MIN(refresh_interval_seconds) AS interval_secs
                   FROM kiosk_display_ical_feeds
                   GROUP BY feed_id
               ) d ON d.feed_id = c.id
               WHERE c.kind = 'ical'
                 AND (k.fetched_at IS NULL
                      OR k.fetched_at < NOW() - (COALESCE(d.interval_secs, $1) * INTERVAL '1 second'))"#,
        )
        .bind(UNLINKED_REFRESH_SECS as i32)
        .fetch_all(&self.pool)
        .await?;

        Ok(ids)
    }

    pub async fn fetch_and_cache_feed(&self, feed_id: Uuid) -> AppResult<()> {
        let url: Option<String> =
            sqlx::query_scalar("SELECT url FROM calendars WHERE id = $1 AND kind = 'ical'")
                .bind(feed_id)
                .fetch_optional(&self.pool)
                .await?;

        let Some(url) = url else {
            return Err(AppError::NotFound("Calendar feed not found".into()));
        };

        match self.fetch_url(&url).await.and_then(|body| {
            let events = parse_ics_to_events(&body, FETCH_HORIZON_DAYS)?;
            Ok((body, events))
        }) {
            Ok((body, events)) => {
                let events_json = serde_json::to_value(&events)
                    .map_err(|e| AppError::Internal(format!("serialize events: {e}")))?;
                sqlx::query(
                    r#"INSERT INTO kiosk_ical_feed_cache (feed_id, events, raw_ics, fetched_at, last_error, last_error_at)
                       VALUES ($1, $2, $3, NOW(), NULL, NULL)
                       ON CONFLICT (feed_id) DO UPDATE SET
                         events = EXCLUDED.events,
                         raw_ics = EXCLUDED.raw_ics,
                         fetched_at = NOW(),
                         last_error = NULL,
                         last_error_at = NULL"#,
                )
                .bind(feed_id)
                .bind(events_json)
                .bind(&body)
                .execute(&self.pool)
                .await?;
                Ok(())
            }
            Err(e) => {
                let msg = e.to_string();
                sqlx::query(
                    r#"INSERT INTO kiosk_ical_feed_cache (feed_id, events, last_error, last_error_at)
                       VALUES ($1, '[]'::jsonb, $2, NOW())
                       ON CONFLICT (feed_id) DO UPDATE SET
                         last_error = EXCLUDED.last_error,
                         last_error_at = NOW()"#,
                )
                .bind(feed_id)
                .bind(&msg)
                .execute(&self.pool)
                .await?;
                Err(e)
            }
        }
    }

    /// Cached feed body of an iCal calendar (`None` until the first successful fetch), plus the
    /// cached 30-day event list as a fallback for feeds cached before `raw_ics` existed.
    pub async fn cached_feed(
        &self,
        calendar_id: Uuid,
    ) -> AppResult<Option<(Option<String>, Vec<KioskIcalEvent>)>> {
        // The raw body can be megabytes; only this path reads it.
        let row: Option<(Option<String>, serde_json::Value)> =
            sqlx::query_as("SELECT raw_ics, events FROM kiosk_ical_feed_cache WHERE feed_id = $1")
                .bind(calendar_id)
                .fetch_optional(&self.pool)
                .await?;
        let Some((raw_ics, events)) = row else {
            return Ok(None);
        };
        let events: Vec<KioskIcalEvent> = serde_json::from_value(events).unwrap_or_default();
        Ok(Some((raw_ics, events)))
    }

    pub async fn calendars_for_display(
        &self,
        display_id: Uuid,
        settings: &KioskDisplaySettings,
    ) -> AppResult<KioskCalendarsPayload> {
        let links: Vec<(Uuid, String, String, String, i32, i32)> = sqlx::query_as(
            r#"SELECT df.feed_id, c.name, c.color, c.icon, df.sort_order, df.refresh_interval_seconds
               FROM kiosk_display_ical_feeds df
               JOIN calendars c ON c.id = df.feed_id AND c.kind = 'ical'
               WHERE df.display_id = $1
               ORDER BY df.sort_order ASC, c.name ASC"#,
        )
        .bind(display_id)
        .fetch_all(&self.pool)
        .await?;

        let min_refresh = links
            .iter()
            .map(|(_, _, _, _, _, interval)| *interval)
            .min()
            .unwrap_or(60);

        let mut feed_meta: Vec<FeedMeta> = Vec::new();
        let mut tagged: Vec<(Uuid, KioskIcalEvent)> = Vec::new();

        for (feed_id, name, color, icon, _sort, _interval) in &links {
            let cache = self.get_cache_row(*feed_id).await?;
            let events: Vec<KioskIcalEvent> = cache
                .as_ref()
                .and_then(|c| serde_json::from_value(c.events.clone()).ok())
                .unwrap_or_default();
            feed_meta.push((
                *feed_id,
                name.clone(),
                color.clone(),
                icon.clone(),
                cache.as_ref().and_then(|c| c.fetched_at),
            ));
            for ev in events {
                tagged.push((*feed_id, ev));
            }
        }

        let window_config: CalendarWindowConfig = settings.into();
        let calendars = Self::split_windowed_events(feed_meta, tagged, window_config);

        Ok(KioskCalendarsPayload {
            calendars,
            settings: KioskCalendarPublicSettings {
                calendar_column_width_percent: settings.calendar_column_width_percent,
                calendar_window_mode: settings.calendar_window_mode,
                calendar_window_days: settings.calendar_window_days,
                calendar_window_events: settings.calendar_window_events,
                min_refresh_interval_seconds: min_refresh,
            },
        })
    }

    /// iCal calendars for the overview page (user-specific window): those one of the user's
    /// groups may read, or every one of them with `calendars:manage`.
    pub async fn calendars_for_overview(
        &self,
        user_id: Uuid,
        can_manage: bool,
        prefs: &UserOverviewCalendarPreferences,
    ) -> AppResult<OverviewCalendarsPayload> {
        let rows: Vec<(Uuid, String, String, String)> = sqlx::query_as(
            r#"SELECT c.id, c.name, c.color, c.icon
               FROM calendars c
               WHERE c.kind = 'ical'
                 AND ($2 OR EXISTS (
                     SELECT 1
                     FROM calendar_group_access cga
                     JOIN user_groups ug ON ug.group_id = cga.group_id
                     WHERE cga.calendar_id = c.id AND ug.user_id = $1
                 ))
               ORDER BY c.name ASC"#,
        )
        .bind(user_id)
        .bind(can_manage)
        .fetch_all(&self.pool)
        .await?;

        let mut feed_meta: Vec<FeedMeta> = Vec::new();
        let mut tagged: Vec<(Uuid, KioskIcalEvent)> = Vec::new();

        for (id, name, color, icon) in rows {
            let cache = self.get_cache_row(id).await?;
            let events: Vec<KioskIcalEvent> = cache
                .as_ref()
                .and_then(|c| serde_json::from_value(c.events.clone()).ok())
                .unwrap_or_default();
            feed_meta.push((
                id,
                name,
                color,
                icon,
                cache.as_ref().and_then(|c| c.fetched_at),
            ));
            for ev in events {
                tagged.push((id, ev));
            }
        }

        let window_config = prefs.calendar_window_config();
        let calendars = Self::split_windowed_events(feed_meta, tagged, window_config);

        Ok(OverviewCalendarsPayload {
            calendars,
            settings: OverviewCalendarPublicSettings {
                calendar_window_mode: prefs.overview_calendar_window_mode,
                calendar_window_days: prefs.overview_calendar_window_days,
                calendar_window_events: prefs.overview_calendar_window_events,
            },
        })
    }

    fn split_windowed_events(
        feed_meta: Vec<FeedMeta>,
        tagged: Vec<(Uuid, KioskIcalEvent)>,
        window_config: CalendarWindowConfig,
    ) -> Vec<KioskPublicCalendarFeed> {
        let windowed = apply_calendar_window_to_tagged(
            tagged,
            window_config,
            |e: &KioskIcalEvent| e.end_at,
            |e: &KioskIcalEvent| e.start_at,
        );
        let mut events_by_feed: std::collections::HashMap<Uuid, Vec<KioskIcalEvent>> =
            std::collections::HashMap::new();
        for (feed_id, ev) in windowed {
            events_by_feed.entry(feed_id).or_default().push(ev);
        }

        feed_meta
            .into_iter()
            .map(
                |(feed_id, name, color, icon, fetched_at)| KioskPublicCalendarFeed {
                    feed_id,
                    name,
                    color,
                    icon,
                    events: events_by_feed.remove(&feed_id).unwrap_or_default(),
                    fetched_at,
                },
            )
            .collect()
    }
    async fn get_cache_row(&self, feed_id: Uuid) -> AppResult<Option<CacheRow>> {
        let row: Option<CacheRow> = sqlx::query_as(
            r#"SELECT events, fetched_at, last_error
               FROM kiosk_ical_feed_cache WHERE feed_id = $1"#,
        )
        .bind(feed_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row)
    }
    async fn fetch_url(&self, url: &str) -> AppResult<String> {
        const MAX_REDIRECTS: usize = 5;
        let mut current = url.trim().to_string();
        let mut hops = 0;
        let res = loop {
            // Every hop is checked again and connects to the addresses just checked.
            let (host, addrs) = resolve_public_addrs(&current).await?;
            let bare_host = host
                .trim_start_matches('[')
                .trim_end_matches(']')
                .to_string();
            let client = reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(HTTP_TIMEOUT_SECS))
                .redirect(reqwest::redirect::Policy::none())
                .user_agent("Oscar-Kiosk/1.0")
                .resolve_to_addrs(&bare_host, &addrs)
                .build()
                .map_err(|e| AppError::Internal(format!("http client: {e}")))?;
            let res = client
                .get(&current)
                .send()
                .await
                .map_err(|e| AppError::Internal(format!("fetch calendar: {e}")))?;
            if !res.status().is_redirection() {
                break res
                    .error_for_status()
                    .map_err(|e| AppError::Internal(format!("calendar HTTP error: {e}")))?;
            }
            hops += 1;
            if hops > MAX_REDIRECTS {
                return Err(AppError::Internal("calendar redirects too often".into()));
            }
            let location = res
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|v| v.to_str().ok())
                .ok_or_else(|| AppError::Internal("calendar redirect without target".into()))?;
            let base = reqwest::Url::parse(&current)
                .map_err(|e| AppError::Internal(format!("calendar URL: {e}")))?;
            current = base
                .join(location)
                .map_err(|e| AppError::Internal(format!("calendar redirect target: {e}")))?
                .to_string();
        };
        if let Some(len) = res.content_length() {
            if len as usize > MAX_FEED_BYTES {
                return Err(AppError::Internal("calendar feed is too large".into()));
            }
        }
        let bytes = res
            .bytes()
            .await
            .map_err(|e| AppError::Internal(format!("read calendar body: {e}")))?;
        if bytes.len() > MAX_FEED_BYTES {
            return Err(AppError::Internal("calendar feed is too large".into()));
        }
        String::from_utf8(bytes.to_vec())
            .map_err(|e| AppError::Internal(format!("calendar body is not UTF-8: {e}")))
    }
}

fn parse_ics_to_events(ics: &str, horizon_days: i64) -> AppResult<Vec<KioskIcalEvent>> {
    let horizon_end = Utc::now() + Duration::days(horizon_days);
    let horizon_start = Utc::now() - Duration::days(1);
    parse_ics_events_between(ics, horizon_start, horizon_end)
}

/// Every event instance overlapping `[horizon_start, horizon_end]` in the kiosk event shape,
/// recurrences expanded (see `services::ics`).
pub(crate) fn parse_ics_events_between(
    ics: &str,
    horizon_start: DateTime<Utc>,
    horizon_end: DateTime<Utc>,
) -> AppResult<Vec<KioskIcalEvent>> {
    Ok(ics::expand_between(ics, horizon_start, horizon_end)?
        .into_iter()
        .map(|i| KioskIcalEvent {
            id: i.instance_id(),
            uid: Some(i.uid),
            summary: i.summary,
            location: i.location,
            description: i.description,
            start_at: i.start,
            end_at: i.end,
            all_day: i.all_day,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_single_vevent() {
        let ics = r#"BEGIN:VCALENDAR
VERSION:2.0
BEGIN:VEVENT
UID:test-1
DTSTART:20260520T100000Z
DTEND:20260520T110000Z
SUMMARY:Meeting
END:VEVENT
END:VCALENDAR"#;
        let events = parse_ics_events_between(
            ics,
            "2026-05-01T00:00:00Z".parse().unwrap(),
            "2026-06-01T00:00:00Z".parse().unwrap(),
        )
        .unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].summary, "Meeting");
    }

    #[test]
    fn hides_events_whose_end_time_has_passed() {
        let feed = Uuid::new_v4();
        let now = Utc::now();
        let ended = KioskIcalEvent {
            uid: None,
            id: "past".into(),
            summary: "Already over".into(),
            start_at: now - Duration::hours(2),
            end_at: now - Duration::minutes(1),
            all_day: false,
            location: None,
            description: None,
        };
        let upcoming = KioskIcalEvent {
            uid: None,
            id: "future".into(),
            summary: "Still running".into(),
            start_at: now - Duration::minutes(30),
            end_at: now + Duration::hours(1),
            all_day: false,
            location: None,
            description: None,
        };
        let config = CalendarWindowConfig::overview_default();
        let out = apply_calendar_window_to_tagged(
            vec![(feed, ended), (feed, upcoming)],
            config,
            |e: &KioskIcalEvent| e.end_at,
            |e: &KioskIcalEvent| e.start_at,
        );
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].1.summary, "Still running");
    }

    #[test]
    fn calendar_window_events_limits_across_feeds() {
        let feed_a = Uuid::new_v4();
        let feed_b = Uuid::new_v4();
        let tomorrow = Utc::now() + Duration::days(1);
        let make = |summary: &str| KioskIcalEvent {
            uid: None,
            id: format!("{feed_a}-{summary}"),
            summary: summary.to_string(),
            start_at: tomorrow,
            end_at: tomorrow + Duration::hours(1),
            all_day: false,
            location: None,
            description: None,
        };
        let tagged = vec![
            (feed_a, make("a1")),
            (feed_a, make("a2")),
            (feed_b, make("b1")),
            (feed_b, make("b2")),
            (feed_a, make("a3")),
        ];
        let config = CalendarWindowConfig {
            mode: CalendarWindowMode::Events,
            days: 7,
            events: 3,
        };
        let out = apply_calendar_window_to_tagged(
            tagged,
            config,
            |e: &KioskIcalEvent| e.end_at,
            |e: &KioskIcalEvent| e.start_at,
        );
        assert_eq!(out.len(), 3);
    }

    #[test]
    fn parse_vevent_with_valarm_subcomponent() {
        let ics = r#"BEGIN:VCALENDAR
VERSION:2.0
PRODID:-//Google Inc//Google Calendar 70.9054//EN
BEGIN:VEVENT
UID:test-valarm@google.com
DTSTART:20260520T100000Z
DTEND:20260520T110000Z
SUMMARY:Meeting with alarm
BEGIN:VALARM
ACTION:DISPLAY
TRIGGER:-PT10M
END:VALARM
END:VEVENT
END:VCALENDAR"#;
        let events = parse_ics_events_between(
            ics,
            "2026-05-01T00:00:00Z".parse().unwrap(),
            "2026-06-01T00:00:00Z".parse().unwrap(),
        )
        .unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].summary, "Meeting with alarm");
    }
}

#[cfg(test)]
mod ssrf_tests {
    use super::*;
    use std::net::IpAddr;

    fn blocked(s: &str) -> bool {
        is_blocked_target_ip(s.parse::<IpAddr>().unwrap())
    }

    #[test]
    fn internal_ranges_are_blocked() {
        for ip in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "100.127.255.255",
            "198.18.0.1",
            "224.0.0.1",
            "255.255.255.255",
            "::1",
            "fe80::1",
            "fd00::1",
            "::ffff:127.0.0.1",
            "::ffff:169.254.169.254",
            "64:ff9b::7f00:1",
        ] {
            assert!(blocked(ip), "{ip} must be blocked");
        }
        for ip in ["8.8.8.8", "100.128.0.1", "93.184.216.34", "2606:4700::1111"] {
            assert!(!blocked(ip), "{ip} must be allowed");
        }
    }
}
