//! Kiosk display definitions: opaque token + unit list + JSON settings.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use std::collections::HashMap;
use uuid::Uuid;

use crate::error::{AppError, AppResult};

#[derive(Clone)]
pub struct KioskDisplayService {
    pool: PgPool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KioskUnitLayout {
    pub unit_id: Uuid,
    #[serde(default)]
    pub sort_order: i32,
    /// Width on a 12-column grid (1–12). Default 6 = half width on large screens.
    #[serde(default = "default_col_span")]
    pub col_span: u8,
    /// When `None`, use display-wide `shifts_before_current`.
    #[serde(default)]
    pub shifts_before_current: Option<i32>,
    /// When `None`, use display-wide `shifts_after_current`.
    #[serde(default)]
    pub shifts_after_current: Option<i32>,
}

fn default_col_span() -> u8 {
    6
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum KioskTheme {
    Light,
    Dark,
    System,
}

fn default_kiosk_theme() -> KioskTheme {
    KioskTheme::Dark
}

pub use crate::services::calendar_window::{
    CalendarWindowConfig, CalendarWindowMode as KioskCalendarWindowMode,
};

fn default_calendar_column_width() -> u8 {
    35
}

fn default_calendar_window_days() -> i32 {
    14
}

fn default_calendar_window_events() -> i32 {
    20
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KioskDisplaySettings {
    #[serde(default)]
    pub shifts_before_current: i32,
    #[serde(default = "default_shifts_after")]
    pub shifts_after_current: i32,
    #[serde(default = "default_true")]
    pub show_position_names: bool,
    #[serde(default = "default_true")]
    pub show_clock: bool,
    #[serde(default = "default_show_alarms")]
    pub show_alarms: bool,
    #[serde(default = "default_alarm_visible_minutes")]
    pub alarm_visible_minutes: i32,
    /// Rückmeldungen (counts and who is coming) on the active alarm. Only with `show_alarms`.
    #[serde(default = "default_true")]
    pub show_responses: bool,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default = "default_refresh_interval")]
    pub refresh_interval_seconds: i32,
    #[serde(default = "default_kiosk_theme")]
    pub theme: KioskTheme,
    /// Per-unit placement, width, and optional shift-window overrides.
    #[serde(default)]
    pub unit_layouts: Vec<KioskUnitLayout>,
    /// Width of the calendar column when calendars are shown (percent of main row).
    #[serde(default = "default_calendar_column_width")]
    pub calendar_column_width_percent: u8,
    #[serde(default)]
    pub calendar_window_mode: KioskCalendarWindowMode,
    #[serde(default = "default_calendar_window_days")]
    pub calendar_window_days: i32,
    #[serde(default = "default_calendar_window_events")]
    pub calendar_window_events: i32,
}

fn default_shifts_after() -> i32 {
    2
}

fn default_true() -> bool {
    true
}

fn default_refresh_interval() -> i32 {
    45
}

fn default_show_alarms() -> bool {
    true
}

fn default_alarm_visible_minutes() -> i32 {
    15
}

impl Default for KioskDisplaySettings {
    fn default() -> Self {
        Self {
            shifts_before_current: 0,
            shifts_after_current: default_shifts_after(),
            show_position_names: true,
            show_clock: true,
            show_alarms: default_show_alarms(),
            alarm_visible_minutes: default_alarm_visible_minutes(),
            show_responses: true,
            title: None,
            refresh_interval_seconds: default_refresh_interval(),
            theme: default_kiosk_theme(),
            unit_layouts: Vec::new(),
            calendar_column_width_percent: default_calendar_column_width(),
            calendar_window_mode: KioskCalendarWindowMode::default(),
            calendar_window_days: default_calendar_window_days(),
            calendar_window_events: default_calendar_window_events(),
        }
    }
}

impl From<&KioskDisplaySettings> for CalendarWindowConfig {
    fn from(settings: &KioskDisplaySettings) -> Self {
        CalendarWindowConfig {
            mode: settings.calendar_window_mode,
            days: settings.calendar_window_days,
            events: settings.calendar_window_events,
        }
        .clamped()
    }
}

impl KioskDisplaySettings {
    pub fn clamp_refresh_interval(&mut self) {
        self.refresh_interval_seconds = self.refresh_interval_seconds.clamp(15, 120);
    }

