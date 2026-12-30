//! Activities (Schulung / Übung / Wartung) per group with attendance and one-click surveys.
//!
//! A survey is opened by a manager or by the scheduler at `survey_opens_at`; every active
//! group member gets two single-purpose tokens (Anmelden / Abmelden) by mail plus a push. It
//! closes automatically `survey_close_hours` before `start_at`. Tokens are stored as SHA-256
//! only; the plaintext is returned once from [`ActivityService::open_survey`] and goes into
//! the mail, never into logs or the audit trail.

use chrono::{DateTime, Datelike, Duration, NaiveDate, TimeZone, Utc, Weekday};
use chrono_tz::Europe::Luxembourg;
use rand::RngCore;
use serde::{Deserialize, Deserializer, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::error::{AppError, AppResult};

pub const PERMISSION_VIEW_ALL: &str = "activities:view_all";
pub const PERMISSION_MANAGE: &str = "activities:manage";
pub const PERMISSION_MANAGE_CATEGORIES: &str = "activities:manage_categories";

pub const MSG_SURVEY_ENDED: &str = "Die Umfrage ist beendet.";
pub const MSG_TOKEN_INVALID: &str = "Dieser Link ist ungültig oder abgelaufen.";
pub const MSG_CATEGORY_IN_USE: &str =
    "Kategorie wird von Aktivitäten verwendet – stattdessen deaktivieren";
pub const MSG_ACTIVITY_NOT_FOUND: &str = "Aktivität nicht gefunden";
pub const MSG_SURVEY_TOO_LATE: &str =
    "Umfrage kann nicht mehr gestartet werden: der Anmeldeschluss liegt bereits in der Vergangenheit";

const MAX_WINDOW_DAYS: i64 = 366;
const MAX_CATEGORY_NAME_LEN: usize = 100;
const MAX_DESCRIPTION_LEN: usize = 4000;

// ---------------------------------------------------------------------------------------------
// Wire types
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParticipantState {
    Present,
    Excused,
    Absent,
}

impl ParticipantState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Present => "present",
            Self::Excused => "excused",
            Self::Absent => "absent",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value {
            "present" => Some(Self::Present),
            "excused" => Some(Self::Excused),
            "absent" => Some(Self::Absent),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SurveyAnswer {
    Present,
    Excused,
}

impl SurveyAnswer {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Present => "present",
            Self::Excused => "excused",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value {
            "present" => Some(Self::Present),
            "excused" => Some(Self::Excused),
            _ => None,
        }
    }

    pub fn as_state(self) -> ParticipantState {
        match self {
            Self::Present => ParticipantState::Present,
            Self::Excused => ParticipantState::Excused,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SurveyState {
    NotStarted,
    Open,
    Closed,
}

impl SurveyState {
    fn parse(value: &str) -> Self {
        match value {
            "open" => Self::Open,
            "closed" => Self::Closed,
            _ => Self::NotStarted,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParticipantSource {
    Manager,
    Survey,
}

impl ParticipantSource {
    fn parse(value: &str) -> Option<Self> {
        match value {
            "manager" => Some(Self::Manager),
            "survey" => Some(Self::Survey),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ActivityStatusFilter {
    #[default]
    All,
    Open,
    Closed,
}

impl ActivityStatusFilter {
    fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Open => "open",
            Self::Closed => "closed",
        }
    }
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct ActivityCategory {
    pub id: Uuid,
    pub name: String,
    pub sort_order: i32,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct ActivityGroupOption {
    pub id: Uuid,
    pub name: String,
    pub parent_id: Option<Uuid>,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ParticipantCounts {
    pub present: i64,
    pub excused: i64,
    pub absent: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityListItem {
    pub id: Uuid,
    pub category_id: Uuid,
    pub category_name: String,
    pub group_id: Uuid,
    pub group_name: String,
    pub description: Option<String>,
    pub start_at: DateTime<Utc>,
    pub end_at: DateTime<Utc>,
    pub survey_state: SurveyState,
    pub survey_opens_at: Option<DateTime<Utc>>,
    pub survey_closes_at: Option<DateTime<Utc>>,
    pub closed_at: Option<DateTime<Utc>>,
    pub is_member: bool,
    pub my_state: Option<ParticipantState>,
    /// Only for callers with `activities:view_all` / `activities:manage`.
    pub counts: Option<ParticipantCounts>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityParticipant {
    pub user_id: Uuid,
    pub display_name: String,
    pub handle: String,
    pub state: Option<ParticipantState>,
    pub source: Option<ParticipantSource>,
    pub is_member: bool,
    pub updated_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityDetail {
    #[serde(flatten)]
    pub item: ActivityListItem,
    pub calendar_id: Option<Uuid>,
    pub calendar_event_uid: Option<String>,
    pub survey_opened_at: Option<DateTime<Utc>>,
    pub survey_closed_at: Option<DateTime<Utc>>,
    pub closed_by_name: Option<String>,
    pub created_by_name: Option<String>,
    /// `None` for plain members.
    pub participants: Option<Vec<ActivityParticipant>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenSurveyItem {
    pub id: Uuid,
    pub category_name: String,
    pub group_name: String,
    pub description: Option<String>,
    pub start_at: DateTime<Utc>,
    pub end_at: DateTime<Utc>,
    pub survey_closes_at: Option<DateTime<Utc>>,
    pub my_state: Option<ParticipantState>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SurveyTokenResult {
    pub activity_id: Uuid,
    pub category_name: String,
    pub group_name: String,
    pub start_at: DateTime<Utc>,
    pub end_at: DateTime<Utc>,
    pub answer: SurveyAnswer,
    pub state: ParticipantState,
}

/// Plaintext tokens for one member; only ever lives in the return value of `open_survey`.
#[derive(Clone)]
pub struct SurveyInvite {
    pub user_id: Uuid,
    pub email: Option<String>,
    pub display_name: String,
    pub present_token: String,
    pub excused_token: String,
}

/// Never prints the tokens: a stray `{:?}` must not put working answer links into the logs.
impl std::fmt::Debug for SurveyInvite {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SurveyInvite")
            .field("user_id", &self.user_id)
            .field("email", &self.email)
            .field("display_name", &self.display_name)
            .field("present_token", &"<redacted>")
            .field("excused_token", &"<redacted>")
            .finish()
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateActivityRequest {
    pub category_id: Uuid,
    pub group_id: Uuid,
    #[serde(default)]
    pub description: Option<String>,
    pub start_at: DateTime<Utc>,
    pub end_at: DateTime<Utc>,
    #[serde(default)]
    pub survey_opens_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub calendar_id: Option<Uuid>,
    #[serde(default)]
    pub calendar_event_uid: Option<String>,
}

/// Absent field = unchanged, `null` = cleared.
fn double_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpdateActivityRequest {
    #[serde(default)]
    pub category_id: Option<Uuid>,
    #[serde(default)]
    pub group_id: Option<Uuid>,
    #[serde(default, deserialize_with = "double_option")]
    pub description: Option<Option<String>>,
    #[serde(default)]
    pub start_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub end_at: Option<DateTime<Utc>>,
    #[serde(default, deserialize_with = "double_option")]
    pub survey_opens_at: Option<Option<DateTime<Utc>>>,
    #[serde(default, deserialize_with = "double_option")]
    pub calendar_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "double_option")]
    pub calendar_event_uid: Option<Option<String>>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateCategoryRequest {
    pub name: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCategoryRequest {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub is_active: Option<bool>,
    #[serde(default)]
    pub sort_order: Option<i32>,
}

#[derive(Debug, Clone, Copy)]
pub struct ActivityListFilters {
    pub from: DateTime<Utc>,
    pub to: DateTime<Utc>,
    pub group_id: Option<Uuid>,
    pub category_id: Option<Uuid>,
    pub status: ActivityStatusFilter,
}

/// Who is looking: `privileged` callers (view_all / manage) see every group, counts and
/// participants; everyone else sees only their own groups and their own state.
#[derive(Debug, Clone, Copy)]
pub struct Viewer {
    pub user_id: Uuid,
    pub privileged: bool,
}

impl Viewer {
    /// Scheduler / system context: privileged, member of nothing.
    pub fn system() -> Self {
        Self {
            user_id: Uuid::nil(),
            privileged: true,
        }
    }
}

/// What `update` did besides saving fields.
#[derive(Debug, Clone)]
pub struct UpdateOutcome {
    pub detail: ActivityDetail,
    /// `start_at` moved so close that an open survey was closed on the spot.
    pub survey_closed_by_change: bool,
}

/// A scheduled open that is due.
#[derive(Debug, Clone, Copy, sqlx::FromRow)]
pub struct DueScheduledOpen {
    pub id: Uuid,
    pub start_at: DateTime<Utc>,
}

// ---------------------------------------------------------------------------------------------
// Pure helpers
// ---------------------------------------------------------------------------------------------

pub fn survey_closes_at(start_at: DateTime<Utc>, hours_before_start: i64) -> DateTime<Utc> {
    start_at - Duration::hours(hours_before_start.max(0))
}

pub fn can_open_survey(
    now: DateTime<Utc>,
    start_at: DateTime<Utc>,
    hours_before_start: i64,
) -> bool {
    now < survey_closes_at(start_at, hours_before_start)
}

/// 64 lowercase hex characters (SHA-256-sized, the shape `generate_token` produces).
pub fn is_valid_token_shape(token: &str) -> bool {
    token.len() == 64
        && token
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// "Mi, 12.11.2026 19:00" in Europe/Luxembourg.
pub fn format_lux_datetime(dt: DateTime<Utc>) -> String {
    let local = dt.with_timezone(&Luxembourg);
    let weekday = match local.weekday() {
        Weekday::Mon => "Mo",
        Weekday::Tue => "Di",
        Weekday::Wed => "Mi",
        Weekday::Thu => "Do",
        Weekday::Fri => "Fr",
        Weekday::Sat => "Sa",
        Weekday::Sun => "So",
    };
    format!("{weekday}, {}", local.format("%d.%m.%Y %H:%M"))
}

/// "{Kategorie} · {Datum}" — the label every client shows (there is no title).
pub fn activity_label(category_name: &str, start_at: DateTime<Utc>) -> String {
    format!(
        "{} · {}",
        category_name.trim(),
        format_lux_datetime(start_at)
    )
}

/// `[first of this month, first of next month)` in Europe/Luxembourg.
pub fn default_month_window(now: DateTime<Utc>) -> Option<(DateTime<Utc>, DateTime<Utc>)> {
    let local = now.with_timezone(&Luxembourg);
    let (year, month) = (local.year(), local.month());
    let (next_year, next_month) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    let start = NaiveDate::from_ymd_opt(year, month, 1)?.and_hms_opt(0, 0, 0)?;
    let end = NaiveDate::from_ymd_opt(next_year, next_month, 1)?.and_hms_opt(0, 0, 0)?;
    let start = Luxembourg.from_local_datetime(&start).earliest()?;
    let end = Luxembourg.from_local_datetime(&end).earliest()?;
    Some((start.with_timezone(&Utc), end.with_timezone(&Utc)))
}

fn generate_token() -> String {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn hash_token(token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    format!("{:x}", hasher.finalize())
}

/// Unique-index (23505) or FK (23503) violations from a concurrent write become a 409 instead of
/// leaking as a 500; everything else passes through.
fn constraint_conflict(error: sqlx::Error, message: &str) -> AppError {
    if let sqlx::Error::Database(db) = &error {
        if matches!(db.code().as_deref(), Some("23505") | Some("23503")) {
            return AppError::Conflict(message.to_string());
        }
    }
    AppError::Database(error)
}

fn normalize_description(value: Option<String>) -> AppResult<Option<String>> {
    let Some(value) = value else {
        return Ok(None);
    };
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.chars().count() > MAX_DESCRIPTION_LEN {
        return Err(AppError::Validation(format!(
            "Beschreibung darf höchstens {MAX_DESCRIPTION_LEN} Zeichen lang sein"
        )));
    }
    Ok(Some(trimmed.to_string()))
}

fn normalize_category_name(value: &str) -> AppResult<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("Name darf nicht leer sein".into()));
    }
    if trimmed.chars().count() > MAX_CATEGORY_NAME_LEN {
        return Err(AppError::Validation(format!(
            "Name darf höchstens {MAX_CATEGORY_NAME_LEN} Zeichen lang sein"
        )));
    }
    Ok(trimmed.to_string())
}

fn validate_times(start_at: DateTime<Utc>, end_at: DateTime<Utc>) -> AppResult<()> {
    if end_at <= start_at {
        return Err(AppError::Validation(
            "Ende muss nach dem Beginn liegen".into(),
        ));
    }
    Ok(())
}

fn validate_survey_opens_at(
    survey_opens_at: Option<DateTime<Utc>>,
    start_at: DateTime<Utc>,
    hours_before_start: i64,
) -> AppResult<()> {
    if let Some(opens_at) = survey_opens_at {
        if opens_at >= survey_closes_at(start_at, hours_before_start) {
            return Err(AppError::Validation(
                "Umfragestart muss vor dem Beginn liegen".into(),
            ));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Rows
// ---------------------------------------------------------------------------------------------

/// `$1` is always the viewer's user id.
macro_rules! activity_select {
    () => {
        r#"
        SELECT
            a.id,
            a.category_id,
            c.name AS category_name,
            a.group_id,
            g.name AS group_name,
            a.description,
            a.start_at,
            a.end_at,
            a.calendar_id,
            a.calendar_event_uid,
            a.survey_state,
            a.survey_opens_at,
            a.survey_opened_at,
            a.survey_closes_at,
            a.survey_closed_at,
            a.closed_at,
            COALESCE(NULLIF(TRIM(CONCAT_WS(' ', cb.firstname, cb.name)), ''), cb.handle) AS closed_by_name,
            COALESCE(NULLIF(TRIM(CONCAT_WS(' ', cr.firstname, cr.name)), ''), cr.handle) AS created_by_name,
            EXISTS (
                SELECT 1 FROM user_groups ug
                WHERE ug.group_id = a.group_id AND ug.user_id = $1
            ) AS is_member,
            (
                SELECT p.state FROM activity_participants p
                WHERE p.activity_id = a.id AND p.user_id = $1
            ) AS my_state,
            (SELECT COUNT(*) FROM activity_participants p WHERE p.activity_id = a.id AND p.state = 'present') AS present_count,
            (SELECT COUNT(*) FROM activity_participants p WHERE p.activity_id = a.id AND p.state = 'excused') AS excused_count,
            (SELECT COUNT(*) FROM activity_participants p WHERE p.activity_id = a.id AND p.state = 'absent') AS absent_count
        FROM activities a
        JOIN activity_categories c ON c.id = a.category_id
        JOIN groups g ON g.id = a.group_id
        LEFT JOIN users cb ON cb.id = a.closed_by
        LEFT JOIN users cr ON cr.id = a.created_by
        "#
    };
}

#[derive(Debug, Clone, sqlx::FromRow)]
struct ActivityRow {
    id: Uuid,
    category_id: Uuid,
    category_name: String,
    group_id: Uuid,
    group_name: String,
    description: Option<String>,
    start_at: DateTime<Utc>,
    end_at: DateTime<Utc>,
    calendar_id: Option<Uuid>,
    calendar_event_uid: Option<String>,
    survey_state: String,
    survey_opens_at: Option<DateTime<Utc>>,
    survey_opened_at: Option<DateTime<Utc>>,
    survey_closes_at: Option<DateTime<Utc>>,
    survey_closed_at: Option<DateTime<Utc>>,
    closed_at: Option<DateTime<Utc>>,
    closed_by_name: Option<String>,
    created_by_name: Option<String>,
    is_member: bool,
    my_state: Option<String>,
    present_count: i64,
    excused_count: i64,
    absent_count: i64,
}

impl ActivityRow {
    fn survey_state(&self) -> SurveyState {
        SurveyState::parse(&self.survey_state)
    }

    fn is_closed(&self) -> bool {
        self.closed_at.is_some()
    }

    fn into_list_item(self, viewer: Viewer) -> ActivityListItem {
        let counts = viewer.privileged.then_some(ParticipantCounts {
            present: self.present_count,
            excused: self.excused_count,
            absent: self.absent_count,
        });
        ActivityListItem {
            id: self.id,
            category_id: self.category_id,
            category_name: self.category_name,
            group_id: self.group_id,
            group_name: self.group_name,
            description: self.description,
            start_at: self.start_at,
            end_at: self.end_at,
            survey_state: SurveyState::parse(&self.survey_state),
            survey_opens_at: self.survey_opens_at,
            survey_closes_at: self.survey_closes_at,
            closed_at: self.closed_at,
            is_member: self.is_member,
            my_state: self.my_state.as_deref().and_then(ParticipantState::parse),
            counts,
        }
    }

    fn into_detail(
        self,
        viewer: Viewer,
        participants: Option<Vec<ActivityParticipant>>,
    ) -> ActivityDetail {
        let calendar_id = self.calendar_id;
        let calendar_event_uid = self.calendar_event_uid.clone();
        let survey_opened_at = self.survey_opened_at;
        let survey_closed_at = self.survey_closed_at;
        let closed_by_name = self.closed_by_name.clone();
        let created_by_name = self.created_by_name.clone();
        ActivityDetail {
            item: self.into_list_item(viewer),
            calendar_id,
            calendar_event_uid,
            survey_opened_at,
            survey_closed_at,
            closed_by_name,
            created_by_name,
            participants,
        }
    }
}

/// The editable columns, read under `FOR UPDATE` inside a transaction.
#[derive(Debug, Clone, sqlx::FromRow)]
struct LockedActivity {
    category_id: Uuid,
    group_id: Uuid,
    description: Option<String>,
    start_at: DateTime<Utc>,
    end_at: DateTime<Utc>,
    calendar_id: Option<Uuid>,
    calendar_event_uid: Option<String>,
    survey_state: String,
    survey_opens_at: Option<DateTime<Utc>>,
    survey_closes_at: Option<DateTime<Utc>>,
    closed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
struct ParticipantRow {
    user_id: Uuid,
    display_name: String,
    handle: String,
    state: Option<String>,
    source: Option<String>,
    is_member: bool,
    updated_at: Option<DateTime<Utc>>,
}

impl From<ParticipantRow> for ActivityParticipant {
    fn from(row: ParticipantRow) -> Self {
        Self {
            user_id: row.user_id,
            display_name: row.display_name,
            handle: row.handle,
            state: row.state.as_deref().and_then(ParticipantState::parse),
            source: row.source.as_deref().and_then(ParticipantSource::parse),
            is_member: row.is_member,
            updated_at: row.updated_at,
        }
    }
}

#[derive(Debug, Clone, sqlx::FromRow)]
struct MemberRow {
    user_id: Uuid,
    email: Option<String>,
    display_name: String,
}

#[derive(Debug, Clone, sqlx::FromRow)]
struct OpenSurveyRow {
    id: Uuid,
    category_name: String,
    group_name: String,
    description: Option<String>,
    start_at: DateTime<Utc>,
    end_at: DateTime<Utc>,
    survey_closes_at: Option<DateTime<Utc>>,
    my_state: Option<String>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
struct TokenRow {
    token_id: Uuid,
    activity_id: Uuid,
    user_id: Uuid,
    answer: String,
    expires_at: DateTime<Utc>,
    survey_state: String,
    closed_at: Option<DateTime<Utc>>,
    category_name: String,
    group_name: String,
    start_at: DateTime<Utc>,
    end_at: DateTime<Utc>,
    is_active_member: bool,
}

// ---------------------------------------------------------------------------------------------
// Service
// ---------------------------------------------------------------------------------------------

#[derive(Clone)]
pub struct ActivityService {
    pool: PgPool,
    survey_close_hours: i64,
}

impl ActivityService {
    pub fn new(pool: PgPool, survey_close_hours: i64) -> Self {
        Self {
            pool,
            survey_close_hours: survey_close_hours.max(0),
        }
    }

    pub fn survey_close_hours(&self) -> i64 {
        self.survey_close_hours
    }

    pub fn survey_closes_at_for(&self, start_at: DateTime<Utc>) -> DateTime<Utc> {
        survey_closes_at(start_at, self.survey_close_hours)
    }

    // --- Categories ---------------------------------------------------------------------------

    pub async fn list_categories(&self) -> AppResult<Vec<ActivityCategory>> {
        Ok(sqlx::query_as::<_, ActivityCategory>(
            r#"
            SELECT id, name, sort_order, is_active, created_at, updated_at
            FROM activity_categories
            ORDER BY sort_order, LOWER(name)
            "#,
        )
        .fetch_all(&self.pool)
        .await?)
    }

    pub async fn get_category(&self, id: Uuid) -> AppResult<ActivityCategory> {
        sqlx::query_as::<_, ActivityCategory>(
            r#"
            SELECT id, name, sort_order, is_active, created_at, updated_at
            FROM activity_categories WHERE id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Kategorie nicht gefunden".into()))
    }

    async fn category_name_taken(&self, name: &str, except: Option<Uuid>) -> AppResult<bool> {
        let existing: Option<Uuid> = sqlx::query_scalar(
            r#"
            SELECT id FROM activity_categories
            WHERE LOWER(name) = LOWER($1) AND ($2::uuid IS NULL OR id <> $2)
            "#,
        )
        .bind(name)
        .bind(except)
        .fetch_optional(&self.pool)
        .await?;
        Ok(existing.is_some())
    }

    pub async fn create_category(
        &self,
        req: &CreateCategoryRequest,
    ) -> AppResult<ActivityCategory> {
        let name = normalize_category_name(&req.name)?;
        if self.category_name_taken(&name, None).await? {
            return Err(AppError::Conflict("Kategorie existiert bereits".into()));
        }
        let item = sqlx::query_as::<_, ActivityCategory>(
            r#"
            INSERT INTO activity_categories (name, sort_order)
            VALUES ($1, (SELECT COALESCE(MAX(sort_order), 0) + 10 FROM activity_categories))
            RETURNING id, name, sort_order, is_active, created_at, updated_at
            "#,
        )
        .bind(&name)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| constraint_conflict(e, "Kategorie existiert bereits"))?;
        Ok(item)
    }

    pub async fn update_category(
        &self,
        id: Uuid,
        req: &UpdateCategoryRequest,
    ) -> AppResult<ActivityCategory> {
        let current = self.get_category(id).await?;
        let name = match &req.name {
            Some(name) => normalize_category_name(name)?,
            None => current.name.clone(),
        };
        if name.to_lowercase() != current.name.to_lowercase()
            && self.category_name_taken(&name, Some(id)).await?
        {
            return Err(AppError::Conflict("Kategorie existiert bereits".into()));
        }
        let item = sqlx::query_as::<_, ActivityCategory>(
            r#"
            UPDATE activity_categories
            SET name = $2, is_active = $3, sort_order = $4, updated_at = NOW()
            WHERE id = $1
            RETURNING id, name, sort_order, is_active, created_at, updated_at
            "#,
        )
        .bind(id)
        .bind(&name)
        .bind(req.is_active.unwrap_or(current.is_active))
        .bind(req.sort_order.unwrap_or(current.sort_order))
        .fetch_one(&self.pool)
        .await
        .map_err(|e| constraint_conflict(e, "Kategorie existiert bereits"))?;
        Ok(item)
    }

    pub async fn delete_category(&self, id: Uuid) -> AppResult<()> {
        let in_use: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM activities WHERE category_id = $1")
                .bind(id)
                .fetch_one(&self.pool)
                .await?;
        if in_use > 0 {
            return Err(AppError::Conflict(MSG_CATEGORY_IN_USE.into()));
        }
        let rows = sqlx::query("DELETE FROM activity_categories WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(|e| constraint_conflict(e, MSG_CATEGORY_IN_USE))?;
        if rows.rows_affected() == 0 {
            return Err(AppError::NotFound("Kategorie nicht gefunden".into()));
        }
        Ok(())
    }

    async fn require_active_category(&self, id: Uuid) -> AppResult<()> {
        let is_active: Option<bool> =
            sqlx::query_scalar("SELECT is_active FROM activity_categories WHERE id = $1")
                .bind(id)
                .fetch_optional(&self.pool)
                .await?;
        match is_active {
            Some(true) => Ok(()),
            Some(false) => Err(AppError::Validation("Kategorie ist deaktiviert".into())),
            None => Err(AppError::Validation("Kategorie nicht gefunden".into())),
        }
    }

    // --- Groups -------------------------------------------------------------------------------

    pub async fn list_groups_for(&self, viewer: Viewer) -> AppResult<Vec<ActivityGroupOption>> {
        Ok(sqlx::query_as::<_, ActivityGroupOption>(
            r#"
            SELECT g.id, g.name, g.parent_id
            FROM groups g
            WHERE $1::bool OR EXISTS (
                SELECT 1 FROM user_groups ug WHERE ug.group_id = g.id AND ug.user_id = $2
            )
            ORDER BY LOWER(g.name)
            "#,
        )
        .bind(viewer.privileged)
        .bind(viewer.user_id)
        .fetch_all(&self.pool)
        .await?)
    }

    async fn require_group(&self, id: Uuid) -> AppResult<()> {
        let exists: Option<Uuid> = sqlx::query_scalar("SELECT id FROM groups WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
        exists
            .map(|_| ())
            .ok_or_else(|| AppError::Validation("Gruppe nicht gefunden".into()))
    }

    async fn require_calendar(&self, id: Uuid) -> AppResult<()> {
        let exists: Option<Uuid> = sqlx::query_scalar("SELECT id FROM calendars WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
        exists
            .map(|_| ())
            .ok_or_else(|| AppError::Validation("Kalender nicht gefunden".into()))
    }

    /// Direct `user_groups` membership of an active account in the activity's group.
    pub async fn is_active_member(&self, activity_id: Uuid, user_id: Uuid) -> AppResult<bool> {
        Ok(sqlx::query_scalar(
            r#"
            SELECT EXISTS (
                SELECT 1
                FROM activities a
                JOIN user_groups ug ON ug.group_id = a.group_id
                JOIN users u ON u.id = ug.user_id
                WHERE a.id = $1 AND ug.user_id = $2 AND u.is_active
            )
            "#,
        )
        .bind(activity_id)
        .bind(user_id)
        .fetch_one(&self.pool)
        .await?)
    }

    // --- Listing / detail ---------------------------------------------------------------------

    pub fn validate_window(from: DateTime<Utc>, to: DateTime<Utc>) -> AppResult<()> {
        if to <= from {
            return Err(AppError::Validation("'to' muss nach 'from' liegen".into()));
        }
        if to - from > Duration::days(MAX_WINDOW_DAYS) {
            return Err(AppError::Validation(format!(
                "Zeitraum darf höchstens {MAX_WINDOW_DAYS} Tage umfassen"
            )));
        }
        Ok(())
    }

    pub async fn list_in_window(
        &self,
        viewer: Viewer,
        filters: &ActivityListFilters,
    ) -> AppResult<Vec<ActivityListItem>> {
        Self::validate_window(filters.from, filters.to)?;
        let rows = sqlx::query_as::<_, ActivityRow>(concat!(
            activity_select!(),
            r#"
            WHERE a.start_at >= $2 AND a.start_at < $3
              AND ($4::uuid IS NULL OR a.group_id = $4)
              AND ($5::uuid IS NULL OR a.category_id = $5)
              AND (
                    $6::text = 'all'
                 OR ($6::text = 'open' AND a.closed_at IS NULL)
                 OR ($6::text = 'closed' AND a.closed_at IS NOT NULL)
              )
              AND (
                    $7::bool
                 OR EXISTS (
                        SELECT 1 FROM user_groups ug
                        WHERE ug.group_id = a.group_id AND ug.user_id = $1
                    )
              )
            ORDER BY a.start_at, a.id
            "#
        ))
        .bind(viewer.user_id)
        .bind(filters.from)
        .bind(filters.to)
        .bind(filters.group_id)
        .bind(filters.category_id)
        .bind(filters.status.as_str())
        .bind(viewer.privileged)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| row.into_list_item(viewer))
            .collect())
    }

    async fn fetch_row(&self, id: Uuid, viewer: Viewer) -> AppResult<ActivityRow> {
        sqlx::query_as::<_, ActivityRow>(concat!(activity_select!(), " WHERE a.id = $2"))
            .bind(viewer.user_id)
            .bind(id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| AppError::NotFound(MSG_ACTIVITY_NOT_FOUND.into()))
    }

    /// Members of another group get a 404, not a 403, so the id leaks nothing.
    async fn fetch_visible_row(&self, id: Uuid, viewer: Viewer) -> AppResult<ActivityRow> {
        let row = self.fetch_row(id, viewer).await?;
        if !viewer.privileged && !row.is_member {
            return Err(AppError::NotFound(MSG_ACTIVITY_NOT_FOUND.into()));
        }
        Ok(row)
    }

    pub async fn get_detail(&self, id: Uuid, viewer: Viewer) -> AppResult<ActivityDetail> {
        let row = self.fetch_visible_row(id, viewer).await?;
        let participants = if viewer.privileged {
            Some(self.participants_for(id).await?)
        } else {
            None
        };
        Ok(row.into_detail(viewer, participants))
    }

    /// Every active member of the group (with their state, if any) plus everyone who holds a
    /// state but is no longer an active member (`is_member = false`).
    pub async fn participants_for(&self, activity_id: Uuid) -> AppResult<Vec<ActivityParticipant>> {
        let rows = sqlx::query_as::<_, ParticipantRow>(
            r#"
            WITH act AS (SELECT group_id FROM activities WHERE id = $1),
            members AS (
                SELECT u.id AS user_id, u.firstname, u.name, u.handle
                FROM user_groups ug
                JOIN users u ON u.id = ug.user_id
                WHERE ug.group_id = (SELECT group_id FROM act) AND u.is_active
            )
            SELECT user_id, display_name, handle, state, source, is_member, updated_at
            FROM (
            SELECT
                m.user_id,
                COALESCE(NULLIF(TRIM(CONCAT_WS(' ', m.firstname, m.name)), ''), m.handle) AS display_name,
                m.handle,
                p.state,
                p.source,
                TRUE AS is_member,
                p.updated_at
            FROM members m
            LEFT JOIN activity_participants p ON p.activity_id = $1 AND p.user_id = m.user_id
            UNION ALL
            SELECT
                u.id AS user_id,
                COALESCE(NULLIF(TRIM(CONCAT_WS(' ', u.firstname, u.name)), ''), u.handle) AS display_name,
                u.handle,
                p.state,
                p.source,
                FALSE AS is_member,
                p.updated_at
            FROM activity_participants p
            JOIN users u ON u.id = p.user_id
            WHERE p.activity_id = $1
              AND NOT EXISTS (SELECT 1 FROM members m WHERE m.user_id = p.user_id)
            ) AS rows
            ORDER BY is_member DESC, LOWER(display_name), handle
            "#,
        )
        .bind(activity_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.into_iter().map(ActivityParticipant::from).collect())
    }

    async fn participant_row(
        &self,
        activity_id: Uuid,
        user_id: Uuid,
    ) -> AppResult<ActivityParticipant> {
        let row = sqlx::query_as::<_, ParticipantRow>(
            r#"
            SELECT
                u.id AS user_id,
                COALESCE(NULLIF(TRIM(CONCAT_WS(' ', u.firstname, u.name)), ''), u.handle) AS display_name,
                u.handle,
                p.state,
                p.source,
                EXISTS (
                    SELECT 1 FROM user_groups ug
                    WHERE ug.group_id = a.group_id AND ug.user_id = u.id AND u.is_active
                ) AS is_member,
                p.updated_at
            FROM users u
            JOIN activities a ON a.id = $1
            LEFT JOIN activity_participants p ON p.activity_id = a.id AND p.user_id = u.id
            WHERE u.id = $2
            "#,
        )
        .bind(activity_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or(AppError::UserNotFound)?;
        Ok(row.into())
    }

    // --- Create / update / delete -------------------------------------------------------------

    pub async fn create(
        &self,
        req: CreateActivityRequest,
        created_by: Uuid,
        viewer: Viewer,
    ) -> AppResult<ActivityDetail> {
        validate_times(req.start_at, req.end_at)?;
        validate_survey_opens_at(req.survey_opens_at, req.start_at, self.survey_close_hours)?;
        let description = normalize_description(req.description)?;
        self.require_active_category(req.category_id).await?;
        self.require_group(req.group_id).await?;
        if let Some(calendar_id) = req.calendar_id {
            self.require_calendar(calendar_id).await?;
        }
        let calendar_event_uid = req
            .calendar_event_uid
            .map(|uid| uid.trim().to_string())
            .filter(|uid| !uid.is_empty());

        let id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO activities (
                category_id, group_id, description, start_at, end_at,
                calendar_id, calendar_event_uid, survey_opens_at, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
            RETURNING id
            "#,
        )
        .bind(req.category_id)
        .bind(req.group_id)
        .bind(&description)
        .bind(req.start_at)
        .bind(req.end_at)
        .bind(req.calendar_id)
        .bind(&calendar_event_uid)
        .bind(req.survey_opens_at)
        .bind(created_by)
        .fetch_one(&self.pool)
        .await?;

        self.get_detail(id, viewer).await
    }

    pub async fn update(
        &self,
        id: Uuid,
        req: UpdateActivityRequest,
        viewer: Viewer,
    ) -> AppResult<UpdateOutcome> {
        // Everything is read under the row lock: a concurrent PATCH or a scheduler tick cannot
        // slip in between the read and the write (lost update, stale start_at).
        let mut tx = self.pool.begin().await?;
        let current = sqlx::query_as::<_, LockedActivity>(
            r#"
            SELECT category_id, group_id, description, start_at, end_at, calendar_id,
                   calendar_event_uid, survey_state, survey_opens_at, survey_closes_at, closed_at
            FROM activities WHERE id = $1 FOR UPDATE
            "#,
        )
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::NotFound(MSG_ACTIVITY_NOT_FOUND.into()))?;
        if current.closed_at.is_some() {
            return Err(AppError::Conflict(
                "Aktivität ist geschlossen und kann nicht bearbeitet werden".into(),
            ));
        }

        let category_id = req.category_id.unwrap_or(current.category_id);
        let group_id = req.group_id.unwrap_or(current.group_id);
        let start_at = req.start_at.unwrap_or(current.start_at);
        let end_at = req.end_at.unwrap_or(current.end_at);
        let description = match req.description {
            Some(value) => normalize_description(value)?,
            None => current.description.clone(),
        };
        let calendar_id = req.calendar_id.unwrap_or(current.calendar_id);
        let calendar_event_uid = match req.calendar_event_uid {
            Some(value) => value
                .map(|uid| uid.trim().to_string())
                .filter(|uid| !uid.is_empty()),
            None => current.calendar_event_uid.clone(),
        };

        validate_times(start_at, end_at)?;
        if category_id != current.category_id {
            self.require_active_category(category_id).await?;
        }
        if group_id != current.group_id {
            self.require_group(group_id).await?;
        }
        if let Some(cal) = calendar_id {
            if Some(cal) != current.calendar_id {
                self.require_calendar(cal).await?;
            }
        }
        let fresh = &current;

        let survey_state = SurveyState::parse(&fresh.survey_state);
        if group_id != current.group_id && survey_state != SurveyState::NotStarted {
            return Err(AppError::Conflict(
                "Gruppe kann nach dem Start der Umfrage nicht mehr geändert werden".into(),
            ));
        }
        let survey_opens_at = match req.survey_opens_at {
            Some(value) if value != fresh.survey_opens_at => {
                if survey_state != SurveyState::NotStarted {
                    return Err(AppError::Conflict(
                        "Umfragestart kann nur vor dem Start der Umfrage geändert werden".into(),
                    ));
                }
                value
            }
            _ => fresh.survey_opens_at,
        };
        if survey_state == SurveyState::NotStarted {
            validate_survey_opens_at(survey_opens_at, start_at, self.survey_close_hours)?;
        }

        let now = Utc::now();
        let mut survey_closes_at = fresh.survey_closes_at;
        let mut closes_now = false;
        let start_moved_while_open =
            survey_state == SurveyState::Open && start_at != fresh.start_at;
        if start_moved_while_open {
            let recomputed = self.survey_closes_at_for(start_at);
            survey_closes_at = Some(recomputed);
            closes_now = now >= recomputed;
        }

        sqlx::query(
            r#"
            UPDATE activities
            SET category_id = $2,
                group_id = $3,
                description = $4,
                start_at = $5,
                end_at = $6,
                calendar_id = $7,
                calendar_event_uid = $8,
                survey_opens_at = $9,
                survey_closes_at = $10,
                updated_at = NOW()
            WHERE id = $1
            "#,
        )
        .bind(id)
        .bind(category_id)
        .bind(group_id)
        .bind(&description)
        .bind(start_at)
        .bind(end_at)
        .bind(calendar_id)
        .bind(&calendar_event_uid)
        .bind(survey_opens_at)
        .bind(survey_closes_at)
        .execute(&mut *tx)
        .await?;

        if start_moved_while_open {
            if let Some(expires_at) = survey_closes_at {
                sqlx::query(
                    "UPDATE activity_survey_tokens SET expires_at = $2 WHERE activity_id = $1",
                )
                .bind(id)
                .bind(expires_at)
                .execute(&mut *tx)
                .await?;
            }
            if closes_now {
                Self::close_survey_in_tx(&mut tx, id, now).await?;
            }
        }
        tx.commit().await?;

        Ok(UpdateOutcome {
            detail: self.get_detail(id, viewer).await?,
            survey_closed_by_change: closes_now,
        })
    }

    pub async fn delete(&self, id: Uuid) -> AppResult<()> {
        let rows = sqlx::query("DELETE FROM activities WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        if rows.rows_affected() == 0 {
            return Err(AppError::NotFound(MSG_ACTIVITY_NOT_FOUND.into()));
        }
        Ok(())
    }

    // --- Attendance ---------------------------------------------------------------------------

    async fn require_open_activity(&self, id: Uuid, viewer: Viewer) -> AppResult<ActivityRow> {
        let row = self.fetch_row(id, viewer).await?;
        if row.is_closed() {
            return Err(AppError::Conflict("Aktivität ist geschlossen".into()));
        }
        Ok(row)
    }

    pub async fn set_participant(
        &self,
        activity_id: Uuid,
        user_id: Uuid,
        state: ParticipantState,
        updated_by: Uuid,
    ) -> AppResult<ActivityParticipant> {
        let viewer = Viewer {
            user_id: updated_by,
            privileged: true,
        };
        self.require_open_activity(activity_id, viewer).await?;
        if !self.is_active_member(activity_id, user_id).await? {
            return Err(AppError::Validation(
                "Benutzer ist kein aktives Mitglied der Gruppe".into(),
            ));
        }
        let rows = sqlx::query(
            r#"
            INSERT INTO activity_participants (activity_id, user_id, state, source, updated_by)
            SELECT $1, $2, $3, 'manager', $4
            WHERE EXISTS (
                SELECT 1 FROM activities a WHERE a.id = $1 AND a.closed_at IS NULL FOR SHARE
            )
            ON CONFLICT (activity_id, user_id) DO UPDATE SET
                state = EXCLUDED.state,
                source = 'manager',
                updated_by = EXCLUDED.updated_by,
                updated_at = NOW()
            "#,
        )
        .bind(activity_id)
        .bind(user_id)
        .bind(state.as_str())
        .bind(updated_by)
        .execute(&self.pool)
        .await?
        .rows_affected();
        if rows == 0 {
            return Err(AppError::Conflict("Aktivität ist geschlossen".into()));
        }
        self.participant_row(activity_id, user_id).await
    }

    pub async fn remove_participant(
        &self,
        activity_id: Uuid,
        user_id: Uuid,
        removed_by: Uuid,
    ) -> AppResult<()> {
        let viewer = Viewer {
            user_id: removed_by,
            privileged: true,
        };
        self.require_open_activity(activity_id, viewer).await?;
        sqlx::query("DELETE FROM activity_participants WHERE activity_id = $1 AND user_id = $2")
            .bind(activity_id)
            .bind(user_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    // --- Survey -------------------------------------------------------------------------------

    /// Opens the survey, replacing any older tokens. Returns the detail (as `viewer` sees it)
    /// and one invite per active member; the plaintext tokens exist only in that return value.
    pub async fn open_survey(
        &self,
        id: Uuid,
        viewer: Viewer,
    ) -> AppResult<(ActivityDetail, Vec<SurveyInvite>)> {
        let row = self.require_open_activity(id, viewer).await?;
        if row.survey_state() == SurveyState::Open {
            return Err(AppError::Conflict("Umfrage läuft bereits".into()));
        }
        let now = Utc::now();
        if !can_open_survey(now, row.start_at, self.survey_close_hours) {
            return Err(AppError::Validation(MSG_SURVEY_TOO_LATE.into()));
        }
        let close_hours = i32::try_from(self.survey_close_hours).unwrap_or(i32::MAX);

        let members = sqlx::query_as::<_, MemberRow>(
            r#"
            SELECT
                u.id AS user_id,
                u.email,
                COALESCE(NULLIF(TRIM(CONCAT_WS(' ', u.firstname, u.name)), ''), u.handle) AS display_name
            FROM user_groups ug
            JOIN users u ON u.id = ug.user_id
            WHERE ug.group_id = $1 AND u.is_active
            ORDER BY LOWER(COALESCE(NULLIF(TRIM(CONCAT_WS(' ', u.firstname, u.name)), ''), u.handle)), u.handle
            "#,
        )
        .bind(row.group_id)
        .fetch_all(&self.pool)
        .await?;

        let mut tx = self.pool.begin().await?;
        // Conditional transition: a concurrent open (ticker vs. button, or two instances) must
        // not pass twice, or the second run would replace the first batch's tokens.
        // The close time is derived from the locked row's start_at, not from the earlier read,
        // so a concurrent start move cannot leave tokens that outlive the survey.
        let closes_at: Option<DateTime<Utc>> = sqlx::query_scalar(
            r#"
            UPDATE activities
            SET survey_state = 'open',
                survey_opened_at = $2,
                survey_closes_at = start_at - make_interval(hours => $3),
                survey_closed_at = NULL,
                survey_opens_at = NULL,
                updated_at = NOW()
            WHERE id = $1
              AND survey_state <> 'open'
              AND closed_at IS NULL
              AND start_at - make_interval(hours => $3) > $2
            RETURNING survey_closes_at
            "#,
        )
        .bind(id)
        .bind(now)
        .bind(close_hours)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(closes_at) = closes_at else {
            tx.rollback().await?;
            let state: Option<String> =
                sqlx::query_scalar("SELECT survey_state FROM activities WHERE id = $1")
                    .bind(id)
                    .fetch_optional(&self.pool)
                    .await?;
            return Err(match state.as_deref() {
                Some("open") => AppError::Conflict("Umfrage läuft bereits".into()),
                _ => AppError::Validation(MSG_SURVEY_TOO_LATE.into()),
            });
        };
        sqlx::query("DELETE FROM activity_survey_tokens WHERE activity_id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await?;

        let mut invites = Vec::with_capacity(members.len());
        let mut user_ids = Vec::with_capacity(members.len() * 2);
        let mut answers: Vec<&'static str> = Vec::with_capacity(members.len() * 2);
        let mut hashes = Vec::with_capacity(members.len() * 2);
        for member in members {
            let present_token = generate_token();
            let excused_token = generate_token();
            for (answer, token) in [
                (SurveyAnswer::Present, &present_token),
                (SurveyAnswer::Excused, &excused_token),
            ] {
                user_ids.push(member.user_id);
                answers.push(answer.as_str());
                hashes.push(hash_token(token));
            }
            invites.push(SurveyInvite {
                user_id: member.user_id,
                email: member
                    .email
                    .map(|e| e.trim().to_string())
                    .filter(|e| !e.is_empty()),
                display_name: member.display_name,
                present_token,
                excused_token,
            });
        }
        // One statement for every token: the activity row is locked for the whole transaction,
        // so 2N round trips would block every other write on it meanwhile.
        if !user_ids.is_empty() {
            sqlx::query(
                r#"
                INSERT INTO activity_survey_tokens (activity_id, user_id, answer, token_hash, expires_at)
                SELECT $1, t.user_id, t.answer, t.token_hash, $5
                FROM UNNEST($2::uuid[], $3::text[], $4::text[]) AS t(user_id, answer, token_hash)
                "#,
            )
            .bind(id)
            .bind(&user_ids)
            .bind(&answers)
            .bind(&hashes)
            .bind(closes_at)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;

        Ok((self.get_detail(id, viewer).await?, invites))
    }

    async fn close_survey_in_tx(
        tx: &mut Transaction<'_, Postgres>,
        id: Uuid,
        now: DateTime<Utc>,
    ) -> AppResult<()> {
        sqlx::query(
            r#"
            UPDATE activities
            SET survey_state = 'closed', survey_closed_at = $2, updated_at = NOW()
            WHERE id = $1 AND survey_state = 'open'
            "#,
        )
        .bind(id)
        .bind(now)
        .execute(&mut **tx)
        .await?;
        Ok(())
    }

    pub async fn close_survey(&self, id: Uuid, viewer: Viewer) -> AppResult<ActivityDetail> {
        let row = self.fetch_row(id, viewer).await?;
        if row.survey_state() != SurveyState::Open {
            return Err(AppError::Conflict("Umfrage ist nicht offen".into()));
        }
        let mut tx = self.pool.begin().await?;
        Self::close_survey_in_tx(&mut tx, id, Utc::now()).await?;
        tx.commit().await?;
        self.get_detail(id, viewer).await
    }

    /// Writes the answer only while the survey is still open and the member is still an active
    /// member of the group. `Ok(false)` = nothing written (closed, or no longer a member).
    async fn record_survey_answer(
        tx: &mut Transaction<'_, Postgres>,
        activity_id: Uuid,
        user_id: Uuid,
        answer: SurveyAnswer,
    ) -> AppResult<bool> {
        let rows = sqlx::query(
            r#"
            INSERT INTO activity_participants (activity_id, user_id, state, source, updated_by)
            SELECT $1, $2, $3, 'survey', $2
            WHERE EXISTS (
                -- FOR SHARE: an answer racing the ticker's close waits for it and then sees
                -- 'closed' instead of landing a millisecond after.
                SELECT 1 FROM activities a
                WHERE a.id = $1 AND a.survey_state = 'open' AND a.closed_at IS NULL
                FOR SHARE
            )
            AND EXISTS (
                SELECT 1 FROM activities a
                JOIN user_groups ug ON ug.group_id = a.group_id
                JOIN users u ON u.id = ug.user_id
                WHERE a.id = $1 AND ug.user_id = $2 AND u.is_active
            )
            ON CONFLICT (activity_id, user_id) DO UPDATE SET
                state = EXCLUDED.state,
                source = 'survey',
                updated_by = EXCLUDED.updated_by,
                updated_at = NOW()
            "#,
        )
        .bind(activity_id)
        .bind(user_id)
        .bind(answer.as_str())
        .execute(&mut **tx)
        .await?
        .rows_affected();
        Ok(rows > 0)
    }

    /// Answer from the web app or a native screen. Non-members get a 404.
    pub async fn respond_in_app(
        &self,
        activity_id: Uuid,
        user_id: Uuid,
        answer: SurveyAnswer,
    ) -> AppResult<ActivityParticipant> {
        let viewer = Viewer {
            user_id,
            privileged: false,
        };
        let row = self.fetch_row(activity_id, viewer).await?;
        if !self.is_active_member(activity_id, user_id).await? {
            return Err(AppError::NotFound(MSG_ACTIVITY_NOT_FOUND.into()));
        }
        if row.is_closed() || row.survey_state() != SurveyState::Open {
            return Err(AppError::Conflict(MSG_SURVEY_ENDED.into()));
        }
        let mut tx = self.pool.begin().await?;
        let recorded = Self::record_survey_answer(&mut tx, activity_id, user_id, answer).await?;
        if !recorded {
            tx.rollback().await?;
            return Err(AppError::Conflict(MSG_SURVEY_ENDED.into()));
        }
        tx.commit().await?;
        self.participant_row(activity_id, user_id).await
    }

    /// Answer via a one-click mail link. Returns the member's id alongside the result so the
    /// caller can audit it.
    pub async fn respond_with_token(&self, token: &str) -> AppResult<(SurveyTokenResult, Uuid)> {
        let token = token.trim();
        if !is_valid_token_shape(token) {
            return Err(AppError::NotFound(MSG_TOKEN_INVALID.into()));
        }
        let row = sqlx::query_as::<_, TokenRow>(
            r#"
            SELECT
                t.id AS token_id,
                t.activity_id,
                t.user_id,
                t.answer,
                t.expires_at,
                a.survey_state,
                a.closed_at,
                c.name AS category_name,
                g.name AS group_name,
                a.start_at,
                a.end_at,
                EXISTS (
                    SELECT 1 FROM user_groups ug
                    JOIN users u ON u.id = ug.user_id
                    WHERE ug.group_id = a.group_id AND ug.user_id = t.user_id AND u.is_active
                ) AS is_active_member
            FROM activity_survey_tokens t
            JOIN activities a ON a.id = t.activity_id
            JOIN activity_categories c ON c.id = a.category_id
            JOIN groups g ON g.id = a.group_id
            WHERE t.token_hash = $1
            "#,
        )
        .bind(hash_token(token))
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| AppError::NotFound(MSG_TOKEN_INVALID.into()))?;

        let answer = SurveyAnswer::parse(&row.answer)
            .ok_or_else(|| AppError::NotFound(MSG_TOKEN_INVALID.into()))?;
        if row.closed_at.is_some() || SurveyState::parse(&row.survey_state) != SurveyState::Open {
            return Err(AppError::Conflict(MSG_SURVEY_ENDED.into()));
        }
        let now = Utc::now();
        if row.expires_at <= now || !row.is_active_member {
            return Err(AppError::NotFound(MSG_TOKEN_INVALID.into()));
        }

        let mut tx = self.pool.begin().await?;
        let recorded =
            Self::record_survey_answer(&mut tx, row.activity_id, row.user_id, answer).await?;
        if !recorded {
            tx.rollback().await?;
            return Err(AppError::Conflict(MSG_SURVEY_ENDED.into()));
        }
        sqlx::query("UPDATE activity_survey_tokens SET last_used_at = $2 WHERE id = $1")
            .bind(row.token_id)
            .bind(now)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;

        Ok((
            SurveyTokenResult {
                activity_id: row.activity_id,
                category_name: row.category_name,
                group_name: row.group_name,
                start_at: row.start_at,
                end_at: row.end_at,
                answer,
                state: answer.as_state(),
            },
            row.user_id,
        ))
    }

    pub async fn my_open_surveys(&self, user_id: Uuid) -> AppResult<Vec<OpenSurveyItem>> {
        let rows = sqlx::query_as::<_, OpenSurveyRow>(
            r#"
            SELECT
                a.id,
                c.name AS category_name,
                g.name AS group_name,
                a.description,
                a.start_at,
                a.end_at,
                a.survey_closes_at,
                p.state AS my_state
            FROM activities a
            JOIN activity_categories c ON c.id = a.category_id
            JOIN groups g ON g.id = a.group_id
            JOIN user_groups ug ON ug.group_id = a.group_id AND ug.user_id = $1
            JOIN users u ON u.id = ug.user_id AND u.is_active
            LEFT JOIN activity_participants p ON p.activity_id = a.id AND p.user_id = $1
            WHERE a.survey_state = 'open' AND a.closed_at IS NULL
            ORDER BY a.start_at, a.id
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| OpenSurveyItem {
                id: row.id,
                category_name: row.category_name,
                group_name: row.group_name,
                description: row.description,
                start_at: row.start_at,
                end_at: row.end_at,
                survey_closes_at: row.survey_closes_at,
                my_state: row.my_state.as_deref().and_then(ParticipantState::parse),
            })
            .collect())
    }

    // --- Activity lifecycle -------------------------------------------------------------------

    pub async fn close_activity(
        &self,
        id: Uuid,
        closed_by: Uuid,
        viewer: Viewer,
    ) -> AppResult<ActivityDetail> {
        let row = self.fetch_row(id, viewer).await?;
        if row.is_closed() {
            return Err(AppError::Conflict(
                "Aktivität ist bereits geschlossen".into(),
            ));
        }
        let now = Utc::now();
        if row.end_at > now {
            return Err(AppError::Validation(
                "Aktivität kann erst nach ihrem Ende geschlossen werden".into(),
            ));
        }
        let mut tx = self.pool.begin().await?;
        let rows = sqlx::query(
            r#"
            UPDATE activities
            SET closed_at = $2, closed_by = $3, updated_at = NOW()
            WHERE id = $1 AND closed_at IS NULL
            "#,
        )
        .bind(id)
        .bind(now)
        .bind(closed_by)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if rows == 0 {
            tx.rollback().await?;
            return Err(AppError::Conflict(
                "Aktivität ist bereits geschlossen".into(),
            ));
        }
        Self::close_survey_in_tx(&mut tx, id, now).await?;
        tx.commit().await?;
        self.get_detail(id, viewer).await
    }

    pub async fn reopen_activity(&self, id: Uuid, viewer: Viewer) -> AppResult<ActivityDetail> {
        let row = self.fetch_row(id, viewer).await?;
        if !row.is_closed() {
            return Err(AppError::Conflict("Aktivität ist nicht geschlossen".into()));
        }
        sqlx::query(
            r#"
            UPDATE activities
            SET closed_at = NULL, closed_by = NULL, updated_at = NOW()
            WHERE id = $1
            "#,
        )
        .bind(id)
        .execute(&self.pool)
        .await?;
        self.get_detail(id, viewer).await
    }

    // --- Scheduler ----------------------------------------------------------------------------

    pub async fn list_due_scheduled_opens(
        &self,
        now: DateTime<Utc>,
    ) -> AppResult<Vec<DueScheduledOpen>> {
        Ok(sqlx::query_as::<_, DueScheduledOpen>(
            r#"
            SELECT id, start_at
            FROM activities
            WHERE survey_state = 'not_started'
              AND survey_opens_at IS NOT NULL
              AND survey_opens_at <= $1
              AND closed_at IS NULL
            ORDER BY survey_opens_at
            "#,
        )
        .bind(now)
        .fetch_all(&self.pool)
        .await?)
    }

    /// Drops a scheduled open whose close time already passed (the ticker was down, or the
    /// start moved). The activity stays `not_started`.
    /// Conditional so a schedule set or a survey opened since the due-list was read survives.
    pub async fn clear_scheduled_open(&self, id: Uuid, now: DateTime<Utc>) -> AppResult<bool> {
        let rows = sqlx::query(
            r#"
            UPDATE activities
            SET survey_opens_at = NULL, updated_at = NOW()
            WHERE id = $1 AND survey_state = 'not_started' AND survey_opens_at <= $2
            "#,
        )
        .bind(id)
        .bind(now)
        .execute(&self.pool)
        .await?
        .rows_affected();
        Ok(rows > 0)
    }

    /// Closes every open survey whose close time has passed; returns their ids.
    pub async fn close_due_surveys(&self, now: DateTime<Utc>) -> AppResult<Vec<Uuid>> {
        Ok(sqlx::query_scalar(
            r#"
            UPDATE activities
            SET survey_state = 'closed', survey_closed_at = $1, updated_at = NOW()
            WHERE survey_state = 'open' AND survey_closes_at IS NOT NULL AND survey_closes_at <= $1
            RETURNING id
            "#,
        )
        .bind(now)
        .fetch_all(&self.pool)
        .await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utc(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
    }

    #[test]
    fn survey_closes_n_hours_before_start() {
        let start = utc("2026-11-12T18:00:00Z");
        assert_eq!(survey_closes_at(start, 1), utc("2026-11-12T17:00:00Z"));
        assert_eq!(survey_closes_at(start, 0), start);
        // Negative config values are treated as zero.
        assert_eq!(survey_closes_at(start, -5), start);
    }

    #[test]
    fn can_open_only_before_close_time() {
        let start = utc("2026-11-12T18:00:00Z");
        assert!(can_open_survey(utc("2026-11-12T16:59:59Z"), start, 1));
        assert!(!can_open_survey(utc("2026-11-12T17:00:00Z"), start, 1));
        assert!(!can_open_survey(utc("2026-11-12T19:00:00Z"), start, 1));
        assert!(can_open_survey(utc("2026-11-12T17:59:59Z"), start, 0));
    }

    #[test]
    fn token_shape_is_64_lowercase_hex() {
        let token = generate_token();
        assert_eq!(token.len(), 64);
        assert!(is_valid_token_shape(&token));
        assert!(!is_valid_token_shape(&token.to_uppercase()));
        assert!(!is_valid_token_shape(&token[..63]));
        assert!(!is_valid_token_shape(&format!("{}g", &token[..63])));
        assert!(!is_valid_token_shape(""));
        assert_ne!(generate_token(), generate_token());
        assert_eq!(hash_token(&token).len(), 64);
    }

    #[test]
    fn formats_luxembourg_local_time_with_german_weekday() {
        // 18:00 UTC in November is 19:00 CET.
        assert_eq!(
            format_lux_datetime(utc("2026-11-12T18:00:00Z")),
            "Do, 12.11.2026 19:00"
        );
        // 17:00 UTC in July is 19:00 CEST.
        assert_eq!(
            format_lux_datetime(utc("2026-07-05T17:00:00Z")),
            "So, 05.07.2026 19:00"
        );
    }

    #[test]
    fn label_is_category_and_date() {
        assert_eq!(
            activity_label(" Schulung ", utc("2026-11-11T18:00:00Z")),
            "Schulung · Mi, 11.11.2026 19:00"
        );
    }

    #[test]
    fn default_month_window_uses_luxembourg_month_boundaries() {
        // 23:30 UTC on 31 October is already 00:30 on 1 November in Luxembourg (CET).
        let (from, to) = default_month_window(utc("2026-10-31T23:30:00Z")).unwrap();
        assert_eq!(from, utc("2026-10-31T23:00:00Z"));
        assert_eq!(to, utc("2026-11-30T23:00:00Z"));
        // December rolls over the year.
        let (from, to) = default_month_window(utc("2026-12-15T12:00:00Z")).unwrap();
        assert_eq!(from, utc("2026-11-30T23:00:00Z"));
        assert_eq!(to, utc("2026-12-31T23:00:00Z"));
    }

    #[test]
    fn window_limits() {
        let from = utc("2026-01-01T00:00:00Z");
        assert!(ActivityService::validate_window(from, from).is_err());
        assert!(ActivityService::validate_window(from, from + Duration::days(366)).is_ok());
        assert!(ActivityService::validate_window(from, from + Duration::days(367)).is_err());
    }

    #[test]
    fn update_request_distinguishes_absent_from_null() {
        let absent: UpdateActivityRequest = serde_json::from_str("{}").unwrap();
        assert!(absent.description.is_none());
        assert!(absent.survey_opens_at.is_none());
        let cleared: UpdateActivityRequest =
            serde_json::from_str(r#"{"description":null,"surveyOpensAt":null}"#).unwrap();
        assert_eq!(cleared.description, Some(None));
        assert_eq!(cleared.survey_opens_at, Some(None));
        let set: UpdateActivityRequest =
            serde_json::from_str(r#"{"description":"x","surveyOpensAt":"2026-01-01T00:00:00Z"}"#)
                .unwrap();
        assert_eq!(set.description, Some(Some("x".into())));
        assert_eq!(set.survey_opens_at, Some(Some(utc("2026-01-01T00:00:00Z"))));
    }

    #[test]
    fn survey_opens_at_must_precede_close_time() {
        let start = utc("2026-11-12T18:00:00Z");
        assert!(validate_survey_opens_at(None, start, 1).is_ok());
        assert!(validate_survey_opens_at(Some(utc("2026-11-12T16:59:00Z")), start, 1).is_ok());
        assert!(validate_survey_opens_at(Some(utc("2026-11-12T17:00:00Z")), start, 1).is_err());
    }
}
