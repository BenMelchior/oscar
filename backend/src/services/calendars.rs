//! Oscar calendars: metadata and group access in Postgres; event bodies either on the CalDAV
//! server (`kind = internal`) or fetched from an external iCal URL (`kind = ical`, read-only).
//!
//! Access model (mirrors RBAC — rights attach to groups, never to users):
//! - `calendars:manage` → may create/update/delete calendars, edit access, and read/write every
//!   calendar.
//! - Otherwise a user sees a calendar iff one of their groups has a `calendar_group_access` row for
//!   it; `write` on any such group grants write. External calendars are never writable.
//!
//! Every CalDAV call goes through `CalDavClient`. Rows and collections are kept in step by doing
//! the CalDAV call inside the database transaction so a CalDAV failure rolls the row back.
//!
//! Recurring events are stored RFC 5545 style in one object per UID: a master `VEVENT` with
//! `RRULE`/`EXDATE`s plus `RECURRENCE-ID` overrides (see `services::ics`). Edits and deletes take
//! a scope: this occurrence, this and following, or the whole series.

use chrono::{DateTime, Datelike, Duration, Utc};
use chrono_tz::Europe::Luxembourg;
use futures_util::stream::{self, StreamExt};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::services::caldav::{CalDavClient, PutPrecondition};
use crate::services::ics::{
    self, build_series_ics, luxembourg_midnight, parse_series, EventInstance, RecurrenceRule,
    Series, SeriesEvent,
};
use crate::services::kiosk_ical::{
    assert_url_resolves_to_public_host, KioskIcalService, ALLOWED_FEED_ICONS, DEFAULT_FEED_ICON,
};

pub const PERMISSION_MANAGE: &str = "calendars:manage";
const MAX_WINDOW_DAYS: i64 = 400;
/// Dates outside this range are rejected before any date arithmetic (chrono would overflow).
const MIN_YEAR: i32 = 1970;
const MAX_YEAR: i32 = 2200;
/// Parallel fetches when aggregating events across calendars.
const FETCH_CONCURRENCY: usize = 4;
const DEFAULT_COLOR: &str = "#3b82f6";

// ---- DTOs ----

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum CalendarKind {
    #[default]
    Internal,
    Ical,
}

impl CalendarKind {
    pub fn as_str(self) -> &'static str {
        match self {
            CalendarKind::Internal => "internal",
            CalendarKind::Ical => "ical",
        }
    }
    fn parse(s: &str) -> Self {
        match s {
            "ical" => CalendarKind::Ical,
            _ => CalendarKind::Internal,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AccessLevel {
    Read,
    Write,
}

impl AccessLevel {
    fn as_str(self) -> &'static str {
        match self {
            AccessLevel::Read => "read",
            AccessLevel::Write => "write",
        }
    }
    fn parse(s: &str) -> Option<Self> {
        match s {
            "read" => Some(AccessLevel::Read),
            "write" => Some(AccessLevel::Write),
            _ => None,
        }
    }
}

/// Effective access of the requesting user on a calendar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CalendarAccess {
    Read,
    Write,
    Manage,
}