    pub fn clamp_alarm_visible_minutes(&mut self) {
        self.alarm_visible_minutes = self.alarm_visible_minutes.clamp(1, 120);
    }

    pub fn clamp_calendar_values(&mut self) {
        self.calendar_column_width_percent = self.calendar_column_width_percent.clamp(15, 60);
        self.calendar_window_days = self.calendar_window_days.clamp(1, 30);
        self.calendar_window_events = self.calendar_window_events.clamp(1, 100);
    }

    pub fn clamp_values(&mut self) {
        self.clamp_refresh_interval();
        self.clamp_alarm_visible_minutes();
        self.clamp_calendar_values();
    }

    pub fn from_db_value(v: &serde_json::Value) -> Self {
        serde_json::from_value(v.clone()).unwrap_or_default()
    }

    /// Keep only allowed units, add defaults for missing, clamp `col_span`, sort by `sort_order`.
    pub fn normalize_unit_layouts(&mut self, unit_ids: &[Uuid]) {
        let allowed: std::collections::HashSet<Uuid> = unit_ids.iter().copied().collect();
        self.unit_layouts.retain(|l| allowed.contains(&l.unit_id));
        let mut by_id: HashMap<Uuid, KioskUnitLayout> = self
            .unit_layouts
            .drain(..)
            .map(|l| (l.unit_id, l))
            .collect();

        let mut next = Vec::new();
        for (idx, uid) in unit_ids.iter().enumerate() {
            let mut l = by_id.remove(uid).unwrap_or_else(|| KioskUnitLayout {
                unit_id: *uid,
                sort_order: idx as i32,
                col_span: default_col_span(),
                shifts_before_current: None,
                shifts_after_current: None,
            });
            l.col_span = l.col_span.clamp(1, 12);
            next.push(l);
        }
        next.sort_by(|a, b| {
            a.sort_order
                .cmp(&b.sort_order)
                .then_with(|| a.unit_id.cmp(&b.unit_id))
        });
        self.unit_layouts = next;
    }

    /// Unit ids in visual order (layout `sort_order`, then stable fallback).
    pub fn ordered_unit_ids(&self, unit_ids: &[Uuid]) -> Vec<Uuid> {
        let mut v: Vec<(i32, usize, Uuid)> = unit_ids
            .iter()
            .enumerate()
            .map(|(idx, id)| {
                let so = self
                    .unit_layouts
                    .iter()
                    .find(|l| l.unit_id == *id)
                    .map(|l| l.sort_order)
                    .unwrap_or(1000 + idx as i32);
                (so, idx, *id)
            })
            .collect();
        v.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        v.into_iter().map(|(_, _, id)| id).collect()
    }

    pub fn effective_shift_window(&self, unit_id: Uuid) -> (i32, i32) {
        let layout = self.unit_layouts.iter().find(|l| l.unit_id == unit_id);
        let before = layout
            .and_then(|l| l.shifts_before_current)
            .unwrap_or(self.shifts_before_current)
            .max(0);
        let after = layout
            .and_then(|l| l.shifts_after_current)
            .unwrap_or(self.shifts_after_current)
            .max(0);
        (before, after)
    }

