//! Alarm responses (Rückmeldung): backup-group fan-out on a new alarm and the answers
//! ("Ich komme" / "Komme später" / "Ich komme nicht") backup members give to it.
//!
//! Trigger, per called vehicle: every unit in the alarm's `resource_called` with a roster shift at
//! the alarm time is evaluated on its own. Its shift status is in the unit's `useBackupWhen` list
//! (fallback `INCOMPLETE`/`EMPTY`), or the alarm keyword matches an active `alarm_feedback_rules`
//! entry for that unit (regardless of status). Both are evaluated on a new alarm and again on
//! every follow-up mail that updates it, so a vehicle a follow-up adds is checked too. A new
//! alarm without any roster shift whose called resource is a manual vehicle
//! (`units.source = 'manual'`) asks that vehicle's backup group unconditionally, once; follow-up
//! mails do not repeat it. Each request starts one response round (`alarm_response_rounds`) that
//! asks the backup groups of every triggering vehicle at once (`alarm_response_round_groups`); a
//! follow-up starts a fresh one in which everybody answers again. The current round is
//! snapshotted on the alarm (`backup_round_id`, `backup_requested_at`, and the first group in
//! `backup_group_id`, `backup_reason`, `backup_rule_id`) before the push goes out. Crew of the
//! called shifts who are also in a backup group are asked like every other member; the rest of
//! the crew count as coming automatically and are never asked. Answering is gated by membership
//! in one of the round's groups and a window of `window_minutes` after the round started;
//! listing is gated in the handler by `alarms:view_details` or a "coming" / "coming later" answer
//! in the alarm's current round.

use std::collections::HashSet;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::models::CreateAuditLog;
use crate::services::alarm::resource_called_candidates;
use crate::services::alarm_feedback_rules::normalize_keyword;
use crate::services::auth::AuthService;

/// Root system group that every export-driven alarm group hangs under.
pub const ALARM_GROUPS_ROOT_NAME: &str = "Alarmgruppen";
/// Shift statuses that request backup when the unit carries no `useBackupWhen` list.
pub const DEFAULT_USE_BACKUP_WHEN: [&str; 2] = ["INCOMPLETE", "EMPTY"];

const MSG_ALARM_NOT_FOUND: &str = "Einsatz nicht gefunden";
const MSG_NOT_ELIGIBLE: &str = "Du bist für diesen Einsatz nicht rückmeldeberechtigt";
const MSG_WINDOW_CLOSED: &str = "Die Rückmeldefrist ist abgelaufen";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlarmResponseAnswer {
    Coming,
    ComingLater,
    NotComing,
}

impl AlarmResponseAnswer {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Coming => "coming",
            Self::ComingLater => "coming_later",
            Self::NotComing => "not_coming",
        }
    }

    /// Exact match on the wire values after trimming; `None` for anything else.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "coming" => Some(Self::Coming),
            "coming_later" => Some(Self::ComingLater),
            "not_coming" => Some(Self::NotComing),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RespondentRole {
    /// Crew of the alarmed shift: coming automatically, never asked.
    OnDuty,
    /// Member of the unit's backup group: asked, answers explicitly.
    Backup,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlarmResponseAlarm {
    pub alarm_id: Uuid,
    pub incident_number: String,
    pub keyword: Option<String>,
    pub resource_called: Option<String>,
    /// The vehicles that requested the current round (comma-separated); without a round the unit
    /// of the alarmed shift, else the called resource (manual vehicles).
    pub unit_name: Option<String>,
    /// Status of the first vehicle that requested the round; without one the alarmed shift's.
    pub shift_status: Option<String>,
    pub alarm_datetime: Option<DateTime<Utc>>,
    pub respond_until: DateTime<Utc>,
    pub backup_requested_at: Option<DateTime<Utc>>,
}

/// The caller's own view of an alarm they were asked to respond to.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlarmResponseContext {
    pub alarm: AlarmResponseAlarm,
    pub role: RespondentRole,
    pub is_open: bool,
    pub my_answer: Option<AlarmResponseAnswer>,
    pub responded_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlarmResponder {
    pub user_id: Uuid,
    pub display_name: String,
    pub handle: String,
    pub role: RespondentRole,
    pub responded_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlarmResponseCounts {
    /// On-duty crew plus backup members who answered "coming".
    pub coming: usize,
    pub coming_later: usize,
    pub not_coming: usize,
    /// Backup members without an answer yet.
    pub no_answer: usize,
    /// Crew plus backup members (each person counted once).
    pub eligible: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlarmResponsesSummary {
    pub alarm_id: Uuid,
    pub respond_until: DateTime<Utc>,
    pub is_open: bool,
    pub backup_requested_at: Option<DateTime<Utc>>,
    /// Every group the current round asks, comma-separated in trigger order. Kept a single
    /// string so app versions that predate multi-group rounds still show it.
    pub backup_group_name: Option<String>,
    /// Whether a response round was ever started for this alarm (`backup_round_id` is set).
    pub has_round: bool,
    /// On-duty crew first (no timestamp), then backup members who answered "coming".
    pub coming: Vec<AlarmResponder>,
    pub coming_later: Vec<AlarmResponder>,
    pub not_coming: Vec<AlarmResponder>,
    pub counts: AlarmResponseCounts,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingAlarmResponse {
    #[serde(flatten)]
    pub alarm: AlarmResponseAlarm,
    pub role: RespondentRole,
    pub my_answer: Option<AlarmResponseAnswer>,
    pub responded_at: Option<DateTime<Utc>>,
    pub counts: AlarmResponseCounts,
}

/// Result of a PUT: the caller's view plus whether anything was written. A repeated PUT with
/// the same answer is a no-op so it neither audits nor broadcasts.
#[derive(Debug, Clone)]
pub struct AlarmResponseSubmission {
    pub context: AlarmResponseContext,
    pub changed: bool,
}

/// Which rule requested the backup group. Shift status wins when both match.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackupReason {
    /// The shift status is in the unit's `useBackupWhen` list.
    ShiftStatus,
    /// The alarm word matches an `alarm_feedback_rules` entry for the unit.
    KeywordRule(Uuid),
    /// No roster shift; the called resource is a manual vehicle with a backup group.
    ManualVehicle,
}

impl BackupReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ShiftStatus => "shift_status",
            Self::KeywordRule(_) => "keyword_rule",
            Self::ManualVehicle => "manual_vehicle",
        }
    }

    pub fn rule_id(self) -> Option<Uuid> {
        match self {
            Self::ShiftStatus | Self::ManualVehicle => None,
            Self::KeywordRule(id) => Some(id),
        }
    }
}

/// Outcome of evaluating one called vehicle's shift and the keyword against its backup rules.
#[derive(Debug, Clone)]
pub struct BackupAlert {
    pub reason: BackupReason,
    pub unit_id: Uuid,
    pub unit_name: String,
    pub group_id: Uuid,
    pub group_name: String,
    /// `None` for a manual vehicle, which has no shifts.
    pub shift_status: Option<String>,
    /// Active backup members, on-duty crew included, sorted and deduped.
    pub user_ids: Vec<Uuid>,
}

/// Every called vehicle that requests backup for one alarm, in unit-name order. One round asks
/// all of their groups.
#[derive(Debug, Clone)]
pub struct BackupRequest {
    pub alerts: Vec<BackupAlert>,
}

impl BackupRequest {
    /// `None` when no vehicle requests backup.
    pub fn new(alerts: Vec<BackupAlert>) -> Option<Self> {
        (!alerts.is_empty()).then_some(Self { alerts })
    }