impl CalendarAccess {
    pub fn can_write(self) -> bool {
        !matches!(self, CalendarAccess::Read)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarListItem {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub color: String,
    pub icon: String,
    pub kind: CalendarKind,
    pub access: CalendarAccess,
    /// False for external calendars even with write/manage rights.
    pub can_write: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarGroupAccessItem {
    pub group_id: Uuid,
    pub group_name: String,
    pub access_level: AccessLevel,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarAdminItem {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub color: String,
    pub icon: String,
    pub kind: CalendarKind,
    pub url: Option<String>,
    pub caldav_path: Option<String>,
    pub fetched_at: Option<DateTime<Utc>>,
    pub last_error: Option<String>,
    pub last_error_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub groups: Vec<CalendarGroupAccessItem>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateCalendarRequest {
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub kind: CalendarKind,
    /// Required for `ical`, ignored for `internal`.
    #[serde(default)]
    pub url: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCalendarRequest {
    #[serde(default)]
    pub name: Option<String>,
    /// Omitted: keep. `null` or empty: clear.
    #[serde(default, deserialize_with = "deserialize_optional_nullable")]
    pub description: Option<Option<String>>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    /// External calendars only.
    #[serde(default)]
    pub url: Option<String>,
}

fn deserialize_optional_nullable<'de, D>(d: D) -> Result<Option<Option<String>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Option::<String>::deserialize(d).map(Some)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupAccessEntry {
    pub group_id: Uuid,
    pub access_level: AccessLevel,
}

/// Replaces the full access list of a calendar.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetCalendarAccessRequest {
    pub groups: Vec<GroupAccessEntry>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarEvent {
    /// Unique per instance: the UID for single events, `uid_<occurrence>` for series instances.
    pub id: String,
    /// UID of the stored object — what the event endpoints address.
    pub uid: String,
    pub calendar_id: Uuid,
    pub summary: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    pub start_at: DateTime<Utc>,
    pub end_at: DateTime<Utc>,
    pub all_day: bool,
    /// Original start of this occurrence; `None` for non-recurring events. Pass it back as
    /// `occurrenceStart` when editing or deleting with scope `this` / `following`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recurrence_id: Option<DateTime<Utc>>,
    pub is_recurring: bool,
    /// Instance was edited individually (a `RECURRENCE-ID` override).
    pub is_exception: bool,
    /// Rule of the series, when it is one the UI can represent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rrule: Option<RecurrenceRule>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub series_start: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarEventsResponse {
    pub from: DateTime<Utc>,
    pub to: DateTime<Utc>,
    pub calendars: Vec<CalendarListItem>,
    pub events: Vec<CalendarEvent>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertEventRequest {
    pub summary: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub location: Option<String>,
    /// For all-day events the date (Europe/Luxembourg) of this instant is used.
    pub start_at: DateTime<Utc>,
    /// Exclusive. For all-day events the date (Europe/Luxembourg) of this instant is used; a
    /// value on or before the start date yields a one-day event.
    pub end_at: DateTime<Utc>,
    #[serde(default)]
    pub all_day: bool,
    /// `None` / omitted: not recurring.
    #[serde(default)]
    pub rrule: Option<RecurrenceRule>,
}

/// Which occurrences an edit or delete of a recurring event applies to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum EditScope {
    This,
    Following,
    #[default]
    All,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateEventRequest {
    #[serde(flatten)]
    pub event: UpsertEventRequest,
    #[serde(default)]
    pub scope: EditScope,
    /// Required for `this` and `following`: the `recurrenceId` of the occurrence being edited.
    #[serde(default)]
    pub occurrence_start: Option<DateTime<Utc>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteEventQuery {
    #[serde(default)]
    pub scope: EditScope,
    #[serde(default)]
    pub occurrence_start: Option<DateTime<Utc>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GetEventQuery {
    #[serde(default)]
    pub occurrence_start: Option<DateTime<Utc>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventWindowQuery {
    #[serde(default)]
    pub from: Option<DateTime<Utc>>,
    #[serde(default)]
    pub to: Option<DateTime<Utc>>,
}

// ---- Rows ----

#[derive(Debug, sqlx::FromRow)]
struct CalendarRow {
    id: Uuid,
    name: String,
    description: Option<String>,
    color: String,
    icon: String,
    kind: String,
    url: Option<String>,
    caldav_path: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    fetched_at: Option<DateTime<Utc>>,
    last_error: Option<String>,
    last_error_at: Option<DateTime<Utc>>,
}

#[derive(Debug, sqlx::FromRow)]
struct CalendarAccessRow {
    id: Uuid,
    name: String,
    description: Option<String>,
    color: String,
    icon: String,
    kind: String,
    caldav_path: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    /// Best access from the user's groups: 'read' / 'write' / NULL (none).
    group_access: Option<String>,
}

#[derive(Debug, sqlx::FromRow)]
struct GroupAccessRow {
    calendar_id: Uuid,
    group_id: Uuid,
    group_name: String,
    access_level: String,
}

/// Calendar the current user may act on, with resolved access and where its events live.
#[derive(Debug, Clone)]
pub struct AccessibleCalendar {
    pub item: CalendarListItem,
    pub kind: CalendarKind,
    /// Set for internal calendars.
    pub caldav_path: Option<String>,
}

// ---- Validation ----

/// C0 controls other than tab/newline are invalid in XML 1.0 and forbidden in RFC 5545 text;
/// reject them up front instead of letting the CalDAV server answer with an error.
fn has_forbidden_controls(s: &str) -> bool {
    s.chars().any(|c| {
        (c.is_control() && c != '\t' && c != '\n')
            || matches!(c, '\u{0085}' | '\u{2028}' | '\u{2029}')
    })
}

/// UIDs in `/api/calendars/:id/events/:uid`. Events from phones carry arbitrary UIDs (not
/// UUIDs, `@` and spaces included), and they are only ever matched, never used as a file name —
/// `is_safe_uid` stays the rule for objects Oscar creates.
fn is_valid_api_uid(uid: &str) -> bool {
    !uid.is_empty() && uid.len() <= 255 && !uid.chars().any(char::is_control)
}

fn reject_controls(value: &str, field: &str) -> AppResult<()> {
    if has_forbidden_controls(value) {
        return Err(AppError::Validation(format!(
            "{field} contains invalid control characters"
        )));
    }
    Ok(())
}

fn ensure_date_in_range(dt: DateTime<Utc>, field: &str) -> AppResult<()> {
    let year = dt.with_timezone(&Luxembourg).year();
    if !(MIN_YEAR..=MAX_YEAR).contains(&year) {
        return Err(AppError::Validation(format!(
            "{field} must be between {MIN_YEAR} and {MAX_YEAR}"
        )));
    }
    Ok(())
}

fn add_days_checked(dt: DateTime<Utc>, days: i64) -> AppResult<DateTime<Utc>> {
    dt.checked_add_signed(Duration::days(days))
        .ok_or_else(|| AppError::Validation("Date out of range".into()))
}

fn normalize_name(name: &str) -> AppResult<String> {
    let n = name.trim();
    if n.is_empty() {
        return Err(AppError::Validation("Name is required".into()));
    }
    reject_controls(n, "Name")?;
    if n.chars().count() > 120 {
        return Err(AppError::Validation(
            "Name must be at most 120 characters".into(),
        ));
    }
    Ok(n.to_string())
}

fn normalize_description(desc: Option<&str>) -> AppResult<Option<String>> {
    let d = desc.map(str::trim).filter(|s| !s.is_empty());
    if let Some(d) = d {
        reject_controls(d, "Description")?;
        if d.chars().count() > 2000 {
            return Err(AppError::Validation(
                "Description must be at most 2000 characters".into(),
            ));
        }
    }
    Ok(d.map(|s| s.to_string()))
}

fn normalize_color(color: Option<&str>) -> AppResult<String> {
    let c = color
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_COLOR);
    let ok = c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|ch| ch.is_ascii_hexdigit());
    if !ok {
        return Err(AppError::Validation(
            "Color must be a hex value like #3b82f6".into(),
        ));
    }
    Ok(c.to_lowercase())
}

fn normalize_icon(icon: Option<&str>) -> AppResult<String> {
    let i = icon
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_FEED_ICON);
    let id = i.to_lowercase();
    if ALLOWED_FEED_ICONS.contains(&id.as_str()) {
        Ok(id)
    } else {
        Err(AppError::Validation("Unknown icon".into()))
    }
}

async fn normalize_url(url: Option<&str>) -> AppResult<String> {
    let u = url
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            AppError::Validation("An HTTPS URL is required for external calendars".into())
        })?;
    if u.chars().count() > 2000 {
        return Err(AppError::Validation(
            "URL must be at most 2000 characters".into(),
        ));
    }
    reject_controls(u, "URL")?;
    assert_url_resolves_to_public_host(u).await?;
    Ok(u.to_string())
}

fn normalize_text(value: Option<&str>, field: &str, max: usize) -> AppResult<Option<String>> {
    let v = value.map(str::trim).filter(|s| !s.is_empty());
    if let Some(v) = v {
        reject_controls(v, field)?;
        if v.chars().count() > max {
            return Err(AppError::Validation(format!(
                "{field} must be at most {max} characters"
            )));
        }
    }
    Ok(v.map(|s| s.to_string()))
}

fn normalize_event(req: &UpsertEventRequest) -> AppResult<SeriesEvent> {
    let summary = req.summary.trim();
    if summary.is_empty() {
        return Err(AppError::Validation("Title is required".into()));
    }
    if summary.chars().count() > 500 {
        return Err(AppError::Validation(
            "Title must be at most 500 characters".into(),
        ));
    }
    reject_controls(summary, "Title")?;
    ensure_date_in_range(req.start_at, "Start")?;
    ensure_date_in_range(req.end_at, "End")?;
    let description = normalize_text(req.description.as_deref(), "Description", 5000)?;
    let location = normalize_text(req.location.as_deref(), "Location", 500)?;

    let (start, end) = if req.all_day {
        let start = luxembourg_midnight(req.start_at);
        let mut end = luxembourg_midnight(req.end_at);
        if end <= start {
            end = add_days_checked(start, 1)?;
        }
        (start, end)
    } else {
        if req.end_at <= req.start_at {
            return Err(AppError::Validation("End must be after start".into()));
        }
        (req.start_at, req.end_at)
    };
    if end - start > Duration::days(MAX_WINDOW_DAYS) {
        return Err(AppError::Validation("Event is too long".into()));
    }
    if let Some(rule) = &req.rrule {
        rule.validate()?;
        if let Some(until) = rule.until {
            ensure_date_in_range(until, "Repeat end")?;
            if until < start {
                return Err(AppError::Validation(
                    "Repeat end must not be before the start".into(),
                ));
            }
        }
    }

    Ok(SeriesEvent {
        summary: summary.to_string(),
        description,
        location,
        start,
        end,
        all_day: req.all_day,
        extra: Vec::new(),
    })
}

fn resolve_window(q: &EventWindowQuery) -> AppResult<(DateTime<Utc>, DateTime<Utc>)> {
    let now = Utc::now();
    let from = match q.from {
        Some(f) => f,
        None => add_days_checked(luxembourg_midnight(now), -7)?,
    };
    ensure_date_in_range(from, "from")?;
    let to = match q.to {
        Some(t) => t,
        None => add_days_checked(from, 60)?,
    };
    ensure_date_in_range(to, "to")?;
    if to <= from {
        return Err(AppError::Validation("`to` must be after `from`".into()));
    }
    if to - from > Duration::days(MAX_WINDOW_DAYS) {
        return Err(AppError::Validation(format!(
            "Window must be at most {MAX_WINDOW_DAYS} days"
        )));
    }
    Ok((from, to))
}

fn require_occurrence(occurrence_start: Option<DateTime<Utc>>) -> AppResult<DateTime<Utc>> {
    let at = occurrence_start
        .ok_or_else(|| AppError::Validation("occurrenceStart is required for this scope".into()))?;
    ensure_date_in_range(at, "occurrenceStart")?;
    Ok(at)
}

/// `UNTIL` that ends a series just before `occurrence_start`.
fn until_before(occurrence_start: DateTime<Utc>) -> DateTime<Utc> {
    occurrence_start - Duration::seconds(1)
}

// ---- Service ----

#[derive(Clone)]
pub struct CalendarService {
    pool: PgPool,
    caldav: Option<CalDavClient>,
    kiosk_ical: KioskIcalService,
}

impl CalendarService {
    pub fn new(pool: PgPool, caldav: Option<CalDavClient>, kiosk_ical: KioskIcalService) -> Self {
        Self {
            pool,
            caldav,
            kiosk_ical,
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.caldav.is_some()
    }

    /// The CalDAV client for the proxy in `handlers/dav.rs`; `None` when disabled.
    pub fn caldav_client(&self) -> Option<&CalDavClient> {
        self.caldav.as_ref()
    }

    fn caldav(&self) -> AppResult<&CalDavClient> {
        self.caldav.as_ref().ok_or_else(|| {
            AppError::ServiceUnavailable("Calendars are not available on this server".into())
        })
    }

    fn to_list_item(row: CalendarAccessRow, can_manage: bool) -> Option<AccessibleCalendar> {
        let access = if can_manage {
            CalendarAccess::Manage
        } else {
            match row.group_access.as_deref().and_then(AccessLevel::parse)? {
                AccessLevel::Write => CalendarAccess::Write,
                AccessLevel::Read => CalendarAccess::Read,
            }
        };
        let kind = CalendarKind::parse(&row.kind);
        Some(AccessibleCalendar {
            item: CalendarListItem {
                id: row.id,
                name: row.name,
                description: row.description,
                color: row.color,
                icon: row.icon,
                kind,
                access,
                can_write: access.can_write() && kind == CalendarKind::Internal,
                created_at: row.created_at,
                updated_at: row.updated_at,
            },
            kind,
            caldav_path: row.caldav_path,
        })
    }

    /// `group_access` is the best grant from the user's groups ('write' sorts above 'read'), or
    /// NULL when none of their groups has a row — `MAX` over an empty set is NULL, unlike a
    /// `CASE ... ELSE` which would silently default to a value. Calendars without a grant are
    /// filtered out in SQL unless `$2` (calendars:manage) is set, so hidden calendars never leave
    /// Postgres.
    const LIST_ACCESSIBLE_SQL: &'static str = r#"
        SELECT x.id, x.name, x.description, x.color, x.icon, x.kind, x.caldav_path,
               x.created_at, x.updated_at, x.group_access
          FROM (
            SELECT c.*,
                   (SELECT MAX(cga.access_level)
                      FROM calendar_group_access cga
                      INNER JOIN user_groups ug ON ug.group_id = cga.group_id
                     WHERE cga.calendar_id = c.id AND ug.user_id = $1) AS group_access
              FROM calendars c
          ) x
         WHERE ($2 OR x.group_access IS NOT NULL)
         ORDER BY x.name, x.id
    "#;

    const GET_ACCESSIBLE_SQL: &'static str = r#"
        SELECT x.id, x.name, x.description, x.color, x.icon, x.kind, x.caldav_path,
               x.created_at, x.updated_at, x.group_access
          FROM (
            SELECT c.*,
                   (SELECT MAX(cga.access_level)
                      FROM calendar_group_access cga
                      INNER JOIN user_groups ug ON ug.group_id = cga.group_id
                     WHERE cga.calendar_id = c.id AND ug.user_id = $1) AS group_access
              FROM calendars c
             WHERE c.id = $3
          ) x
         WHERE ($2 OR x.group_access IS NOT NULL)
    "#;

    const ADMIN_SELECT_SQL: &'static str = r#"
        SELECT c.id, c.name, c.description, c.color, c.icon, c.kind, c.url, c.caldav_path,
               c.created_at, c.updated_at, k.fetched_at, k.last_error, k.last_error_at
          FROM calendars c
          LEFT JOIN kiosk_ical_feed_cache k ON k.feed_id = c.id
    "#;

    /// Calendars the user may at least read, with resolved access.
    pub async fn list_accessible(
        &self,
        user_id: Uuid,
        can_manage: bool,
    ) -> AppResult<Vec<AccessibleCalendar>> {
        let rows = sqlx::query_as::<_, CalendarAccessRow>(Self::LIST_ACCESSIBLE_SQL)
            .bind(user_id)
            .bind(can_manage)
            .fetch_all(&self.pool)
            .await?;
        Ok(rows
            .into_iter()
            .filter_map(|r| Self::to_list_item(r, can_manage))
            .collect())
    }

    /// Resolve one calendar for the user; `None` when it does not exist or is not visible.
    pub async fn get_accessible(
        &self,
        calendar_id: Uuid,
        user_id: Uuid,
        can_manage: bool,
    ) -> AppResult<Option<AccessibleCalendar>> {
        let row = sqlx::query_as::<_, CalendarAccessRow>(Self::GET_ACCESSIBLE_SQL)
            .bind(user_id)
            .bind(can_manage)
            .bind(calendar_id)
            .fetch_optional(&self.pool)
            .await?;
        Ok(row.and_then(|r| Self::to_list_item(r, can_manage)))
    }

    /// Like `get_accessible` but 404s when hidden and 403s when `write` is needed and the user
    /// only reads it — or the calendar is external, which nobody can write.
    pub async fn require_access(
        &self,
        calendar_id: Uuid,
        user_id: Uuid,
        can_manage: bool,
        write: bool,
    ) -> AppResult<AccessibleCalendar> {
        let cal = self
            .get_accessible(calendar_id, user_id, can_manage)
            .await?
            .ok_or_else(|| AppError::NotFound("Calendar not found".into()))?;
        if write && cal.kind == CalendarKind::Ical {
            return Err(AppError::Forbidden(
                "External calendars are read-only".into(),
            ));
        }
        if write && !cal.item.can_write {
            return Err(AppError::Forbidden(
                "Read-only access to this calendar".into(),
            ));
        }
        Ok(cal)
    }

    // ---- Admin (calendars:manage) ----

    async fn group_access_for(&self, calendar_ids: &[Uuid]) -> AppResult<Vec<GroupAccessRow>> {
        if calendar_ids.is_empty() {
            return Ok(Vec::new());
        }
        Ok(sqlx::query_as::<_, GroupAccessRow>(
            r#"
            SELECT cga.calendar_id, cga.group_id, g.name AS group_name, cga.access_level
              FROM calendar_group_access cga
              INNER JOIN groups g ON g.id = cga.group_id
             WHERE cga.calendar_id = ANY($1)
             ORDER BY g.name
            "#,
        )
        .bind(calendar_ids)
        .fetch_all(&self.pool)
        .await?)
    }

    fn assemble_admin(row: CalendarRow, access: &[GroupAccessRow]) -> CalendarAdminItem {
        let groups = access
            .iter()
            .filter(|a| a.calendar_id == row.id)
            .filter_map(|a| {
                Some(CalendarGroupAccessItem {
                    group_id: a.group_id,
                    group_name: a.group_name.clone(),
                    access_level: AccessLevel::parse(&a.access_level)?,
                })
            })
            .collect();
        CalendarAdminItem {
            id: row.id,
            name: row.name,
            description: row.description,
            color: row.color,
            icon: row.icon,
            kind: CalendarKind::parse(&row.kind),
            url: row.url,
            caldav_path: row.caldav_path,
            fetched_at: row.fetched_at,
            last_error: row.last_error,
            last_error_at: row.last_error_at,
            created_at: row.created_at,
            updated_at: row.updated_at,
            groups,
        }
    }

    pub async fn list_admin(&self) -> AppResult<Vec<CalendarAdminItem>> {
        let rows = sqlx::query_as::<_, CalendarRow>(&format!(
            "{} ORDER BY c.name, c.id",
            Self::ADMIN_SELECT_SQL
        ))
        .fetch_all(&self.pool)
        .await?;
        let ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
        let access = self.group_access_for(&ids).await?;
        Ok(rows
            .into_iter()
            .map(|r| Self::assemble_admin(r, &access))
            .collect())
    }

    pub async fn get_admin(&self, calendar_id: Uuid) -> AppResult<CalendarAdminItem> {
        let row = sqlx::query_as::<_, CalendarRow>(&format!(
            "{} WHERE c.id = $1",
            Self::ADMIN_SELECT_SQL
        ))
        .bind(calendar_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Calendar not found".into()))?;
        let access = self.group_access_for(&[calendar_id]).await?;
        Ok(Self::assemble_admin(row, &access))
    }

    pub async fn create(
        &self,
        req: CreateCalendarRequest,
        created_by: Uuid,
    ) -> AppResult<CalendarAdminItem> {
        let name = normalize_name(&req.name)?;
        let description = normalize_description(req.description.as_deref())?;
        let color = normalize_color(req.color.as_deref())?;
        let icon = normalize_icon(req.icon.as_deref())?;
        let id = Uuid::new_v4();

        match req.kind {
            CalendarKind::Internal => {
                let caldav = self.caldav()?;
                let path = caldav.collection_path(id);

                let mut tx = self.pool.begin().await?;
                sqlx::query(
                    r#"
                    INSERT INTO calendars (id, name, description, color, icon, kind, caldav_path, created_by)
                    VALUES ($1, $2, $3, $4, $5, 'internal', $6, $7)
                    "#,
                )
                .bind(id)
                .bind(&name)
                .bind(&description)
                .bind(&color)
                .bind(&icon)
                .bind(&path)
                .bind(created_by)
                .execute(&mut *tx)
                .await?;

                // Collection is created while the row is still uncommitted: a CalDAV failure leaves
                // no orphan row behind.
                caldav
                    .create_calendar(&path, &name, description.as_deref(), &color)
                    .await?;
                tx.commit().await?;
            }
            CalendarKind::Ical => {
                let url = normalize_url(req.url.as_deref()).await?;
                let mut tx = self.pool.begin().await?;
                sqlx::query(
                    r#"
                    INSERT INTO calendars (id, name, description, color, icon, kind, url, created_by)
                    VALUES ($1, $2, $3, $4, $5, 'ical', $6, $7)
                    "#,
                )
                .bind(id)
                .bind(&name)
                .bind(&description)
                .bind(&color)
                .bind(&icon)
                .bind(&url)
                .bind(created_by)
                .execute(&mut *tx)
                .await?;
                sqlx::query(
                    r#"INSERT INTO kiosk_ical_feed_cache (feed_id, events) VALUES ($1, '[]'::jsonb)
                       ON CONFLICT (feed_id) DO NOTHING"#,
                )
                .bind(id)
                .execute(&mut *tx)
                .await?;
                tx.commit().await?;

                // First fetch in the background; the admin item reports its outcome.
                let svc = self.kiosk_ical.clone();
                tokio::spawn(async move {
                    if let Err(e) = svc.fetch_and_cache_feed(id).await {
                        tracing::warn!(calendar_id = %id, "initial iCal fetch failed: {e}");
                    }
                });
            }
        }

        self.get_admin(id).await
    }

    pub async fn update(
        &self,
        calendar_id: Uuid,
        req: UpdateCalendarRequest,
    ) -> AppResult<CalendarAdminItem> {
        let current = self.get_admin(calendar_id).await?;

        let name = match &req.name {
            Some(n) => normalize_name(n)?,
            None => current.name.clone(),
        };
        let description = match &req.description {
            Some(d) => normalize_description(d.as_deref())?,
            None => current.description.clone(),
        };
        let color = match &req.color {
            Some(c) => normalize_color(Some(c))?,
            None => current.color.clone(),
        };
        let icon = match &req.icon {
            Some(i) => normalize_icon(Some(i))?,
            None => current.icon.clone(),
        };

        match current.kind {
            CalendarKind::Internal => {
                let caldav = self.caldav()?;
                let path = current.caldav_path.as_deref().ok_or_else(|| {
                    AppError::Internal("internal calendar without CalDAV path".into())
                })?;
                let mut tx = self.pool.begin().await?;
                sqlx::query(
                    "UPDATE calendars SET name = $2, description = $3, color = $4, icon = $5, updated_at = NOW() WHERE id = $1",
                )
                .bind(calendar_id)
                .bind(&name)
                .bind(&description)
                .bind(&color)
                .bind(&icon)
                .execute(&mut *tx)
                .await?;
                caldav
                    .update_calendar(path, &name, description.as_deref(), &color)
                    .await?;
                tx.commit().await?;
            }
            CalendarKind::Ical => {
                let url_changed = req
                    .url
                    .as_deref()
                    .map(str::trim)
                    .filter(|u| !u.is_empty())
                    .is_some_and(|u| Some(u) != current.url.as_deref());
                let url = if url_changed {
                    normalize_url(req.url.as_deref()).await?
                } else {
                    current.url.clone().unwrap_or_default()
                };
                sqlx::query(
                    "UPDATE calendars SET name = $2, description = $3, color = $4, icon = $5, url = $6, updated_at = NOW() WHERE id = $1",
                )
                .bind(calendar_id)
                .bind(&name)
                .bind(&description)
                .bind(&color)
                .bind(&icon)
                .bind(&url)
                .execute(&self.pool)
                .await?;
                if url_changed {
                    let svc = self.kiosk_ical.clone();
                    tokio::spawn(async move {
                        if let Err(e) = svc.fetch_and_cache_feed(calendar_id).await {
                            tracing::warn!(calendar_id = %calendar_id, "iCal refetch after URL change failed: {e}");
                        }
                    });
                }
            }
        }

        self.get_admin(calendar_id).await
    }

    /// Deletes the row (access rows, kiosk links and the feed cache cascade), then — for internal
    /// calendars — the CalDAV collection with all its events. Row first: a row pointing at a
    /// missing collection would break every user's event list, whereas an orphaned collection is
    /// invisible to the app and harmless.
    pub async fn delete(&self, calendar_id: Uuid) -> AppResult<CalendarAdminItem> {
        let current = self.get_admin(calendar_id).await?;
        let caldav = match current.kind {
            CalendarKind::Internal => Some(self.caldav()?),
            CalendarKind::Ical => None,
        };

        sqlx::query("DELETE FROM calendars WHERE id = $1")
            .bind(calendar_id)
            .execute(&self.pool)
            .await?;
        if let (Some(caldav), Some(path)) = (caldav, current.caldav_path.as_deref()) {
            if let Err(e) = caldav.delete_calendar(path).await {
                tracing::warn!(
                    calendar_id = %calendar_id,
                    path = %path,
                    "calendar row deleted but CalDAV collection removal failed (orphaned collection): {e}"
                );
            }
        }
        Ok(current)
    }

    /// Re-fetch an external calendar now. A fetch failure is recorded on the item, not returned.
    pub async fn refresh(&self, calendar_id: Uuid) -> AppResult<CalendarAdminItem> {
        let current = self.get_admin(calendar_id).await?;
        if current.kind != CalendarKind::Ical {
            return Err(AppError::Validation(
                "Only external calendars can be refreshed".into(),
            ));
        }
        if let Err(e) = self.kiosk_ical.fetch_and_cache_feed(calendar_id).await {
            tracing::warn!(calendar_id = %calendar_id, "iCal refresh failed: {e}");
        }
        self.get_admin(calendar_id).await
    }

    /// Replace the group access list. Unknown group ids are a validation error; `write` on an
    /// external calendar is rejected because nothing can be written there.
    pub async fn set_group_access(
        &self,
        calendar_id: Uuid,
        req: SetCalendarAccessRequest,
        granted_by: Uuid,
    ) -> AppResult<CalendarAdminItem> {
        // Existence check first so a missing calendar is a 404, not an FK error.
        let current = self.get_admin(calendar_id).await?;
        if current.kind == CalendarKind::Ical
            && req
                .groups
                .iter()
                .any(|g| g.access_level == AccessLevel::Write)
        {
            return Err(AppError::Validation(
                "External calendars are read-only; only read access can be granted".into(),
            ));
        }

        let mut seen = std::collections::HashSet::new();
        for entry in &req.groups {
            if !seen.insert(entry.group_id) {
                return Err(AppError::Validation(format!(
                    "Group {} listed more than once",
                    entry.group_id
                )));
            }
        }
        let group_ids: Vec<Uuid> = req.groups.iter().map(|g| g.group_id).collect();
        let known: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM groups WHERE id = ANY($1)")
            .bind(&group_ids)
            .fetch_one(&self.pool)
            .await?;
        if known as usize != group_ids.len() {
            return Err(AppError::GroupNotFound);
        }

        let mut tx = self.pool.begin().await?;
        sqlx::query("DELETE FROM calendar_group_access WHERE calendar_id = $1")
            .bind(calendar_id)
            .execute(&mut *tx)
            .await?;
        for entry in &req.groups {
            sqlx::query(
                r#"
                INSERT INTO calendar_group_access (calendar_id, group_id, access_level, granted_by)
                VALUES ($1, $2, $3, $4)
                "#,
            )
            .bind(calendar_id)
            .bind(entry.group_id)
            .bind(entry.access_level.as_str())
            .bind(granted_by)
            .execute(&mut *tx)
            .await?;
        }
        sqlx::query("UPDATE calendars SET updated_at = NOW() WHERE id = $1")
            .bind(calendar_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;

        self.get_admin(calendar_id).await
    }

    // ---- Events ----

    fn map_instance(calendar_id: Uuid, i: EventInstance) -> CalendarEvent {
        CalendarEvent {
            id: i.instance_id(),
            uid: i.uid,
            calendar_id,
            summary: i.summary,
            description: i.description,
            location: i.location,
            start_at: i.start,
            end_at: i.end,
            all_day: i.all_day,
            recurrence_id: i.recurrence_id,
            is_recurring: i.rrule_raw.is_some(),
            is_exception: i.is_exception,
            rrule: i.rrule_raw.as_deref().and_then(RecurrenceRule::parse),
            series_start: i.series_start,
        }
    }

    fn internal_path(cal: &AccessibleCalendar) -> AppResult<&str> {
        if cal.kind != CalendarKind::Internal {
            return Err(AppError::Forbidden(
                "External calendars are read-only".into(),
            ));
        }
        cal.caldav_path
            .as_deref()
            .ok_or_else(|| AppError::Internal("internal calendar without CalDAV path".into()))
    }

    async fn events_for(
        &self,
        cal: &AccessibleCalendar,
        from: DateTime<Utc>,
        to: DateTime<Utc>,
    ) -> AppResult<Vec<CalendarEvent>> {
        match cal.kind {
            CalendarKind::Internal => {
                let caldav = self.caldav()?;
                let path = Self::internal_path(cal)?;
                let ics_body = caldav.fetch_calendar_ics(path).await?;
                let instances = ics::expand_between(&ics_body, from, to)
                    .map_err(|e| AppError::CalDav(format!("parse collection {path}: {e}")))?;
                Ok(instances
                    .into_iter()
                    .map(|i| Self::map_instance(cal.item.id, i))
                    .collect())
            }
            CalendarKind::Ical => {
                let Some((raw, cached)) = self.kiosk_ical.cached_feed(cal.item.id).await? else {
                    return Ok(Vec::new());
                };
                match raw {
                    Some(body) => Ok(ics::expand_between(&body, from, to)?
                        .into_iter()
                        .map(|i| Self::map_instance(cal.item.id, i))
                        .collect()),
                    // Cached before the raw body was stored: the 30-day kiosk horizon is all we have.
                    None => Ok(cached
                        .into_iter()
                        .filter(|e| e.end_at > from && e.start_at < to)
                        .map(|e| CalendarEvent {
                            uid: e.uid.clone().unwrap_or_else(|| e.id.clone()),
                            id: e.id,
                            calendar_id: cal.item.id,
                            summary: e.summary,
                            description: e.description,
                            location: e.location,
                            start_at: e.start_at,
                            end_at: e.end_at,
                            all_day: e.all_day,
                            recurrence_id: None,
                            is_recurring: false,
                            is_exception: false,
                            rrule: None,
                            series_start: None,
                        })
                        .collect()),
                }
            }
        }
    }

    /// Events of the given calendars inside the window, sorted by start.
    ///
    /// With several calendars, one unreachable source is logged and skipped rather than failing
    /// the whole aggregate; a single-calendar request propagates the error.
    pub async fn list_events(
        &self,
        calendars: &[AccessibleCalendar],
        window: &EventWindowQuery,
    ) -> AppResult<CalendarEventsResponse> {
        let (from, to) = resolve_window(window)?;

        // Futures are built in a plain loop (no closure): an async closure over `&cal` trips
        // rustc's higher-ranked lifetime inference and fails to compile.
        let mut fetches = Vec::with_capacity(calendars.len());
        for cal in calendars {
            let calendar_id = cal.item.id;
            fetches.push(async move { (calendar_id, self.events_for(cal, from, to).await) });
        }
        let results: Vec<(Uuid, AppResult<Vec<CalendarEvent>>)> = stream::iter(fetches)
            .buffer_unordered(FETCH_CONCURRENCY)
            .collect()
            .await;

        let aggregate = calendars.len() > 1;
        let mut events: Vec<CalendarEvent> = Vec::new();
        for (calendar_id, result) in results {
            match result {
                Ok(list) => events.extend(list),
                Err(e) if aggregate => {
                    tracing::warn!(calendar_id = %calendar_id, "skipping calendar in aggregate: {e}");
                }
                Err(e) => return Err(e),
            }
        }
        events.sort_by(|a, b| {
            a.start_at
                .cmp(&b.start_at)
                .then_with(|| a.summary.cmp(&b.summary))
        });

        Ok(CalendarEventsResponse {
            from,
            to,
            calendars: calendars.iter().map(|c| c.item.clone()).collect(),
            events,
        })
    }

    /// The stored object of `uid`, its ETag and its path. Phone-made events are not necessarily
    /// stored as `<uid>.ics`, so updates and deletes go to the returned path.
    async fn fetch_series(
        &self,
        caldav: &CalDavClient,
        path: &str,
        uid: &str,
    ) -> AppResult<(Series, Option<String>, String)> {
        if !is_valid_api_uid(uid) {
            return Err(AppError::Validation("Invalid event id".into()));
        }
        let obj = caldav
            .locate_object(path, uid)
            .await?
            .ok_or_else(|| AppError::NotFound("Event not found".into()))?;
        let series = parse_series(&obj.ics)
            .map_err(|e| AppError::CalDav(format!("parse object {uid}: {e}")))?;
        Ok((series, obj.etag, obj.href))
    }

    /// First instance of a series (or the single event) — what a create/update answers with.
    fn representative(
        calendar_id: Uuid,
        series: &Series,
        prefer: Option<DateTime<Utc>>,
    ) -> CalendarEvent {
        let at = prefer.unwrap_or(series.master.start);
        let instance = series.instance_at(at).or_else(|| {
            let horizon = series.master.start + Duration::days(MAX_WINDOW_DAYS);
            series
                .instances(series.master.start, horizon)
                .into_iter()
                .next()
        });
        match instance {
            Some(i) => Self::map_instance(calendar_id, i),
            None => Self::map_instance(
                calendar_id,
                EventInstance {
                    uid: series.uid.clone(),
                    summary: series.master.summary.clone(),
                    description: series.master.description.clone(),
                    location: series.master.location.clone(),
                    start: series.master.start,
                    end: series.master.end,
                    all_day: series.master.all_day,
                    recurrence_id: series.rrule_raw.as_ref().map(|_| series.master.start),
                    is_exception: false,
                    rrule_raw: series.rrule_raw.clone(),
                    series_start: series.rrule_raw.as_ref().map(|_| series.master.start),
                },
            ),
        }
    }

    pub async fn get_event(
        &self,
        cal: &AccessibleCalendar,
        uid: &str,
        occurrence_start: Option<DateTime<Utc>>,
    ) -> AppResult<CalendarEvent> {
        match cal.kind {
            CalendarKind::Internal => {
                let caldav = self.caldav()?;
                let path = Self::internal_path(cal)?;
                let (series, _, _) = self.fetch_series(caldav, path, uid).await?;
                match occurrence_start {
                    Some(at) => series
                        .instance_at(at)
                        .map(|i| Self::map_instance(cal.item.id, i))
                        .ok_or_else(|| AppError::NotFound("Occurrence not found".into())),
                    None => Ok(Self::representative(cal.item.id, &series, None)),
                }
            }
            CalendarKind::Ical => {
                let Some((Some(body), _)) = self.kiosk_ical.cached_feed(cal.item.id).await? else {
                    return Err(AppError::NotFound("Event not found".into()));
                };
                let parsed: Vec<_> = ics::parse_vevents(&body)?
                    .into_iter()
                    .filter(|e| e.uid == uid)
                    .collect();
                let master_start = parsed
                    .iter()
                    .find(|e| e.recurrence_id.is_none())
                    .map(|e| e.start)
                    .ok_or_else(|| AppError::NotFound("Event not found".into()))?;
                let at = occurrence_start.unwrap_or(master_start);
                let window = Duration::days(MAX_WINDOW_DAYS);
                ics::expand_parsed(parsed, at - window, at + window)
                    .into_iter()
                    .find(|i| i.recurrence_id.map_or(i.start == at, |r| r == at))
                    .map(|i| Self::map_instance(cal.item.id, i))
                    .ok_or_else(|| AppError::NotFound("Occurrence not found".into()))
            }
        }
    }

    pub async fn create_event(
        &self,
        cal: &AccessibleCalendar,
        req: UpsertEventRequest,
    ) -> AppResult<CalendarEvent> {
        let caldav = self.caldav()?;
        let path = Self::internal_path(cal)?;
        let body = normalize_event(&req)?;
        let uid = Uuid::new_v4().to_string();
        let mut series = Series::single(uid.clone(), body);
        series.rrule_raw = req
            .rrule
            .as_ref()
            .map(|r| r.to_rrule(series.master.all_day));
        let ics_body = build_series_ics(&series);
        caldav
            .put_object(path, &uid, &ics_body, PutPrecondition::IfNoneMatch)
            .await?;
        Ok(Self::representative(cal.item.id, &series, None))
    }

    /// Edit an event. Non-recurring events (or scope `all` without an occurrence) are replaced
    /// outright; see `EditScope` for series semantics. `If-Match` turns a concurrent change into a
    /// 409 instead of silently winning.
    pub async fn update_event(
        &self,
        cal: &AccessibleCalendar,
        uid: &str,
        req: UpdateEventRequest,
    ) -> AppResult<CalendarEvent> {
        let caldav = self.caldav()?;
        let path = Self::internal_path(cal)?;
        let body = normalize_event(&req.event)?;
        let (mut series, etag, href) = self.fetch_series(caldav, path, uid).await?;
        let scope = if series.is_recurring() {
            req.scope
        } else {
            EditScope::All
        };

        match scope {
            EditScope::All => {
                // Edited from an occurrence: move the whole series by what the user moved that
                // occurrence (relative to the start they saw, which may be an override's).
                let (new_start, shift) = match (series.is_recurring(), req.occurrence_start) {
                    (true, Some(at)) => {
                        let seen = series.instance_at(at).map(|i| i.start).unwrap_or(at);
                        let delta = ics::wall_clock_delta(seen, body.start);
                        (
                            ics::shift_wall_clock(series.master.start, delta),
                            Some(delta),
                        )
                    }
                    _ => (body.start, None),
                };
                let new_end =
                    ics::shift_wall_clock(new_start, ics::wall_clock_delta(body.start, body.end));
                // Alarms, attendees, X-props a phone stored stay on the event.
                let extra = std::mem::take(&mut series.master.extra);
                series.master = SeriesEvent {
                    start: new_start,
                    end: new_end,
                    extra,
                    ..body
                };
                series.rrule_raw = match (&req.event.rrule, series.rule(), series.rrule_raw.clone())
                {
                    (Some(r), _, _) => Some(r.to_rrule(series.master.all_day)),
                    // A stored rule the UI cannot represent and no rule in the request: keep it.
                    (None, None, Some(raw)) => Some(raw),
                    _ => None,
                };
                if let (true, Some(delta)) = (series.is_recurring(), shift) {
                    series.exdates = series
                        .exdates
                        .iter()
                        .map(|d| ics::shift_wall_clock(*d, delta))
                        .collect();
                } else if !series.is_recurring() {
                    series.exdates.clear();
                }
                // Individual exceptions no longer line up with a changed series: reset them.
                series.overrides.clear();
                series.sequence += 1;
                let ics_body = build_series_ics(&series);
                caldav
                    .put_object_at(&href, &ics_body, PutPrecondition::IfMatch(etag.as_deref()))
                    .await?;
                Ok(Self::representative(cal.item.id, &series, Some(new_start)))
            }
            EditScope::This => {
                let at = require_occurrence(req.occurrence_start)?;
                if series.instance_at(at).is_none() && !series.overrides.contains_key(&at) {
                    return Err(AppError::NotFound("Occurrence not found".into()));
                }
                if body.all_day != series.master.all_day {
                    return Err(AppError::Validation(
                        "All-day can only be changed for the whole series".into(),
                    ));
                }
                series.exdates.retain(|d| *d != at);
                let extra = series
                    .overrides
                    .get(&at)
                    .map_or_else(|| series.master.extra.clone(), |o| o.extra.clone());
                series.overrides.insert(at, SeriesEvent { extra, ..body });
                series.sequence += 1;
                let ics_body = build_series_ics(&series);
                caldav
                    .put_object_at(&href, &ics_body, PutPrecondition::IfMatch(etag.as_deref()))
                    .await?;
                series
                    .instance_at(at)
                    .map(|i| Self::map_instance(cal.item.id, i))
                    .ok_or_else(|| AppError::Internal("edited occurrence vanished".into()))
            }
            EditScope::Following => {
                let at = require_occurrence(req.occurrence_start)?;
                if at <= series.master.start {
                    // From the first occurrence on = the whole series.
                    let req = UpdateEventRequest {
                        scope: EditScope::All,
                        ..req
                    };
                    return Box::pin(self.update_event(cal, uid, req)).await;
                }
                let old_rule = series.rule().ok_or_else(|| {
                    AppError::Validation("This series uses a rule that cannot be split".into())
                })?;
                let new_rule = req.event.rrule.clone();

                // New series from the edited occurrence on; later exceptions move along by what
                // the user moved this occurrence (wall clock, so DST does not skew them).
                let seen = series.instance_at(at).map(|i| i.start).unwrap_or(at);
                let delta = ics::wall_clock_delta(seen, body.start);
                let new_uid = Uuid::new_v4().to_string();
                let mut new_series = Series::single(
                    new_uid.clone(),
                    SeriesEvent {
                        extra: series.master.extra.clone(),
                        ..body
                    },
                );
                new_series.rrule_raw = new_rule.as_ref().map(|r| {
                    let mut r = r.clone();
                    // A count the user left untouched keeps counting the whole series.
                    if let (Some(n), Some(old_n)) = (r.count, old_rule.count) {
                        if n == old_n {
                            let elapsed = series
                                .recurrence()
                                .and_then(|rec| ics::occurrences_before(&rec, at))
                                .unwrap_or(0);
                            r.count = Some((n as usize).saturating_sub(elapsed).max(1) as u16);
                        }
                    }
                    r.to_rrule(new_series.master.all_day)
                });
                if new_series.is_recurring() {
                    new_series.exdates = series
                        .exdates
                        .iter()
                        .filter(|d| **d >= at)
                        .map(|d| ics::shift_wall_clock(*d, delta))
                        .collect();
                    new_series.overrides = series
                        .overrides
                        .iter()
                        .filter(|(rid, _)| **rid > at)
                        .map(|(rid, o)| (ics::shift_wall_clock(*rid, delta), o.clone()))
                        .collect();
                }

                // Old series ends just before the occurrence.
                let mut truncated = RecurrenceRule {
                    count: None,
                    ..old_rule
                };
                truncated.until = Some(until_before(at));
                series.rrule_raw = Some(truncated.to_rrule(series.master.all_day));
                series.exdates.retain(|d| *d < at);
                series.overrides.retain(|rid, _| *rid < at);
                series.sequence += 1;

                caldav
                    .put_object(
                        path,
                        &new_uid,
                        &build_series_ics(&new_series),
                        PutPrecondition::IfNoneMatch,
                    )
                    .await?;
                if let Err(e) = caldav
                    .put_object_at(
                        &href,
                        &build_series_ics(&series),
                        PutPrecondition::IfMatch(etag.as_deref()),
                    )
                    .await
                {
                    if let Err(cleanup) = caldav.delete_object(path, &new_uid).await {
                        tracing::warn!(uid = %new_uid, "could not remove split series after failed truncate: {cleanup}");
                    }
                    return Err(e);
                }
                Ok(Self::representative(cal.item.id, &new_series, None))
            }
        }
    }

    pub async fn delete_event(
        &self,
        cal: &AccessibleCalendar,
        uid: &str,
        q: &DeleteEventQuery,
    ) -> AppResult<()> {
        let caldav = self.caldav()?;
        let path = Self::internal_path(cal)?;
        let (mut series, etag, href) = self.fetch_series(caldav, path, uid).await?;
        let scope = if series.is_recurring() {
            q.scope
        } else {
            EditScope::All
        };

        match scope {
            EditScope::All => {
                if !caldav.delete_object_at(&href).await? {
                    return Err(AppError::NotFound("Event not found".into()));
                }
                Ok(())
            }
            EditScope::This => {
                let at = require_occurrence(q.occurrence_start)?;
                if series.instance_at(at).is_none() {
                    return Err(AppError::NotFound("Occurrence not found".into()));
                }
                series.overrides.remove(&at);
                if !series.exdates.contains(&at) {
                    series.exdates.push(at);
                }
                series.sequence += 1;
                caldav
                    .put_object_at(
                        &href,
                        &build_series_ics(&series),
                        PutPrecondition::IfMatch(etag.as_deref()),
                    )
                    .await?;
                Ok(())
            }
            EditScope::Following => {
                let at = require_occurrence(q.occurrence_start)?;
                if at <= series.master.start {
                    if !caldav.delete_object_at(&href).await? {
                        return Err(AppError::NotFound("Event not found".into()));
                    }
                    return Ok(());
                }
                let old_rule = series.rule().ok_or_else(|| {
                    AppError::Validation("This series uses a rule that cannot be split".into())
                })?;
                let mut truncated = RecurrenceRule {
                    count: None,
                    ..old_rule
                };
                truncated.until = Some(until_before(at));
                series.rrule_raw = Some(truncated.to_rrule(series.master.all_day));
                series.exdates.retain(|d| *d < at);
                series.overrides.retain(|rid, _| *rid < at);
                series.sequence += 1;
                caldav
                    .put_object_at(
                        &href,
                        &build_series_ics(&series),
                        PutPrecondition::IfMatch(etag.as_deref()),
                    )
                    .await?;
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::ics::{RecurrenceFreq, RecurrenceWeekday};

    fn req(start: &str, end: &str, all_day: bool) -> UpsertEventRequest {
        UpsertEventRequest {
            summary: "  Übung  ".into(),
            description: Some("".into()),
            location: Some(" Wache 1 ".into()),
            start_at: start.parse().unwrap(),
            end_at: end.parse().unwrap(),
            all_day,
            rrule: None,
        }
    }

    #[test]
    fn timed_event_round_trips_through_ics() {
        let body =
            normalize_event(&req("2026-03-10T09:00:00Z", "2026-03-10T11:30:00Z", false)).unwrap();
        let series = Series::single("abc-123".into(), body.clone());
        let ics_body = build_series_ics(&series);
        assert!(ics_body.contains("UID:abc-123\r\n"));
        assert!(ics_body.contains("DTSTART:20260310T090000Z\r\n"));
        assert!(ics_body.contains("SUMMARY:Übung\r\n"));
        assert!(ics_body.contains("LOCATION:Wache 1\r\n"));
        assert!(!ics_body.contains("DESCRIPTION"));

        let parsed = ics::expand_between(
            &ics_body,
            "2026-03-01T00:00:00Z".parse().unwrap(),
            "2026-04-01T00:00:00Z".parse().unwrap(),
        )
        .unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].uid, "abc-123");
        assert_eq!(parsed[0].start, body.start);
        assert_eq!(parsed[0].end, body.end);
        assert!(!parsed[0].all_day);
    }

    #[test]
    fn all_day_event_uses_luxembourg_dates() {
        // 23:30 UTC on the 10th is already the 11th in Luxembourg (CET).
        let body =
            normalize_event(&req("2026-03-10T23:30:00Z", "2026-03-10T23:30:00Z", true)).unwrap();
        let ics_body = build_series_ics(&Series::single("day-1".into(), body.clone()));
        assert!(ics_body.contains("DTSTART;VALUE=DATE:20260311\r\n"));
        assert!(ics_body.contains("DTEND;VALUE=DATE:20260312\r\n"));
    }

    #[test]
    fn rejects_end_before_start_and_empty_title() {
        assert!(matches!(
            normalize_event(&req("2026-03-10T11:00:00Z", "2026-03-10T09:00:00Z", false)),
            Err(AppError::Validation(_))
        ));
        let mut r = req("2026-03-10T09:00:00Z", "2026-03-10T10:00:00Z", false);
        r.summary = "   ".into();
        assert!(matches!(normalize_event(&r), Err(AppError::Validation(_))));
    }

    #[test]
    fn validates_recurrence_rules() {
        let mut r = req("2026-03-10T09:00:00Z", "2026-03-10T10:00:00Z", false);
        r.rrule = Some(RecurrenceRule {
            freq: RecurrenceFreq::Weekly,
            interval: 1,
            by_weekday: vec![RecurrenceWeekday::Tu],
            until: Some("2026-03-01T00:00:00Z".parse().unwrap()),
            count: None,
        });
        assert!(
            matches!(normalize_event(&r), Err(AppError::Validation(_))),
            "until before start"
        );
        r.rrule = Some(RecurrenceRule {
            freq: RecurrenceFreq::Daily,
            interval: 0,
            by_weekday: vec![],
            until: None,
            count: None,
        });
        assert!(
            matches!(normalize_event(&r), Err(AppError::Validation(_))),
            "interval 0"
        );
        r.rrule = Some(RecurrenceRule {
            freq: RecurrenceFreq::Daily,
            interval: 1,
            by_weekday: vec![],
            until: None,
            count: Some(10),
        });
        assert!(normalize_event(&r).is_ok());
    }

    #[test]
    fn rejects_control_characters_and_absurd_dates() {
        let mut r = req("2026-03-10T09:00:00Z", "2026-03-10T10:00:00Z", false);
        r.summary = "Bad\u{0}title".into();
        assert!(matches!(normalize_event(&r), Err(AppError::Validation(_))));
        let mut r = req("2026-03-10T09:00:00Z", "2026-03-10T10:00:00Z", false);
        r.description = Some("line1\nline2\ttab ok".into());
        assert!(normalize_event(&r).is_ok());

        // chrono's maximum year: must be a 400, never a panic.
        let far = req("+262142-12-31T00:00:00Z", "+262142-12-31T00:00:00Z", true);
        assert!(matches!(
            normalize_event(&far),
            Err(AppError::Validation(_))
        ));
        let q = EventWindowQuery {
            from: Some("+262142-12-31T00:00:00Z".parse().unwrap()),
            to: None,
        };
        assert!(matches!(resolve_window(&q), Err(AppError::Validation(_))));
        let q = EventWindowQuery {
            from: None,
            to: None,
        };
        assert!(resolve_window(&q).is_ok());
    }

    #[test]
    fn color_and_icon_validation() {
        assert_eq!(normalize_color(None).unwrap(), DEFAULT_COLOR);
        assert_eq!(normalize_color(Some("#ABCDEF")).unwrap(), "#abcdef");
        assert!(normalize_color(Some("red")).is_err());
        assert!(normalize_color(Some("#12345")).is_err());
        assert_eq!(normalize_icon(None).unwrap(), "calendar");
        assert_eq!(normalize_icon(Some("Flame")).unwrap(), "flame");
        assert!(normalize_icon(Some("rocket")).is_err());
    }

    #[test]
    fn update_request_flattens_event_fields() {
        let json = r#"{"summary":"X","startAt":"2026-03-10T09:00:00Z","endAt":"2026-03-10T10:00:00Z",
            "allDay":false,"rrule":{"freq":"weekly","byWeekday":["mo"]},"scope":"this",
            "occurrenceStart":"2026-03-17T09:00:00Z"}"#;
        let r: UpdateEventRequest = serde_json::from_str(json).unwrap();
        assert_eq!(r.scope, EditScope::This);
        assert_eq!(r.event.rrule.as_ref().unwrap().interval, 1);
        assert!(r.occurrence_start.is_some());
        let plain: UpdateEventRequest = serde_json::from_str(
            r#"{"summary":"X","startAt":"2026-03-10T09:00:00Z","endAt":"2026-03-10T10:00:00Z"}"#,
        )
        .unwrap();
        assert_eq!(plain.scope, EditScope::All);
        assert!(plain.event.rrule.is_none());
    }
}