    pub fn col_span_for_unit(&self, unit_id: Uuid) -> u8 {
        self.unit_layouts
            .iter()
            .find(|l| l.unit_id == unit_id)
            .map(|l| l.col_span.clamp(1, 12))
            .unwrap_or_else(default_col_span)
    }
}

/// Inserted into request extensions after kiosk Bearer auth.
#[derive(Debug, Clone)]
pub struct KioskDisplayAuth {
    pub id: Uuid,
    pub name: String,
    pub settings: KioskDisplaySettings,
    pub unit_ids: Vec<Uuid>,
}

#[derive(Debug, sqlx::FromRow)]
#[allow(dead_code)]
struct KioskDisplayRow {
    id: Uuid,
    name: String,
    token_hash: String,
    unit_ids: Vec<Uuid>,
    settings: serde_json::Value,
    created_by: Option<Uuid>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    last_used_at: Option<DateTime<Utc>>,
    token_expires_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KioskDisplayListItem {
    pub id: Uuid,
    pub name: String,
    pub unit_ids: Vec<Uuid>,
    pub settings: KioskDisplaySettings,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
    pub token_expires_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KioskDisplayIcalFeedDetail {
    pub feed_id: Uuid,
    pub name: String,
    pub color: String,
    pub icon: String,
    pub refresh_interval_seconds: i32,
    pub sort_order: i32,
    pub fetched_at: Option<DateTime<Utc>>,
    pub last_error: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KioskDisplayDetailResponse {
    pub id: Uuid,
    pub name: String,
    pub unit_ids: Vec<Uuid>,
    pub settings: KioskDisplaySettings,
    pub ical_feeds: Vec<KioskDisplayIcalFeedDetail>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KioskDisplayCreateResponse {
    pub id: Uuid,
    pub name: String,
    pub unit_ids: Vec<Uuid>,
    pub settings: KioskDisplaySettings,
    pub plaintext_token: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateKioskDisplayRequest {
    pub name: String,
    pub unit_ids: Vec<Uuid>,
    #[serde(default)]
    pub settings: KioskDisplaySettings,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KioskDisplayIcalFeedInput {
    pub feed_id: Uuid,
    pub refresh_interval_seconds: i32,
    pub sort_order: i32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateKioskDisplayRequest {
    pub name: Option<String>,
    pub unit_ids: Option<Vec<Uuid>>,
    pub settings: Option<KioskDisplaySettings>,
    pub ical_feeds: Option<Vec<KioskDisplayIcalFeedInput>>,
}

impl KioskDisplayService {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Lifetime of a new or rotated kiosk token (`KIOSK_TOKEN_VALIDITY_DAYS`, default 365,
    /// 0 = never expires).
    fn token_validity_days() -> i32 {
        std::env::var("KIOSK_TOKEN_VALIDITY_DAYS")
            .ok()
            .and_then(|v| v.trim().parse::<i32>().ok())
            .filter(|d| (0..=3650).contains(d))
            .unwrap_or(365)
    }

    pub fn generate_token() -> String {
        format!(
            "oscar_kiosk_{}{}",
            Uuid::new_v4().as_simple(),
            Uuid::new_v4().as_simple()
        )
    }

    fn hash_token(token: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(token.as_bytes());
        format!("{:x}", hasher.finalize())
    }

    pub async fn resolve_by_token(&self, token: &str) -> AppResult<Option<KioskDisplayAuth>> {
        let t = token.trim();
        if t.is_empty() || t.len() > 300 {
            return Ok(None);
        }
        let hash = Self::hash_token(t);
        let row: Option<KioskDisplayRow> = sqlx::query_as(
            r#"SELECT id, name, token_hash, unit_ids, settings, created_by, created_at, updated_at, last_used_at, token_expires_at
               FROM kiosk_displays WHERE token_hash = $1"#,
        )
        .bind(&hash)
        .fetch_optional(&self.pool)
        .await?;

        let Some(row) = row else {
            return Ok(None);
        };

        // An expired token is as good as an unknown one.
        let expired: bool = sqlx::query_scalar(
            "SELECT COALESCE(token_expires_at <= NOW(), FALSE) FROM kiosk_displays WHERE id = $1",
        )
        .bind(row.id)
        .fetch_one(&self.pool)
        .await?;
        if expired {
            return Ok(None);
        }

        // Boards poll every few seconds: write the timestamp at most every five minutes.
        sqlx::query(
            "UPDATE kiosk_displays SET last_used_at = NOW() WHERE id = $1 AND (last_used_at IS NULL OR last_used_at < NOW() - INTERVAL '5 minutes')",
        )
        .bind(row.id)
        .execute(&self.pool)
        .await?;

        let mut settings = KioskDisplaySettings::from_db_value(&row.settings);
        settings.clamp_values();
        settings.normalize_unit_layouts(&row.unit_ids);

        Ok(Some(KioskDisplayAuth {
            id: row.id,
            name: row.name,
            settings,
            unit_ids: row.unit_ids,
        }))
    }

    pub async fn list_all(&self) -> AppResult<Vec<KioskDisplayListItem>> {
        let rows: Vec<KioskDisplayRow> = sqlx::query_as(
            r#"SELECT id, name, token_hash, unit_ids, settings, created_by, created_at, updated_at, last_used_at, token_expires_at
               FROM kiosk_displays ORDER BY name ASC"#,
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|r| {
                let mut s = KioskDisplaySettings::from_db_value(&r.settings);
                s.clamp_values();
                s.normalize_unit_layouts(&r.unit_ids);
                KioskDisplayListItem {
                    id: r.id,
                    name: r.name,
                    unit_ids: r.unit_ids,
                    settings: s,
                    created_at: r.created_at,
                    updated_at: r.updated_at,
                    last_used_at: r.last_used_at,
                    token_expires_at: r.token_expires_at,
                }
            })
            .collect())
    }

    pub async fn get_by_id(&self, id: Uuid) -> AppResult<Option<KioskDisplayDetailResponse>> {
        let row: Option<KioskDisplayRow> = sqlx::query_as(
            r#"SELECT id, name, token_hash, unit_ids, settings, created_by, created_at, updated_at, last_used_at, token_expires_at
               FROM kiosk_displays WHERE id = $1"#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(|r| {
            let mut s = KioskDisplaySettings::from_db_value(&r.settings);
            s.clamp_values();
            s.normalize_unit_layouts(&r.unit_ids);
            KioskDisplayDetailResponse {
                id: r.id,
                name: r.name,
                unit_ids: r.unit_ids,
                settings: s,
                ical_feeds: Vec::new(),
                created_at: r.created_at,
                updated_at: r.updated_at,
            }
        }))
    }

    pub async fn create(
        &self,
        req: CreateKioskDisplayRequest,
        created_by: Uuid,
    ) -> AppResult<KioskDisplayCreateResponse> {
        let name = req.name.trim().to_string();
        if name.is_empty() {
            return Err(AppError::Validation("name is required".into()));
        }
        if req.unit_ids.is_empty() {
            return Err(AppError::Validation("at least one unit is required".into()));
        }

        let mut settings = req.settings;
        settings.clamp_values();
        settings.normalize_unit_layouts(&req.unit_ids);
        let settings_json = serde_json::to_value(&settings)
            .map_err(|e| AppError::Internal(format!("serialize settings: {e}")))?;

        let plaintext = Self::generate_token();
        let token_hash = Self::hash_token(&plaintext);

        let id: Uuid = sqlx::query_scalar(
            r#"INSERT INTO kiosk_displays (name, token_hash, unit_ids, settings, created_by, token_expires_at)
               VALUES ($1, $2, $3, $4, $5, CASE WHEN $6 > 0 THEN NOW() + make_interval(days => $6) END)
               RETURNING id"#,
        )
        .bind(&name)
        .bind(&token_hash)
        .bind(&req.unit_ids)
        .bind(settings_json)
        .bind(created_by)
        .bind(Self::token_validity_days())
        .fetch_one(&self.pool)
        .await?;

        Ok(KioskDisplayCreateResponse {
            id,
            name,
            unit_ids: req.unit_ids,
            settings,
            plaintext_token: plaintext,
        })
    }

    pub async fn update(&self, id: Uuid, req: UpdateKioskDisplayRequest) -> AppResult<()> {
        let row: Option<KioskDisplayRow> = sqlx::query_as(
            r#"SELECT id, name, token_hash, unit_ids, settings, created_by, created_at, updated_at, last_used_at, token_expires_at
               FROM kiosk_displays WHERE id = $1"#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;

        let Some(mut row) = row else {
            return Err(AppError::NotFound("Kiosk display not found".into()));
        };

        if let Some(n) = &req.name {
            let n = n.trim();
            if n.is_empty() {
                return Err(AppError::Validation("name cannot be empty".into()));
            }
            row.name = n.to_string();
        }
        if let Some(u) = &req.unit_ids {
            if u.is_empty() {
                return Err(AppError::Validation("at least one unit is required".into()));
            }
            row.unit_ids = u.clone();
        }

        let mut settings = if let Some(s) = req.settings {
            s
        } else {
            KioskDisplaySettings::from_db_value(&row.settings)
        };
        settings.clamp_values();
        settings.normalize_unit_layouts(&row.unit_ids);
        let settings_json = serde_json::to_value(&settings)
            .map_err(|e| AppError::Internal(format!("serialize settings: {e}")))?;

        sqlx::query(
            r#"UPDATE kiosk_displays SET name = $2, unit_ids = $3, settings = $4, updated_at = NOW()
               WHERE id = $1"#,
        )
        .bind(id)
        .bind(&row.name)
        .bind(&row.unit_ids)
        .bind(settings_json)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn delete(&self, id: Uuid) -> AppResult<bool> {
        let res = sqlx::query("DELETE FROM kiosk_displays WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn rotate_token(&self, id: Uuid) -> AppResult<Option<String>> {
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM kiosk_displays WHERE id = $1)")
                .bind(id)
                .fetch_one(&self.pool)
                .await?;

        if !exists {
            return Ok(None);
        }

        let plaintext = Self::generate_token();
        let token_hash = Self::hash_token(&plaintext);

        sqlx::query(
            "UPDATE kiosk_displays SET token_hash = $2, updated_at = NOW(), \
             token_expires_at = CASE WHEN $3 > 0 THEN NOW() + make_interval(days => $3) END WHERE id = $1",
        )
        .bind(id)
        .bind(&token_hash)
        .bind(Self::token_validity_days())
            .execute(&self.pool)
            .await?;

        Ok(Some(plaintext))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support;

    #[tokio::test]
    async fn expired_kiosk_token_stops_working_and_rotation_renews_it() {
        let Some(pool) = test_support::pool().await else {
            return;
        };
        let service = KioskDisplayService::new(pool.clone());
        let user = test_support::user(&pool).await;
        let unit: Uuid = sqlx::query_scalar("INSERT INTO units (name) VALUES ($1) RETURNING id")
            .bind(test_support::unique_name("kiosk-unit"))
            .fetch_one(&pool)
            .await
            .unwrap();
        let created = service
            .create(
                CreateKioskDisplayRequest {
                    name: "Test board".into(),
                    unit_ids: vec![unit],
                    settings: KioskDisplaySettings::default(),
                },
                user,
            )
            .await
            .unwrap();
        assert!(service
            .resolve_by_token(&created.plaintext_token)
            .await
            .unwrap()
            .is_some());

        sqlx::query("UPDATE kiosk_displays SET token_expires_at = NOW() - INTERVAL '1 minute' WHERE id = $1")
            .bind(created.id)
            .execute(&pool)
            .await
            .unwrap();
        assert!(service
            .resolve_by_token(&created.plaintext_token)
            .await
            .unwrap()
            .is_none());

        let fresh = service.rotate_token(created.id).await.unwrap().unwrap();
        assert!(service.resolve_by_token(&fresh).await.unwrap().is_some());

        service.delete(created.id).await.unwrap();
        test_support::delete_unit(&pool, unit).await;
        test_support::delete_user(&pool, user).await;
    }

    #[test]
    fn settings_from_before_show_responses_default_to_showing_them() {
        let settings: KioskDisplaySettings =
            serde_json::from_value(serde_json::json!({ "showAlarms": true })).unwrap();
        assert!(settings.show_responses);
        assert!(KioskDisplaySettings::default().show_responses);

        let off: KioskDisplaySettings =
            serde_json::from_value(serde_json::json!({ "showResponses": false })).unwrap();
        assert!(!off.show_responses);
    }
}