    /// Members of every asked group, sorted and deduped: a person in two groups is asked once.
    pub fn user_ids(&self) -> Vec<Uuid> {
        let mut ids: Vec<Uuid> = self
            .alerts
            .iter()
            .flat_map(|a| a.user_ids.iter().copied())
            .collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    /// The triggering vehicles, comma-separated, for the push text.
    pub fn unit_names(&self) -> String {
        self.alerts
            .iter()
            .map(|a| a.unit_name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Distinct group names in trigger order: two vehicles may share a group.
    pub fn group_names(&self) -> Vec<&str> {
        let mut names: Vec<&str> = Vec::new();
        for alert in &self.alerts {
            if !names.contains(&alert.group_name.as_str()) {
                names.push(alert.group_name.as_str());
            }
        }
        names
    }
}

/// `"{firstname} {name}"`, either half alone, else the handle — the same rule the roster
/// responses use.
pub(crate) fn display_name(firstname: Option<&str>, name: Option<&str>, handle: &str) -> String {
    match (firstname, name) {
        (Some(f), Some(n)) => format!("{} {}", f.trim(), n.trim()).trim().to_string(),
        (Some(f), None) => f.trim().to_string(),
        (None, Some(n)) => n.trim().to_string(),
        (None, None) => handle.to_string(),
    }
}

#[derive(Debug, sqlx::FromRow)]
struct AlarmRow {
    id: Uuid,
    incident_number: String,
    keyword: Option<String>,
    resource_called: Option<String>,
    alarm_datetime: Option<DateTime<Utc>>,
    backup_requested_at: Option<DateTime<Utc>>,
    #[allow(dead_code)]
    backup_group_id: Option<Uuid>,
    backup_round_id: Option<Uuid>,
    unit_name: Option<String>,
    shift_status: Option<String>,
    backup_group_name: Option<String>,
    respond_until: DateTime<Utc>,
}

impl AlarmRow {
    fn is_open(&self) -> bool {
        Utc::now() < self.respond_until
    }

    fn into_alarm(self) -> AlarmResponseAlarm {
        AlarmResponseAlarm {
            alarm_id: self.id,
            incident_number: self.incident_number,
            keyword: self.keyword,
            resource_called: self.resource_called,
            unit_name: self.unit_name,
            shift_status: self.shift_status,
            alarm_datetime: self.alarm_datetime,
            respond_until: self.respond_until,
            backup_requested_at: self.backup_requested_at,
        }
    }
}

/// Rows of [`AlarmResponseService::pending_for`]: the alarm plus the caller's own answer in the
/// current round, if any.
#[derive(Debug, sqlx::FromRow)]
struct PendingRow {
    #[sqlx(flatten)]
    alarm: AlarmRow,
    my_answer: Option<String>,
    my_responded_at: Option<DateTime<Utc>>,
}

/// Who answered what in a round, as listed by [`AlarmResponseService::summary`].
struct RoundTally {
    coming: Vec<AlarmResponder>,
    coming_later: Vec<AlarmResponder>,
    not_coming: Vec<AlarmResponder>,
    counts: AlarmResponseCounts,
}

#[derive(Debug, sqlx::FromRow)]
struct CrewRow {
    user_id: Uuid,
    firstname: Option<String>,
    name: Option<String>,
    handle: String,
}

#[derive(Debug, sqlx::FromRow)]
struct BackupMemberRow {
    user_id: Uuid,
    firstname: Option<String>,
    name: Option<String>,
    handle: String,
    answer: Option<String>,
    responded_at: Option<DateTime<Utc>>,
}

#[derive(Debug, sqlx::FromRow)]
struct ShiftUnitRow {
    shift_id: Uuid,
    status: String,
    unit_id: Uuid,
    unit_name: String,
    use_backup_when: Option<serde_json::Value>,
    backup_group: Option<String>,
    backup_group_id: Option<Uuid>,
    group_name: Option<String>,
}

#[derive(Debug, sqlx::FromRow)]
struct ManualVehicleRow {
    unit_id: Uuid,
    unit_name: String,
    backup_group_id: Option<Uuid>,
    group_name: Option<String>,
}

#[derive(Clone)]
pub struct AlarmResponseService {
    pool: PgPool,
    /// Minutes after the current round started during which answers are accepted.
    window_minutes: i32,
}

impl AlarmResponseService {
    /// `window_minutes` arrives validated (> 0) from config; clamped into `i32` for
    /// `make_interval`.
    pub fn new(pool: PgPool, window_minutes: i64) -> Self {
        Self {
            pool,
            window_minutes: window_minutes.clamp(1, i64::from(i32::MAX)) as i32,
        }
    }

    /// Whether a shift `status` asks for backup under the unit's `useBackupWhen` list.
    /// Comparison is trimmed and case-insensitive; only string elements count. A missing,
    /// non-array or effectively empty list falls back to [`DEFAULT_USE_BACKUP_WHEN`].
    pub fn backup_should_trigger(
        status: &str,
        use_backup_when: Option<&serde_json::Value>,
    ) -> bool {
        let status = status.trim().to_uppercase();
        if status.is_empty() {
            return false;
        }
        let configured: Vec<String> = use_backup_when
            .and_then(serde_json::Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(serde_json::Value::as_str)
                    .map(|s| s.trim().to_uppercase())
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        if configured.is_empty() {
            DEFAULT_USE_BACKUP_WHEN.contains(&status.as_str())
        } else {
            configured.contains(&status)
        }
    }

    /// Evaluates every vehicle the alarm called (see [`Self::called_shifts`]) against its own
    /// rules: the shift status (`useBackupWhen`), else an active keyword rule for that unit.
    /// A vehicle whose rules do not match is logged and skipped, as is one whose backup group is
    /// not linked (a warning when a name is set but the FK is NULL, e.g. after an admin deleted
    /// the group). `None` when no vehicle requests backup. An empty member list still counts so
    /// the caller can mark and audit.
    pub async fn resolve_backup_request(
        &self,
        alarm_id: Uuid,
        keyword: Option<&str>,
    ) -> AppResult<Option<BackupRequest>> {
        let mut alerts = Vec::new();
        for row in self.called_shifts(alarm_id).await? {
            if let Some(alert) = self.evaluate_shift(alarm_id, row, keyword).await? {
                alerts.push(alert);
            }
        }
        Ok(BackupRequest::new(alerts))
    }

    /// The shift of every vehicle the alarm called: the linked `roster_id` shift, plus each unit
    /// named in `resource_called` that has a shift at the alarm time (the newest one per unit),
    /// ordered by unit name. Same selection as `AlarmService::called_shift_units`.
    async fn called_shifts(&self, alarm_id: Uuid) -> AppResult<Vec<ShiftUnitRow>> {
        Ok(sqlx::query_as::<_, ShiftUnitRow>(
            r#"
            SELECT *
            FROM (
                SELECT DISTINCT ON (u.id)
                       rs.id AS shift_id, rs.status, u.id AS unit_id, u.name AS unit_name,
                       u.use_backup_when, u.backup_group, u.backup_group_id, g.name AS group_name
                FROM alarms a
                JOIN roster_shifts rs ON rs.id = a.roster_id
                   OR (rs.start_at <= COALESCE(a.alarm_datetime, a.created_at)
                       AND rs.end_at >= COALESCE(a.alarm_datetime, a.created_at))
                JOIN units u ON u.id = rs.unit_id
                LEFT JOIN groups g ON g.id = u.backup_group_id
                WHERE a.id = $1
                  AND (rs.id = a.roster_id
                       OR upper(u.name) = ANY(alarm_resource_units(a.resource_called)))
                ORDER BY u.id, (rs.id IS NOT DISTINCT FROM a.roster_id) DESC, rs.start_at DESC
            ) called
            ORDER BY unit_name
            "#,
        )
        .bind(alarm_id)
        .fetch_all(&self.pool)
        .await?)
    }

    /// One called vehicle: its alert, or `None` (logged) when its rules do not ask for backup or
    /// its group is not linked.
    async fn evaluate_shift(
        &self,
        alarm_id: Uuid,
        row: ShiftUnitRow,
        keyword: Option<&str>,
    ) -> AppResult<Option<BackupAlert>> {
        let reason = if Self::backup_should_trigger(&row.status, row.use_backup_when.as_ref()) {
            BackupReason::ShiftStatus
        } else if let Some(rule_id) = self.matching_keyword_rule(row.unit_id, keyword).await? {
            BackupReason::KeywordRule(rule_id)
        } else {
            tracing::info!(
                alarm_id = %alarm_id,
                roster_id = %row.shift_id,
                unit = %row.unit_name,
                status = %row.status,
                keyword = ?keyword,
                "Neither shift status nor alarm word requests backup"
            );
            return Ok(None);
        };

        let Some(group_id) = row.backup_group_id else {
            if let Some(name) = row
                .backup_group
                .as_deref()
                .map(str::trim)
                .filter(|n| !n.is_empty())
            {
                tracing::warn!(
                    alarm_id = %alarm_id,
                    roster_id = %row.shift_id,
                    unit = %row.unit_name,
                    backup_group = %name,
                    "Backup group name set but not linked to a group; no backup push"
                );
            }
            return Ok(None);
        };

        let user_ids = self.backup_members(group_id).await?;
        Ok(Some(BackupAlert {
            reason,
            unit_id: row.unit_id,
            unit_name: row.unit_name,
            group_id,
            group_name: row.group_name.unwrap_or_default(),
            shift_status: Some(row.status),
            user_ids,
        }))
    }

    /// For a new alarm without a roster shift: the manual vehicle named like one of the units in
    /// `resource_called` (split on `,` / `;` like the shift lookup, case-insensitive) asks its
    /// backup group unconditionally. An alarm starts one round, so with several manual vehicles
    /// the first by name that has a backup group wins. `None` when no manual vehicle
    /// matches or it has no backup group (logged as a warning). Roster units never match here;
    /// they go through [`Self::resolve_backup_request`]. An empty member list is still `Some`.
    pub async fn resolve_manual_vehicle_backup(
        &self,
        resource_called: &str,
    ) -> AppResult<Option<BackupAlert>> {
        let candidates = resource_called_candidates(resource_called);
        if candidates.is_empty() {
            return Ok(None);
        }
        let Some(row) = sqlx::query_as::<_, ManualVehicleRow>(
            r#"
            SELECT u.id AS unit_id, u.name AS unit_name, u.backup_group_id, g.name AS group_name
            FROM units u
            LEFT JOIN groups g ON g.id = u.backup_group_id
            WHERE u.source = 'manual'
              AND upper(u.name) IN (SELECT upper(c) FROM unnest($1::text[]) AS c)
            ORDER BY (u.backup_group_id IS NULL), u.name
            LIMIT 1
            "#,
        )
        .bind(&candidates)
        .fetch_optional(&self.pool)
        .await?
        else {
            return Ok(None);
        };
        let (Some(group_id), Some(group_name)) = (row.backup_group_id, row.group_name) else {
            tracing::warn!(
                unit = %row.unit_name,
                "Alarm for a manual vehicle without a backup group; no backup push"
            );
            return Ok(None);
        };

        let user_ids = self.backup_members(group_id).await?;
        Ok(Some(BackupAlert {
            reason: BackupReason::ManualVehicle,
            unit_id: row.unit_id,
            unit_name: row.unit_name,
            group_id,
            group_name,
            shift_status: None,
            user_ids,
        }))
    }

    /// Active members of `group_id`, sorted. On-duty crew are not excluded: they answer like
    /// every other member.
    async fn backup_members(&self, group_id: Uuid) -> AppResult<Vec<Uuid>> {
        Ok(sqlx::query_scalar(
            r#"
            SELECT DISTINCT ug.user_id
            FROM user_groups ug
            JOIN users u ON u.id = ug.user_id
            WHERE ug.group_id = $1 AND u.is_active
            ORDER BY ug.user_id
            "#,
        )
        .bind(group_id)
        .fetch_all(&self.pool)
        .await?)
    }

    /// Active keyword rule for `unit_id` whose keyword equals the alarm word (trimmed,
    /// whitespace-collapsed, case-insensitive).
    async fn matching_keyword_rule(
        &self,
        unit_id: Uuid,
        keyword: Option<&str>,
    ) -> AppResult<Option<Uuid>> {
        let keyword = keyword.map(normalize_keyword).unwrap_or_default();
        if keyword.is_empty() {
            return Ok(None);
        }
        Ok(sqlx::query_scalar(
            r#"
            SELECT r.id
            FROM alarm_feedback_rules r
            JOIN alarm_feedback_rule_units ru ON ru.rule_id = r.id
            WHERE r.is_active AND ru.unit_id = $1 AND LOWER(r.keyword) = LOWER($2)
            LIMIT 1
            "#,
        )
        .bind(unit_id)
        .bind(&keyword)
        .fetch_optional(&self.pool)
        .await?)
    }

    /// Starts a response round asking every group of `request`: records it with one
    /// `alarm_response_round_groups` row per triggering vehicle and makes it the alarm's current
    /// round (snapshot of the first group on `alarms`), which resets the answers and the window.
    /// A new alarm starts at most one round (`None` when one exists, e.g. a payload processed
    /// twice); a follow-up mail always starts a fresh one. Returns the new round's id.
    pub async fn start_round(
        &self,
        alarm_id: Uuid,
        request: &BackupRequest,
        from_follow_up: bool,
    ) -> AppResult<Option<Uuid>> {
        let Some(first) = request.alerts.first() else {
            return Ok(None);
        };
        let (group_id, reason) = (first.group_id, first.reason);
        let mut tx: Transaction<'_, Postgres> = self.pool.begin().await?;
        let current: Option<Option<Uuid>> =
            sqlx::query_scalar("SELECT backup_round_id FROM alarms WHERE id = $1 FOR UPDATE")
                .bind(alarm_id)
                .fetch_optional(&mut *tx)
                .await?;
        let Some(current) = current else {
            return Err(AppError::NotFound(MSG_ALARM_NOT_FOUND.into()));
        };
        if current.is_some() && !from_follow_up {
            return Ok(None);
        }
        let (round_id, started_at): (Uuid, DateTime<Utc>) = sqlx::query_as(
            r#"
            INSERT INTO alarm_response_rounds
                (alarm_id, backup_group_id, reason, rule_id, from_follow_up)
            VALUES ($1, $2, $3, $4, $5)
            RETURNING id, started_at
            "#,
        )
        .bind(alarm_id)
        .bind(group_id)
        .bind(reason.as_str())
        .bind(reason.rule_id())
        .bind(from_follow_up)
        .fetch_one(&mut *tx)
        .await?;
        for (position, alert) in request.alerts.iter().enumerate() {
            sqlx::query(
                r#"
                INSERT INTO alarm_response_round_groups
                    (round_id, group_id, unit_id, reason, rule_id, shift_status, position)
                VALUES ($1, $2, $3, $4, $5, $6, $7)
                "#,
            )
            .bind(round_id)
            .bind(alert.group_id)
            .bind(alert.unit_id)
            .bind(alert.reason.as_str())
            .bind(alert.reason.rule_id())
            .bind(&alert.shift_status)
            .bind(i16::try_from(position).unwrap_or(i16::MAX))
            .execute(&mut *tx)
            .await?;
        }
        sqlx::query(
            r#"
            UPDATE alarms
            SET backup_round_id = $2, backup_requested_at = $3, backup_group_id = $4,
                backup_reason = $5, backup_rule_id = $6
            WHERE id = $1
            "#,
        )
        .bind(alarm_id)
        .bind(round_id)
        .bind(started_at)
        .bind(group_id)
        .bind(reason.as_str())
        .bind(reason.rule_id())
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(Some(round_id))
    }

    async fn fetch_alarm(&self, alarm_id: Uuid) -> AppResult<Option<AlarmRow>> {
        Ok(sqlx::query_as::<_, AlarmRow>(
            r#"
            SELECT a.id, a.incident_number, a.keyword, a.resource_called, a.alarm_datetime,
                   a.backup_requested_at, a.backup_group_id, a.backup_round_id,
                   COALESCE(trig.unit_names, u.name, a.resource_called) AS unit_name,
                   COALESCE(trig.shift_status, rs.status) AS shift_status,
                   trig.group_names AS backup_group_name,
                   COALESCE(a.backup_requested_at, a.alarm_datetime, a.created_at)
                       + make_interval(mins => $2::int) AS respond_until
            FROM alarms a
            LEFT JOIN roster_shifts rs ON rs.id = a.roster_id
            LEFT JOIN units u ON u.id = rs.unit_id
            LEFT JOIN LATERAL (
                -- The current round's vehicles and groups, in trigger order, each name once.
                SELECT
                    (SELECT string_agg(name, ', ' ORDER BY pos) FROM (
                        SELECT un.name, MIN(rg.position) AS pos
                        FROM alarm_response_round_groups rg
                        JOIN units un ON un.id = rg.unit_id
                        WHERE rg.round_id = a.backup_round_id
                        GROUP BY un.name) x) AS unit_names,
                    (SELECT string_agg(name, ', ' ORDER BY pos) FROM (
                        SELECT g.name, MIN(rg.position) AS pos
                        FROM alarm_response_round_groups rg
                        JOIN groups g ON g.id = rg.group_id
                        WHERE rg.round_id = a.backup_round_id
                        GROUP BY g.name) x) AS group_names,
                    (SELECT rg.shift_status
                     FROM alarm_response_round_groups rg
                     WHERE rg.round_id = a.backup_round_id
                     ORDER BY rg.position
                     LIMIT 1) AS shift_status
            ) trig ON true
            WHERE a.id = $1
            "#,
        )
        .bind(alarm_id)
        .bind(self.window_minutes)
        .fetch_optional(&self.pool)
        .await?)
    }

    /// Backup rule: backup was requested and the user is a direct member of one of the current
    /// round's groups, on duty for a called shift or not.
    pub async fn is_eligible(&self, alarm_id: Uuid, user_id: Uuid) -> AppResult<bool> {
        Ok(sqlx::query_scalar::<_, bool>(
            r#"
            SELECT EXISTS (
                SELECT 1 FROM alarms a
                JOIN alarm_response_round_groups rg ON rg.round_id = a.backup_round_id
                JOIN user_groups ug ON ug.group_id = rg.group_id
                WHERE a.id = $1 AND a.backup_requested_at IS NOT NULL AND ug.user_id = $2
            )
            "#,
        )
        .bind(alarm_id)
        .bind(user_id)
        .fetch_one(&self.pool)
        .await?)
    }

    /// 404 when the alarm is unknown, 403 when the user is not an eligible backup member.
    pub async fn context(&self, alarm_id: Uuid, user_id: Uuid) -> AppResult<AlarmResponseContext> {
        let row = self
            .fetch_alarm(alarm_id)
            .await?
            .ok_or_else(|| AppError::NotFound(MSG_ALARM_NOT_FOUND.into()))?;
        if !self.is_eligible(alarm_id, user_id).await? {
            return Err(AppError::Forbidden(MSG_NOT_ELIGIBLE.into()));
        }
        // Answers of earlier rounds do not count: a new round asks everybody again.
        let own: Option<(String, DateTime<Utc>)> = sqlx::query_as(
            "SELECT answer, updated_at FROM alarm_responses WHERE round_id = $1 AND user_id = $2",
        )
        .bind(row.backup_round_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;
        let is_open = row.is_open();
        let (my_answer, responded_at) = match own {
            Some((answer, at)) => (AlarmResponseAnswer::parse(&answer), Some(at)),
            None => (None, None),
        };
        Ok(AlarmResponseContext {
            alarm: row.into_alarm(),
            role: RespondentRole::Backup,
            is_open,
            my_answer,
            responded_at,
        })
    }

    /// Upserts the answer while the window is open. 404 / 403 as in [`Self::context`], 409 when
    /// the window has closed. The eligibility and window checks are repeated inside the INSERT
    /// so a concurrent change cannot slip an answer in after the deadline. Submitting the answer
    /// already on file writes nothing (`changed == false`), also when an identical answer lands
    /// concurrently: the upsert only fires on a real change, so only one request audits it.
    pub async fn submit(
        &self,
        alarm_id: Uuid,
        user_id: Uuid,
        answer: AlarmResponseAnswer,
    ) -> AppResult<AlarmResponseSubmission> {
        let current = self.context(alarm_id, user_id).await?;
        if !current.is_open {
            return Err(AppError::Conflict(MSG_WINDOW_CLOSED.into()));
        }
        if current.my_answer == Some(answer) {
            return Ok(AlarmResponseSubmission {
                context: current,
                changed: false,
            });
        }
        let responded_at = match self.try_store_answer(alarm_id, user_id, answer).await? {
            Some(at) => at,
            None => {
                // Nothing written: a concurrent request stored the same answer first, the window
                // closed / eligibility ended meanwhile, or a follow-up started a new round while
                // the INSERT waited for the alarm row. Its re-check of the round's groups runs on
                // the statement's original snapshot and misses the new round's groups, so an
                // open window gets one retry with a fresh statement.
                let latest = self.context(alarm_id, user_id).await?;
                if latest.my_answer == Some(answer) {
                    return Ok(AlarmResponseSubmission {
                        context: latest,
                        changed: false,
                    });
                }
                if !latest.is_open {
                    return Err(AppError::Conflict(MSG_WINDOW_CLOSED.into()));
                }
                match self.try_store_answer(alarm_id, user_id, answer).await? {
                    Some(at) => at,
                    None => return Err(AppError::Conflict(MSG_WINDOW_CLOSED.into())),
                }
            }
        };
        // Built from what is known instead of re-read: a failing query after the commit must not
        // turn a stored answer into an error response.
        Ok(AlarmResponseSubmission {
            context: AlarmResponseContext {
                my_answer: Some(answer),
                responded_at: Some(responded_at),
                ..current
            },
            changed: true,
        })
    }

    /// Writes the answer into the alarm's current round and audits it, in one transaction.
    /// `None` (nothing written, rolled back) when the user is not in one of the round's groups,
    /// the window has closed, or the same answer is already on file.
    async fn try_store_answer(
        &self,
        alarm_id: Uuid,
        user_id: Uuid,
        answer: AlarmResponseAnswer,
    ) -> AppResult<Option<DateTime<Utc>>> {
        let mut tx: Transaction<'_, Postgres> = self.pool.begin().await?;
        let responded_at: Option<DateTime<Utc>> = sqlx::query_scalar(
            r#"
            INSERT INTO alarm_responses (alarm_id, round_id, user_id, answer)
            SELECT a.id, a.backup_round_id, $2, $3
            FROM alarms a
            WHERE a.id = $1
              AND a.backup_round_id IS NOT NULL
              AND EXISTS (
                  SELECT 1 FROM alarm_response_round_groups rg
                  JOIN user_groups ug ON ug.group_id = rg.group_id AND ug.user_id = $2
                  WHERE rg.round_id = a.backup_round_id
              )
              AND NOW() < a.backup_requested_at + make_interval(mins => $4::int)
            -- Waits for a round being started concurrently (start_round locks the alarm row)
            -- and then reads the new round id, so an answer never lands in a superseded round.
            -- The group check may then miss the new round's groups; `submit` retries.
            FOR SHARE OF a
            ON CONFLICT (round_id, user_id) DO UPDATE SET
                answer = EXCLUDED.answer,
                updated_at = NOW()
            WHERE alarm_responses.answer IS DISTINCT FROM EXCLUDED.answer
            RETURNING updated_at
            "#,
        )
        .bind(alarm_id)
        .bind(user_id)
        .bind(answer.as_str())
        .bind(self.window_minutes)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(responded_at) = responded_at else {
            // Dropping `tx` rolls it back.
            return Ok(None);
        };
        AuthService::create_audit_log_in_tx(
            &mut tx,
            CreateAuditLog::new("alarm_response_submitted")
                .with_user(user_id)
                .with_resource("alarm", alarm_id)
                .with_details(json!({ "answer": answer.as_str() })),
        )
        .await?;
        tx.commit().await?;
        Ok(Some(responded_at))
    }

    /// Who may receive live response counts for this alarm without `alarms:see_all`: the crew
    /// of the linked shift (the same crew match as the `alarms:see_own` list) and, once backup
    /// was requested, every group of the current round.
    pub async fn notification_audience(&self, alarm_id: Uuid) -> AppResult<Vec<Uuid>> {
        Ok(sqlx::query_scalar::<_, Uuid>(
            r#"
            SELECT ra.user_id
            FROM alarms a
            JOIN roster_assignments ra ON ra.roster_shift_id = a.roster_id
            WHERE a.id = $1 AND ra.user_id IS NOT NULL
            UNION
            SELECT ug.user_id
            FROM alarms a
            JOIN alarm_response_round_groups rg ON rg.round_id = a.backup_round_id
            JOIN user_groups ug ON ug.group_id = rg.group_id
            WHERE a.id = $1 AND a.backup_requested_at IS NOT NULL
            "#,
        )
        .bind(alarm_id)
        .fetch_all(&self.pool)
        .await?)
    }

    async fn called_shift_ids(&self, alarm_id: Uuid) -> AppResult<Vec<Uuid>> {
        Ok(self
            .called_shifts(alarm_id)
            .await?
            .into_iter()
            .map(|row| row.shift_id)
            .collect())
    }

    /// Who is coming: on-duty crew first (automatic), then backup answers, and who is not.
    /// "No answer" is a count only. A crew member who is also in the backup group is listed
    /// once, as a backup member with their own answer.
    pub async fn summary(&self, alarm_id: Uuid) -> AppResult<AlarmResponsesSummary> {
        let row = self
            .fetch_alarm(alarm_id)
            .await?
            .ok_or_else(|| AppError::NotFound(MSG_ALARM_NOT_FOUND.into()))?;
        let tally = self.tally(&row).await?;
        Ok(AlarmResponsesSummary {
            alarm_id,
            respond_until: row.respond_until,
            is_open: row.is_open(),
            backup_requested_at: row.backup_requested_at,
            backup_group_name: row.backup_group_name,
            has_round: row.backup_round_id.is_some(),
            coming: tally.coming,
            coming_later: tally.coming_later,
            not_coming: tally.not_coming,
            counts: tally.counts,
        })
    }

    /// Counts of the alarm's current round, as in [`Self::summary`].
    async fn counts_for(&self, row: &AlarmRow) -> AppResult<AlarmResponseCounts> {
        Ok(self.tally(row).await?.counts)
    }

    /// Crew of every called shift (each person once, in position order) and the members of every
    /// group of the current round (each person once, whichever groups they are in).
    async fn tally(&self, row: &AlarmRow) -> AppResult<RoundTally> {
        let shift_ids = self.called_shift_ids(row.id).await?;
        let crew: Vec<CrewRow> = if shift_ids.is_empty() {
            Vec::new()
        } else {
            sqlx::query_as::<_, CrewRow>(
                r#"
                SELECT ra.user_id, u.firstname, u.name, u.handle
                FROM roster_assignments ra
                JOIN users u ON u.id = ra.user_id
                WHERE ra.roster_shift_id = ANY($1) AND ra.user_id IS NOT NULL
                GROUP BY ra.user_id, u.firstname, u.name, u.handle
                ORDER BY MIN(ra.position_order), u.name, u.firstname
                "#,
            )
            .bind(&shift_ids)
            .fetch_all(&self.pool)
            .await?
        };

        let backup: Vec<BackupMemberRow> = match row.backup_round_id {
            Some(round_id) => {
                sqlx::query_as::<_, BackupMemberRow>(
                    r#"
                    SELECT u.id AS user_id, u.firstname, u.name, u.handle,
                           r.answer, r.updated_at AS responded_at
                    FROM users u
                    LEFT JOIN alarm_responses r ON r.round_id = $1 AND r.user_id = u.id
                    WHERE u.id IN (
                        SELECT ug.user_id
                        FROM alarm_response_round_groups rg
                        JOIN user_groups ug ON ug.group_id = rg.group_id
                        WHERE rg.round_id = $1
                    )
                      AND (u.is_active OR r.user_id IS NOT NULL)
                    ORDER BY r.updated_at ASC NULLS LAST, u.name, u.firstname
                    "#,
                )
                .bind(round_id)
                .fetch_all(&self.pool)
                .await?
            }
            None => Vec::new(),
        };

        // Crew who are also in the backup group answer like every other member; only the rest
        // of the crew count as coming automatically.
        let backup_ids: HashSet<Uuid> = backup.iter().map(|m| m.user_id).collect();
        let auto_crew: Vec<&CrewRow> = crew
            .iter()
            .filter(|c| !backup_ids.contains(&c.user_id))
            .collect();
        let mut coming: Vec<AlarmResponder> = auto_crew
            .iter()
            .map(|c| AlarmResponder {
                user_id: c.user_id,
                display_name: display_name(c.firstname.as_deref(), c.name.as_deref(), &c.handle),
                handle: c.handle.clone(),
                role: RespondentRole::OnDuty,
                responded_at: None,
            })
            .collect();
        let mut coming_later: Vec<AlarmResponder> = Vec::new();
        let mut not_coming: Vec<AlarmResponder> = Vec::new();
        let mut counts = AlarmResponseCounts::default();
        let backup_count = backup.len();

        for member in backup {
            let responder = AlarmResponder {
                user_id: member.user_id,
                display_name: display_name(
                    member.firstname.as_deref(),
                    member.name.as_deref(),
                    &member.handle,
                ),
                handle: member.handle.clone(),
                role: RespondentRole::Backup,
                responded_at: member.responded_at,
            };
            match member
                .answer
                .as_deref()
                .and_then(AlarmResponseAnswer::parse)
            {
                Some(AlarmResponseAnswer::Coming) => coming.push(responder),
                Some(AlarmResponseAnswer::ComingLater) => coming_later.push(responder),
                Some(AlarmResponseAnswer::NotComing) => not_coming.push(responder),
                None => counts.no_answer += 1,
            }
        }

        counts.coming = coming.len();
        counts.coming_later = coming_later.len();
        counts.not_coming = not_coming.len();
        counts.eligible = auto_crew.len() + backup_count;

        Ok(RoundTally {
            coming,
            coming_later,
            not_coming,
            counts,
        })
    }

    /// Whether the user, still a member of one of the round's groups, answered "coming" / "coming
    /// later" in its current round. Grants per-alarm detail access without
    /// `alarms:view_details`; switching to "not coming", leaving the group or a new round revokes
    /// it. Deliberately stricter than the `alarms:see_own` list, which matches any round.
    pub async fn answered_coming(&self, alarm_id: Uuid, user_id: Uuid) -> AppResult<bool> {
        Ok(sqlx::query_scalar::<_, bool>(
            r#"
            SELECT EXISTS (
                SELECT 1
                FROM alarm_responses r
                JOIN alarms a ON r.round_id = a.backup_round_id
                JOIN alarm_response_round_groups rg ON rg.round_id = r.round_id
                JOIN user_groups ug ON ug.group_id = rg.group_id AND ug.user_id = r.user_id
                WHERE a.id = $1
                  AND r.user_id = $2
                  AND r.answer IN ('coming', 'coming_later')
            )
            "#,
        )
        .bind(alarm_id)
        .bind(user_id)
        .fetch_one(&self.pool)
        .await?)
    }

    /// Alarms the user was asked about (backup member, on duty for the shift or not) whose
    /// current round is still inside the window, newest first. Only unanswered ones unless `include_answered`.
    pub async fn pending_for(
        &self,
        user_id: Uuid,
        include_answered: bool,
    ) -> AppResult<Vec<PendingAlarmResponse>> {
        let rows = sqlx::query_as::<_, PendingRow>(
            r#"
            SELECT a.id, a.incident_number, a.keyword, a.resource_called, a.alarm_datetime,
                   a.backup_requested_at, a.backup_group_id, a.backup_round_id,
                   COALESCE(trig.unit_names, u.name, a.resource_called) AS unit_name,
                   COALESCE(trig.shift_status, rs.status) AS shift_status,
                   NULL::text AS backup_group_name,
                   a.backup_requested_at + make_interval(mins => $2::int) AS respond_until,
                   r.answer AS my_answer, r.updated_at AS my_responded_at
            FROM alarms a
            LEFT JOIN alarm_responses r ON r.round_id = a.backup_round_id AND r.user_id = $1
            LEFT JOIN roster_shifts rs ON rs.id = a.roster_id
            LEFT JOIN units u ON u.id = rs.unit_id
            LEFT JOIN LATERAL (
                -- Same as fetch_alarm: the round's vehicles in trigger order, each name once.
                SELECT
                    (SELECT string_agg(name, ', ' ORDER BY pos) FROM (
                        SELECT un.name, MIN(rg.position) AS pos
                        FROM alarm_response_round_groups rg
                        JOIN units un ON un.id = rg.unit_id
                        WHERE rg.round_id = a.backup_round_id
                        GROUP BY un.name) x) AS unit_names,
                    (SELECT rg.shift_status
                     FROM alarm_response_round_groups rg
                     WHERE rg.round_id = a.backup_round_id
                     ORDER BY rg.position
                     LIMIT 1) AS shift_status
            ) trig ON true
            WHERE a.backup_round_id IS NOT NULL
              AND EXISTS (
                  SELECT 1 FROM alarm_response_round_groups rg
                  JOIN user_groups ug ON ug.group_id = rg.group_id AND ug.user_id = $1
                  WHERE rg.round_id = a.backup_round_id
              )
              AND NOW() < a.backup_requested_at + make_interval(mins => $2::int)
              AND ($3 OR r.user_id IS NULL)
            ORDER BY COALESCE(a.alarm_datetime, a.created_at) DESC, a.created_at DESC
            "#,
        )
        .bind(user_id)
        .bind(self.window_minutes)
        .bind(include_answered)
        .fetch_all(&self.pool)
        .await?;
        let mut items = Vec::with_capacity(rows.len());
        for row in rows {
            let counts = self.counts_for(&row.alarm).await?;
            items.push(PendingAlarmResponse {
                alarm: row.alarm.into_alarm(),
                role: RespondentRole::Backup,
                my_answer: row
                    .my_answer
                    .as_deref()
                    .and_then(AlarmResponseAnswer::parse),
                responded_at: row.my_responded_at,
                counts,
            });
        }
        Ok(items)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support;
    use serde_json::json;

    fn trigger(status: &str, list: Option<serde_json::Value>) -> bool {
        AlarmResponseService::backup_should_trigger(status, list.as_ref())
    }

    #[test]
    fn missing_list_falls_back_to_incomplete_and_empty() {
        assert!(trigger("INCOMPLETE", None));
        assert!(trigger("EMPTY", None));
        assert!(!trigger("DEGRADED", None));
        assert!(!trigger("COMPLETE", None));
    }

    #[test]
    fn explicit_list_replaces_the_fallback() {
        let list = json!(["DEGRADED", "INCOMPLETE", "EMPTY"]);
        assert!(trigger("DEGRADED", Some(list.clone())));
        assert!(trigger("INCOMPLETE", Some(list.clone())));
        assert!(!trigger("COMPLETE", Some(list)));
        // A list that omits the fallback values really omits them.
        let only = json!(["DEGRADED"]);
        assert!(trigger("DEGRADED", Some(only.clone())));
        assert!(!trigger("INCOMPLETE", Some(only)));
    }

    #[test]
    fn comparison_ignores_case_and_whitespace() {
        let list = json!([" degraded "]);
        assert!(trigger("Degraded", Some(list.clone())));
        assert!(trigger("  DEGRADED\n", Some(list)));
        assert!(trigger(" incomplete ", None));
    }

    #[test]
    fn empty_or_malformed_lists_fall_back() {
        assert!(trigger("INCOMPLETE", Some(json!([]))));
        assert!(!trigger("DEGRADED", Some(json!([]))));
        assert!(trigger("EMPTY", Some(json!("INCOMPLETE"))));
        assert!(trigger("EMPTY", Some(json!({"a": 1}))));
        assert!(trigger("INCOMPLETE", Some(json!([1, 2, null]))));
        assert!(trigger("INCOMPLETE", Some(json!(["", "   "]))));
    }

    #[test]
    fn non_string_elements_are_ignored_but_strings_still_count() {
        let list = json!([1, null, "DEGRADED"]);
        assert!(trigger("DEGRADED", Some(list.clone())));
        assert!(!trigger("1", Some(list.clone())));
        assert!(!trigger("INCOMPLETE", Some(list)));
    }

    #[test]
    fn blank_status_never_triggers() {
        assert!(!trigger("", None));
        assert!(!trigger("   ", Some(json!(["", "INCOMPLETE"]))));
    }

    #[test]
    fn answer_round_trips_and_rejects_unknown_values() {
        for answer in [
            AlarmResponseAnswer::Coming,
            AlarmResponseAnswer::ComingLater,
            AlarmResponseAnswer::NotComing,
        ] {
            assert_eq!(AlarmResponseAnswer::parse(answer.as_str()), Some(answer));
        }
        assert_eq!(
            AlarmResponseAnswer::parse(" coming_later "),
            Some(AlarmResponseAnswer::ComingLater)
        );
        assert_eq!(AlarmResponseAnswer::parse("Coming"), None);
        assert_eq!(AlarmResponseAnswer::parse("maybe"), None);
        assert_eq!(AlarmResponseAnswer::parse(""), None);
        assert_eq!(
            serde_json::to_value(AlarmResponseAnswer::ComingLater).unwrap(),
            json!("coming_later")
        );
    }

    #[test]
    fn display_name_falls_back_to_handle() {
        assert_eq!(
            display_name(Some(" Anna "), Some("Muster"), "ANMU01"),
            "Anna Muster"
        );
        assert_eq!(display_name(Some("Anna"), None, "ANMU01"), "Anna");
        assert_eq!(display_name(None, Some("Muster"), "ANMU01"), "Muster");
        assert_eq!(display_name(None, None, "ANMU01"), "ANMU01");
    }

    fn alert(unit: &str, group: &str, user_ids: Vec<Uuid>) -> BackupAlert {
        BackupAlert {
            reason: BackupReason::ShiftStatus,
            unit_id: Uuid::new_v4(),
            unit_name: unit.into(),
            group_id: Uuid::new_v4(),
            group_name: group.into(),
            shift_status: Some("INCOMPLETE".into()),
            user_ids,
        }
    }

    #[test]
    fn backup_request_merges_groups_and_asks_each_person_once() {
        assert!(BackupRequest::new(Vec::new()).is_none());
        let (a, b, c) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
        let request = BackupRequest::new(vec![
            alert("JUNGLINSTER-HLF11", "Alarmgruppe HLF", vec![a, b]),
            alert("JUNGLINSTER-RTW2", "Alarmgruppe RTW", vec![b, c]),
            alert("JUNGLINSTER-RTW3", "Alarmgruppe RTW", vec![c]),
        ])
        .unwrap();
        let mut expected = vec![a, b, c];
        expected.sort_unstable();
        assert_eq!(request.user_ids(), expected);
        assert_eq!(
            request.unit_names(),
            "JUNGLINSTER-HLF11, JUNGLINSTER-RTW2, JUNGLINSTER-RTW3"
        );
        assert_eq!(
            request.group_names(),
            vec!["Alarmgruppe HLF", "Alarmgruppe RTW"]
        );
    }

    #[test]
    fn wire_types_serialise_camel_case() {
        let counts = AlarmResponseCounts {
            coming: 3,
            coming_later: 1,
            not_coming: 2,
            no_answer: 4,
            eligible: 10,
        };
        assert_eq!(
            serde_json::to_value(counts).unwrap(),
            json!({"coming": 3, "comingLater": 1, "notComing": 2, "noAnswer": 4, "eligible": 10})
        );

        let pending = PendingAlarmResponse {
            alarm: AlarmResponseAlarm {
                alarm_id: Uuid::nil(),
                incident_number: "2026-0001".into(),
                keyword: Some("Brand".into()),
                resource_called: None,
                unit_name: Some("HLF 1".into()),
                shift_status: Some("INCOMPLETE".into()),
                alarm_datetime: None,
                respond_until: DateTime::<Utc>::from_timestamp(1_791_271_800, 0).unwrap(),
                backup_requested_at: None,
            },
            role: RespondentRole::Backup,
            my_answer: None,
            responded_at: None,
            counts: AlarmResponseCounts::default(),
        };
        let value = serde_json::to_value(&pending).unwrap();
        assert_eq!(value["alarmId"], json!(Uuid::nil().to_string()));
        assert_eq!(value["incidentNumber"], json!("2026-0001"));
        assert_eq!(value["unitName"], json!("HLF 1"));
        assert_eq!(value["shiftStatus"], json!("INCOMPLETE"));
        assert_eq!(value["role"], json!("backup"));
        assert!(value["respondUntil"].is_string());
        assert!(
            value.get("alarm").is_none(),
            "alarm fields must be flattened"
        );
        // New keys are always present, `null` when unanswered.
        assert_eq!(value["myAnswer"], serde_json::Value::Null);
        assert!(value.as_object().unwrap().contains_key("myAnswer"));
        assert_eq!(value["respondedAt"], serde_json::Value::Null);
        assert!(value.as_object().unwrap().contains_key("respondedAt"));
        assert_eq!(
            value["counts"],
            json!({"coming": 0, "comingLater": 0, "notComing": 0, "noAnswer": 0, "eligible": 0})
        );

        let answered = PendingAlarmResponse {
            my_answer: Some(AlarmResponseAnswer::ComingLater),
            ..pending
        };
        assert_eq!(
            serde_json::to_value(&answered).unwrap()["myAnswer"],
            json!("coming_later")
        );
    }

    #[test]
    fn summary_serialises_round_flag_and_not_coming_names() {
        let responder = AlarmResponder {
            user_id: Uuid::nil(),
            display_name: "Anna Muster".into(),
            handle: "ANMU01".into(),
            role: RespondentRole::Backup,
            responded_at: None,
        };
        let summary = AlarmResponsesSummary {
            alarm_id: Uuid::nil(),
            respond_until: DateTime::<Utc>::from_timestamp(1_791_271_800, 0).unwrap(),
            is_open: false,
            backup_requested_at: None,
            backup_group_name: Some("Alarmgruppe HLF".into()),
            has_round: true,
            coming: Vec::new(),
            coming_later: Vec::new(),
            not_coming: vec![responder],
            counts: AlarmResponseCounts {
                not_coming: 1,
                eligible: 1,
                ..AlarmResponseCounts::default()
            },
        };
        let value = serde_json::to_value(&summary).unwrap();
        assert_eq!(value["hasRound"], json!(true));
        assert_eq!(value["isOpen"], json!(false));
        assert_eq!(value["notComing"][0]["displayName"], json!("Anna Muster"));
        assert_eq!(value["notComing"][0]["role"], json!("backup"));
        assert_eq!(value["comingLater"], json!([]));
        assert_eq!(value["counts"]["notComing"], json!(1));
    }

    async fn insert_unit(
        pool: &PgPool,
        name: &str,
        source: &str,
        backup_group_id: Option<Uuid>,
    ) -> Uuid {
        sqlx::query_scalar(
            "INSERT INTO units (name, source, backup_group_id) VALUES ($1, $2, $3) RETURNING id",
        )
        .bind(name)
        .bind(source)
        .bind(backup_group_id)
        .fetch_one(pool)
        .await
        .unwrap()
    }

    #[tokio::test]
    async fn manual_vehicle_with_group_asks_its_members() {
        let Some(pool) = test_support::pool().await else {
            return;
        };
        let service = AlarmResponseService::new(pool.clone(), 15);
        let (group_id, member) = test_support::group_with_member(&pool).await;
        let name = test_support::unique_name("Test-Straße-MTW");
        let unit_id = insert_unit(&pool, &name, "manual", Some(group_id)).await;

        let alert = service
            .resolve_manual_vehicle_backup(&format!("JUNGLINSTER-HLF11; {} ,", name.to_lowercase()))
            .await
            .unwrap()
            .expect("alert for the manual vehicle");
        assert_eq!(alert.reason, BackupReason::ManualVehicle);
        assert_eq!(alert.reason.as_str(), "manual_vehicle");
        assert_eq!(alert.reason.rule_id(), None);
        assert_eq!(alert.unit_id, unit_id);
        assert_eq!(alert.group_id, group_id);
        assert_eq!(alert.shift_status, None);
        assert_eq!(alert.user_ids, vec![member]);

        test_support::delete_unit(&pool, unit_id).await;
        test_support::delete_group_with_member(&pool, group_id, member).await;
    }

    #[tokio::test]
    async fn manual_vehicle_without_group_asks_nobody() {
        let Some(pool) = test_support::pool().await else {
            return;
        };
        let service = AlarmResponseService::new(pool.clone(), 15);
        let name = test_support::unique_name("Test-MTW");
        let unit_id = insert_unit(&pool, &name, "manual", None).await;

        let alert = service.resolve_manual_vehicle_backup(&name).await.unwrap();
        assert!(alert.is_none());

        test_support::delete_unit(&pool, unit_id).await;
    }

    #[tokio::test]
    async fn roster_unit_of_the_same_name_is_not_a_manual_vehicle() {
        let Some(pool) = test_support::pool().await else {
            return;
        };
        let service = AlarmResponseService::new(pool.clone(), 15);
        let (group_id, member) = test_support::group_with_member(&pool).await;
        let name = test_support::unique_name("Test-HLF");
        let unit_id = insert_unit(&pool, &name, "roster", Some(group_id)).await;

        let alert = service.resolve_manual_vehicle_backup(&name).await.unwrap();
        assert!(alert.is_none());

        test_support::delete_unit(&pool, unit_id).await;
        test_support::delete_group_with_member(&pool, group_id, member).await;
    }

    #[tokio::test]
    async fn crew_in_the_backup_group_is_asked_and_answers() {
        let Some(pool) = test_support::pool().await else {
            return;
        };
        let service = AlarmResponseService::new(pool.clone(), 15);
        let (group_id, crew_member) = test_support::group_with_member(&pool).await;
        let other_crew = test_support::user(&pool).await;
        let unit_id = insert_unit(
            &pool,
            &test_support::unique_name("Test-HLF"),
            "roster",
            Some(group_id),
        )
        .await;
        let shift_id: Uuid = sqlx::query_scalar(
            "INSERT INTO roster_shifts (unit_id, start_at, end_at, status) \
             VALUES ($1, NOW() - interval '1 hour', NOW() + interval '1 hour', 'INCOMPLETE') \
             RETURNING id",
        )
        .bind(unit_id)
        .fetch_one(&pool)
        .await
        .unwrap();
        for (order, user_id) in [crew_member, other_crew].into_iter().enumerate() {
            sqlx::query(
                "INSERT INTO roster_assignments (roster_shift_id, position_name, position_order, user_id) \
                 VALUES ($1, 'Pos', $2, $3)",
            )
            .bind(shift_id)
            .bind(order as i16)
            .bind(user_id)
            .execute(&pool)
            .await
            .unwrap();
        }
        let alarm_id: Uuid = sqlx::query_scalar(
            "INSERT INTO alarms (alarm_message_id, incident_number, roster_id, alarm_datetime) \
             VALUES ($1, $1, $2, NOW()) RETURNING id",
        )
        .bind(test_support::unique_name("test-alarm"))
        .bind(shift_id)
        .fetch_one(&pool)
        .await
        .unwrap();

        // The crew member in the backup group is asked; the other crew member is not.
        let request = service
            .resolve_backup_request(alarm_id, None)
            .await
            .unwrap()
            .expect("INCOMPLETE requests backup");
        assert_eq!(request.user_ids(), vec![crew_member]);
        service
            .start_round(alarm_id, &request, false)
            .await
            .unwrap()
            .expect("round started");

        assert!(service.is_eligible(alarm_id, crew_member).await.unwrap());
        assert!(!service.is_eligible(alarm_id, other_crew).await.unwrap());
        let pending = service.pending_for(crew_member, false).await.unwrap();
        assert!(pending.iter().any(|p| p.alarm.alarm_id == alarm_id));

        let before = service.summary(alarm_id).await.unwrap();
        assert_eq!(
            before.counts.coming, 1,
            "only the other crew member is automatic"
        );
        assert_eq!(before.counts.no_answer, 1);
        assert_eq!(before.counts.eligible, 2);

        service
            .submit(alarm_id, crew_member, AlarmResponseAnswer::NotComing)
            .await
            .unwrap();
        let after = service.summary(alarm_id).await.unwrap();
        assert_eq!(after.counts.coming, 1);
        assert_eq!(after.counts.not_coming, 1);
        assert_eq!(after.counts.no_answer, 0);
        assert_eq!(after.not_coming[0].user_id, crew_member);
        assert_eq!(after.not_coming[0].role, RespondentRole::Backup);
        assert_eq!(after.coming[0].user_id, other_crew);
        assert_eq!(after.coming[0].role, RespondentRole::OnDuty);

        let _ = sqlx::query(
            "DELETE FROM audit_logs WHERE resource_type = 'alarm' AND resource_id = $1",
        )
        .bind(alarm_id)
        .execute(&pool)
        .await;
        let _ = sqlx::query("DELETE FROM alarm_response_rounds WHERE alarm_id = $1")
            .bind(alarm_id)
            .execute(&pool)
            .await;
        let _ = sqlx::query("DELETE FROM alarms WHERE id = $1")
            .bind(alarm_id)
            .execute(&pool)
            .await;
        test_support::delete_unit(&pool, unit_id).await;
        test_support::delete_user(&pool, other_crew).await;
        test_support::delete_group_with_member(&pool, group_id, crew_member).await;
    }

    async fn insert_shift(pool: &PgPool, unit_id: Uuid, status: &str) -> Uuid {
        sqlx::query_scalar(
            "INSERT INTO roster_shifts (unit_id, start_at, end_at, status) \
             VALUES ($1, NOW() - interval '1 hour', NOW() + interval '1 hour', $2) \
             RETURNING id",
        )
        .bind(unit_id)
        .bind(status)
        .fetch_one(pool)
        .await
        .unwrap()
    }

    /// The prod case: the alarm is linked to the complete RTW, but it also called an incomplete
    /// HLF and an empty second RTW. One round asks the HLF and the RTW group together.
    #[tokio::test]
    async fn every_called_vehicle_is_evaluated_and_one_round_asks_all_groups() {
        let Some(pool) = test_support::pool().await else {
            return;
        };
        let service = AlarmResponseService::new(pool.clone(), 15);
        let (hlf_group, hlf_member) = test_support::group_with_member(&pool).await;
        let (rtw_group, rtw_member) = test_support::group_with_member(&pool).await;
        let hlf_name = test_support::unique_name("Test-HLF");
        let rtw1_name = test_support::unique_name("Test-RTW1");
        let rtw2_name = test_support::unique_name("Test-RTW2");
        let hlf = insert_unit(&pool, &hlf_name, "roster", Some(hlf_group)).await;
        let rtw1 = insert_unit(&pool, &rtw1_name, "roster", Some(rtw_group)).await;
        let rtw2 = insert_unit(&pool, &rtw2_name, "roster", Some(rtw_group)).await;
        insert_shift(&pool, hlf, "INCOMPLETE").await;
        let rtw1_shift = insert_shift(&pool, rtw1, "COMPLETE").await;
        insert_shift(&pool, rtw2, "EMPTY").await;
        let alarm_id: Uuid = sqlx::query_scalar(
            "INSERT INTO alarms (alarm_message_id, incident_number, roster_id, resource_called, \
             alarm_datetime) VALUES ($1, $1, $2, $3, NOW()) RETURNING id",
        )
        .bind(test_support::unique_name("test-alarm"))
        .bind(rtw1_shift)
        .bind(format!(
            "{rtw1_name}, {}, {rtw2_name}",
            hlf_name.to_lowercase()
        ))
        .fetch_one(&pool)
        .await
        .unwrap();

        let request = service
            .resolve_backup_request(alarm_id, None)
            .await
            .unwrap()
            .expect("the HLF and the second RTW request backup");
        let units: Vec<Uuid> = request.alerts.iter().map(|a| a.unit_id).collect();
        assert_eq!(
            units,
            vec![hlf, rtw2],
            "the complete RTW does not request backup"
        );
        let mut asked = vec![hlf_member, rtw_member];
        asked.sort_unstable();
        assert_eq!(request.user_ids(), asked);

        service
            .start_round(alarm_id, &request, false)
            .await
            .unwrap()
            .expect("round started");
        assert!(service.is_eligible(alarm_id, hlf_member).await.unwrap());
        assert!(service.is_eligible(alarm_id, rtw_member).await.unwrap());

        let summary = service.summary(alarm_id).await.unwrap();
        let group_names: Vec<String> = sqlx::query_scalar(
            "SELECT name FROM groups WHERE id = ANY($1) ORDER BY array_position($1, id)",
        )
        .bind(vec![hlf_group, rtw_group])
        .fetch_all(&pool)
        .await
        .unwrap();
        assert_eq!(summary.backup_group_name, Some(group_names.join(", ")));
        assert_eq!(summary.counts.no_answer, 2);

        let context = service.context(alarm_id, rtw_member).await.unwrap();
        assert_eq!(
            context.alarm.unit_name,
            Some(format!("{hlf_name}, {rtw2_name}"))
        );
        assert_eq!(context.alarm.shift_status.as_deref(), Some("INCOMPLETE"));
        service
            .submit(alarm_id, rtw_member, AlarmResponseAnswer::Coming)
            .await
            .unwrap();
        assert!(service.answered_coming(alarm_id, rtw_member).await.unwrap());
        let pending = service.pending_for(hlf_member, false).await.unwrap();
        assert!(pending.iter().any(|p| p.alarm.alarm_id == alarm_id));

        let _ = sqlx::query(
            "DELETE FROM audit_logs WHERE resource_type = 'alarm' AND resource_id = $1",
        )
        .bind(alarm_id)
        .execute(&pool)
        .await;
        let _ = sqlx::query("DELETE FROM alarm_response_rounds WHERE alarm_id = $1")
            .bind(alarm_id)
            .execute(&pool)
            .await;
        let _ = sqlx::query("DELETE FROM alarms WHERE id = $1")
            .bind(alarm_id)
            .execute(&pool)
            .await;
        for unit_id in [hlf, rtw1, rtw2] {
            test_support::delete_unit(&pool, unit_id).await;
        }
        test_support::delete_group_with_member(&pool, hlf_group, hlf_member).await;
        test_support::delete_group_with_member(&pool, rtw_group, rtw_member).await;
    }
}
