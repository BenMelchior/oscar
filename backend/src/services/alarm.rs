use chrono::{DateTime, Datelike, FixedOffset, LocalResult, NaiveDateTime, Offset, TimeZone, Utc};
use chrono_tz::Europe::Luxembourg;
use mail_parser::MessageParser;
use serde::{Deserialize, Serialize};
use sqlx::types::Json;
use sqlx::PgPool;

use crate::error::AppResult;
use crate::services::geocoding::GeocodingService;

/// Default raw RFC822 cap — CGDIS alarm mails with PDF attachments are typically 2–3 MB.
pub const DEFAULT_ALARM_MAIL_MAX_BYTES: usize = 5 * 1024 * 1024;
/// Fallback body preview cap when HTML/text parts are empty (B16).
const MAX_ALARM_BODY_PREVIEW: usize = 16 * 1024;

/// What a mail did to an existing alarm, checked before it is ingested as a new one.
enum FollowUpOutcome {
    /// Not a follow-up of a recent alarm: ingest as a new alarm.
    NoMatch,
    /// Applied to this alarm now.
    Updated(uuid::Uuid),
    /// The same mail (Message-Id) was already applied to this alarm: nothing to do.
    AlreadyApplied(uuid::Uuid),
}

#[derive(Clone)]
pub struct AlarmService {
    pool: PgPool,
    /// How long an alarm keeps its details after the last mail about it.
    detail_retention_hours: i32,
}

/// Default for `ALARM_DETAIL_RETENTION_HOURS`.
pub const DEFAULT_ALARM_DETAIL_RETENTION_HOURS: i32 = 3;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlarmIngestPayload {
    pub alarm_message_id: String,
    pub incident_number: String,
    pub keyword: Option<String>,
    pub description: Option<String>,
    pub target_street: Option<String>,
    pub target_segment: Option<String>,
    pub target_locality: Option<String>,
    pub target_municipality: Option<String>,
    pub target_region: Option<String>,
    pub target_object: Option<String>,
    pub target_object_type: Option<String>,
    pub longitude: Option<f64>,
    pub latitude: Option<f64>,
    pub transport_street: Option<String>,
    pub transport_locality: Option<String>,
    pub transport_city: Option<String>,
    pub patient_last_name: Option<String>,
    pub patient_first_name: Option<String>,
    pub patient_gender: Option<String>,
    pub patient_age: Option<i32>,
    pub resource_called: Option<String>,
    pub resources: Option<Vec<AlarmResourceEntry>>,
    pub alarm_datetime: Option<DateTime<Utc>>,
    pub roster_id: Option<uuid::Uuid>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlarmListItem {
    pub id: uuid::Uuid,
    pub alarm_message_id: String,
    pub incident_number: String,
    pub keyword: Option<String>,
    pub description: Option<String>,
    pub target_street: Option<String>,
    pub target_segment: Option<String>,
    pub target_locality: Option<String>,
    pub target_municipality: Option<String>,
    pub target_region: Option<String>,
    pub target_object: Option<String>,
    pub target_object_type: Option<String>,
    pub longitude: Option<f64>,
    pub latitude: Option<f64>,
    pub transport_street: Option<String>,
    pub transport_locality: Option<String>,
    pub transport_city: Option<String>,
    pub patient_last_name: Option<String>,
    pub patient_first_name: Option<String>,
    pub patient_gender: Option<String>,
    pub patient_age: Option<i32>,
    pub resource_called: Option<String>,
    pub resources: Option<Vec<AlarmResourceEntry>>,
    pub alarm_datetime: Option<DateTime<Utc>>,
    pub roster_id: Option<uuid::Uuid>,
    pub created_at: DateTime<Utc>,
    /// Whether the caller may open the detail page: `alarms:view_details`, or a "coming" /
    /// "coming later" answer in the alarm's current response round.
    pub can_view_details: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InterventionStatsPeriod {
    Today,
    Week,
    Month,
}

impl InterventionStatsPeriod {
    pub fn parse(raw: &str) -> crate::error::AppResult<Self> {
        match raw.trim().to_lowercase().as_str() {
            "today" => Ok(Self::Today),
            "week" => Ok(Self::Week),
            "month" => Ok(Self::Month),
            _ => Err(crate::error::AppError::Validation(
                "Invalid period; use 'today', 'week', or 'month'".into(),
            )),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InterventionStats {
    pub today: u64,
    pub this_week: u64,
    pub this_month: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InterventionStatsByUnitItem {
    pub unit_id: uuid::Uuid,
    pub unit_name: String,
    pub entity_name: Option<String>,
    pub count: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InterventionStatsByUnitResponse {
    pub period: InterventionStatsPeriod,
    pub total: u64,
    pub units: Vec<InterventionStatsByUnitItem>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LastInterventionSummary {
    pub id: uuid::Uuid,
    pub incident_number: String,
    pub keyword: Option<String>,
    pub description: Option<String>,
    pub target_street: Option<String>,
    pub target_locality: Option<String>,
    pub target_municipality: Option<String>,
    pub target_region: Option<String>,
    pub target_object: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub alarm_datetime: Option<DateTime<Utc>>,
    pub roster_id: Option<uuid::Uuid>,
    /// Fallback for an alarm without a parsed time; not part of the API.
    #[serde(skip)]
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AlarmIngestResult {
    pub alarm_id: uuid::Uuid,
    pub inserted: bool,
    /// An existing alarm with the same incident number and alarm word was updated.
    pub updated: bool,
    pub roster_id: Option<uuid::Uuid>,
    pub alarm_datetime: Option<DateTime<Utc>>,
    pub incident_number: String,
    pub keyword: Option<String>,
    pub resource_called: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentInterventionItem {
    pub id: uuid::Uuid,
    pub incident_number: String,
    pub keyword: Option<String>,
    pub resource_called: Option<String>,
    pub alarm_datetime: Option<DateTime<Utc>>,
    /// Same rule as [`AlarmListItem::can_view_details`].
    pub can_view_details: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlarmDetail {
    pub id: uuid::Uuid,
    pub incident_number: String,
    pub keyword: Option<String>,
    pub description: Option<String>,
    pub target_street: Option<String>,
    pub target_segment: Option<String>,
    pub target_locality: Option<String>,
    pub target_municipality: Option<String>,
    pub target_region: Option<String>,
    pub target_object: Option<String>,
    pub target_object_type: Option<String>,
    pub longitude: Option<f64>,
    pub latitude: Option<f64>,
    pub transport_street: Option<String>,
    pub transport_locality: Option<String>,
    pub transport_city: Option<String>,
    pub resource_called: Option<String>,
    pub resources: Option<Vec<AlarmResourceEntry>>,
    pub alarm_datetime: Option<DateTime<Utc>>,
    pub roster_id: Option<uuid::Uuid>,
    pub created_at: DateTime<Utc>,
    /// The retention period has run out (or the details were already scrubbed): patient, street,
    /// coordinates, description, object, transport and region are gone or about to go. Clients
    /// use it to say so instead of showing an unexplained gap.
    pub details_expired: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlarmResourceEntry {
    pub resource: String,
    pub status: String,
}

#[derive(sqlx::FromRow)]
struct AlarmGeocodeRow {
    latitude: Option<f64>,
    longitude: Option<f64>,
    target_street: Option<String>,
    target_locality: Option<String>,
    target_municipality: Option<String>,
    geocode_attempted_at: Option<DateTime<Utc>>,
    details_expire_at: Option<DateTime<Utc>>,
}

/// Incident numbers made up by `parse_alarm_mail` when the mail has no "Einsatznummer".
fn is_synthetic_incident_number(incident_number: &str) -> bool {
    incident_number.starts_with("mail:") || incident_number.starts_with("mail-subject:")
}

fn non_blank(value: &Option<String>) -> Option<&str> {
    value.as_deref().map(str::trim).filter(|v| !v.is_empty())
}

/// Build the free-form address string handed to the geocoder.
/// Kept in one place so the backend is the single definition of the query shape.
pub fn build_geocode_query(
    street: Option<&str>,
    locality: Option<&str>,
    municipality: Option<&str>,
) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for value in [street, locality, municipality].into_iter().flatten() {
        let value = value.trim();
        if !value.is_empty() {
            parts.push(value);
        }
    }
    if parts.is_empty() {
        return None;
    }
    parts.push("Luxembourg");
    Some(parts.join(", "))
}

impl AlarmService {
    pub fn new(pool: PgPool) -> Self {
        Self {
            pool,
            detail_retention_hours: DEFAULT_ALARM_DETAIL_RETENTION_HOURS,
        }
    }

    pub fn with_detail_retention_hours(mut self, hours: i32) -> Self {
        self.detail_retention_hours = hours;
        self
    }

    pub async fn ingest_payload(
        &self,
        mut payload: AlarmIngestPayload,
    ) -> AppResult<AlarmIngestResult> {
        // An alarm without a time sorts last and escapes the kiosk and the PII cleanup, so the
        // ingest time stands in when neither the mail nor the caller supplied one.
        payload.alarm_datetime.get_or_insert_with(Utc::now);

        // A follow-up mail for the same incident with the same alarm word updates the
        // existing alarm in place: its vehicle is added to the called units, other fields
        // overwrite. A changed alarm word is a new intervention.
        match self.update_matching_alarm(&payload).await? {
            FollowUpOutcome::NoMatch => {}
            FollowUpOutcome::AlreadyApplied(alarm_id) => {
                tracing::info!(
                    alarm_id = %alarm_id,
                    alarm_message_id = %payload.alarm_message_id,
                    "Follow-up alarm mail was already applied; ignoring re-delivery"
                );
                return Ok(AlarmIngestResult {
                    alarm_id,
                    inserted: false,
                    updated: false,
                    roster_id: None,
                    alarm_datetime: payload.alarm_datetime,
                    incident_number: payload.incident_number,
                    keyword: payload.keyword,
                    resource_called: payload.resource_called,
                });
            }
            FollowUpOutcome::Updated(alarm_id) => {
                tracing::info!(
                    alarm_id = %alarm_id,
                    incident_number = %payload.incident_number,
                    keyword = ?payload.keyword,
                    "Follow-up alarm mail updated existing alarm"
                );
                // The update is already stored and must still be reported (audit, backup rules); a
                // failing roster lookup only loses the backup evaluation.
                let roster_id = self
                    .ensure_called_roster(alarm_id, &payload)
                    .await
                    .unwrap_or_else(|e| {
                        tracing::error!(
                            alarm_id = %alarm_id,
                            "Failed to resolve the called shift for a follow-up mail: {}",
                            e
                        );
                        None
                    });
                return Ok(AlarmIngestResult {
                    alarm_id,
                    inserted: false,
                    updated: true,
                    roster_id,
                    alarm_datetime: payload.alarm_datetime,
                    incident_number: payload.incident_number,
                    keyword: payload.keyword,
                    resource_called: payload.resource_called,
                });
            }
        }

        if payload.roster_id.is_none() {
            payload.roster_id = self.resolve_called_roster_id(&payload).await?;
        }

        // Security: never update on conflict. alarm_message_id comes from the email
        // Message-Id header, which a sender controls — a forged duplicate must not be
        // able to overwrite an existing incident. Re-deliveries (archive replay) are
        // treated as idempotent no-ops.
        let inserted_id: Option<uuid::Uuid> = sqlx::query_scalar(
            r#"
            INSERT INTO alarms (
                alarm_message_id, incident_number, keyword, description, target_street, target_segment,
                target_locality, target_municipality, target_region, target_object, target_object_type,
                longitude, latitude, transport_street, transport_locality, transport_city,
                patient_last_name, patient_first_name, patient_gender, patient_age, resource_called, resources,
                alarm_datetime, roster_id, details_expire_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, $21, $22, $23, $24,
                    NOW() + make_interval(hours => $25))
            ON CONFLICT (alarm_message_id) DO NOTHING
            RETURNING id
            "#,
        )
        .bind(&payload.alarm_message_id)
        .bind(&payload.incident_number)
        .bind(&payload.keyword)
        .bind(&payload.description)
        .bind(&payload.target_street)
        .bind(&payload.target_segment)
        .bind(&payload.target_locality)
        .bind(&payload.target_municipality)
        .bind(&payload.target_region)
        .bind(&payload.target_object)
        .bind(&payload.target_object_type)
        .bind(payload.longitude)
        .bind(payload.latitude)
        .bind(&payload.transport_street)
        .bind(&payload.transport_locality)
        .bind(&payload.transport_city)
        .bind(&payload.patient_last_name)
        .bind(&payload.patient_first_name)
        .bind(&payload.patient_gender)
        .bind(payload.patient_age)
        .bind(&payload.resource_called)
        .bind(payload.resources.as_ref().map(|v| Json(v.clone())))
        .bind(payload.alarm_datetime)
        .bind(payload.roster_id)
        .bind(self.detail_retention_hours)
        .fetch_optional(&self.pool)
        .await?;

        let (alarm_id, inserted) = match inserted_id {
            Some(id) => (id, true),
            None => {
                let existing_id: uuid::Uuid =
                    sqlx::query_scalar("SELECT id FROM alarms WHERE alarm_message_id = $1")
                        .bind(&payload.alarm_message_id)
                        .fetch_one(&self.pool)
                        .await?;
                tracing::info!(
                    incident_number = %payload.incident_number,
                    alarm_message_id = %payload.alarm_message_id,
                    "Duplicate alarm message id; keeping existing record unchanged"
                );
                (existing_id, false)
            }
        };

        if inserted {
            tracing::info!(
                incident_number = %payload.incident_number,
                resource_called = ?payload.resource_called,
                "New alarm ingested"
            );
        }

        Ok(AlarmIngestResult {
            alarm_id,
            inserted,
            updated: false,
            roster_id: payload.roster_id,
            alarm_datetime: payload.alarm_datetime,
            incident_number: payload.incident_number,
            keyword: payload.keyword.clone(),
            resource_called: payload.resource_called.clone(),
        })
    }

    /// Apply a follow-up alarm mail to the alarm it belongs to, if there is one.
    ///
    /// Matches on incident number and alarm word (trimmed, case-insensitive) among
    /// alarms created in the last 24h. The cleanup may already have scrubbed the alarm's
    /// details by then: the follow-up fills them in again and they expire
    /// `detail_retention_hours` after it, like those of a new alarm. Synthetic
    /// incident numbers (no "Einsatznummer" in the mail) never match. A re-delivery
    /// of the original alarm mail is left to the Message-Id dedup on insert; a
    /// re-delivered follow-up is caught by its Message-Id in `alarm_follow_up_mails`,
    /// recorded in the same transaction as the update.
    ///
    /// Fields only overwrite when the follow-up mail carries a value, so a sparse
    /// mail cannot blank the alarm. If the address changes without new coordinates,
    /// the coordinates are cleared so the alarm is geocoded again. `resource_called`
    /// is the exception: CGDIS sends one mail per alarmed distribution list, so the
    /// follow-up's vehicle is added to the list (see `merge_resource_called`).
    async fn update_matching_alarm(
        &self,
        payload: &AlarmIngestPayload,
    ) -> AppResult<FollowUpOutcome> {
        let keyword = payload
            .keyword
            .as_deref()
            .map(str::trim)
            .filter(|k| !k.is_empty());
        let Some(keyword) = keyword else {
            return Ok(FollowUpOutcome::NoMatch);
        };
        if is_synthetic_incident_number(&payload.incident_number) {
            return Ok(FollowUpOutcome::NoMatch);
        }

        // Checked before the 24h match, so a follow-up replayed after the window is still
        // recognised and not ingested as a new alarm.
        let applied_to: Option<uuid::Uuid> =
            sqlx::query_scalar("SELECT alarm_id FROM alarm_follow_up_mails WHERE message_id = $1")
                .bind(&payload.alarm_message_id)
                .fetch_optional(&self.pool)
                .await?;
        if let Some(alarm_id) = applied_to {
            return Ok(FollowUpOutcome::AlreadyApplied(alarm_id));
        }

        let already_ingested: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM alarms WHERE alarm_message_id = $1)")
                .bind(&payload.alarm_message_id)
                .fetch_one(&self.pool)
                .await?;
        if already_ingested {
            return Ok(FollowUpOutcome::NoMatch);
        }

        let mut tx = self.pool.begin().await?;
        let target: Option<(uuid::Uuid, Option<String>)> = sqlx::query_as(
            r#"
            SELECT id, resource_called FROM alarms
            WHERE incident_number = $1
              AND LOWER(TRIM(keyword)) = LOWER($2)
              AND created_at > NOW() - INTERVAL '24 hours'
            ORDER BY created_at DESC
            LIMIT 1
            FOR UPDATE
            "#,
        )
        .bind(&payload.incident_number)
        .bind(keyword)
        .fetch_optional(&mut *tx)
        .await?;
        let Some((target_id, existing_resource_called)) = target else {
            return Ok(FollowUpOutcome::NoMatch);
        };
        // CGDIS sends one mail per alarmed distribution list, each naming its own vehicle, so
        // the called units accumulate instead of the last mail's unit replacing the others.
        let resource_called = merge_resource_called(
            existing_resource_called.as_deref(),
            non_blank(&payload.resource_called),
        );

        let alarm_id: uuid::Uuid = sqlx::query_scalar(
            r#"
            UPDATE alarms a SET
                description = COALESCE($2, a.description),
                target_street = COALESCE($3, a.target_street),
                target_segment = COALESCE($4, a.target_segment),
                target_locality = COALESCE($5, a.target_locality),
                target_municipality = COALESCE($6, a.target_municipality),
                target_region = COALESCE($7, a.target_region),
                target_object = COALESCE($8, a.target_object),
                target_object_type = COALESCE($9, a.target_object_type),
                longitude = CASE
                    WHEN $10::DOUBLE PRECISION IS NOT NULL AND $11::DOUBLE PRECISION IS NOT NULL THEN $10
                    WHEN (COALESCE($3, a.target_street), COALESCE($5, a.target_locality), COALESCE($6, a.target_municipality))
                        IS DISTINCT FROM (a.target_street, a.target_locality, a.target_municipality) THEN NULL
                    ELSE a.longitude
                END,
                latitude = CASE
                    WHEN $10::DOUBLE PRECISION IS NOT NULL AND $11::DOUBLE PRECISION IS NOT NULL THEN $11
                    WHEN (COALESCE($3, a.target_street), COALESCE($5, a.target_locality), COALESCE($6, a.target_municipality))
                        IS DISTINCT FROM (a.target_street, a.target_locality, a.target_municipality) THEN NULL
                    ELSE a.latitude
                END,
                geocode_attempted_at = CASE
                    WHEN (COALESCE($3, a.target_street), COALESCE($5, a.target_locality), COALESCE($6, a.target_municipality))
                        IS DISTINCT FROM (a.target_street, a.target_locality, a.target_municipality) THEN NULL
                    ELSE a.geocode_attempted_at
                END,
                transport_street = COALESCE($12, a.transport_street),
                transport_locality = COALESCE($13, a.transport_locality),
                transport_city = COALESCE($14, a.transport_city),
                patient_last_name = COALESCE($15, a.patient_last_name),
                patient_first_name = COALESCE($16, a.patient_first_name),
                patient_gender = COALESCE($17, a.patient_gender),
                patient_age = COALESCE($18, a.patient_age),
                resource_called = $19,
                resources = COALESCE($20, a.resources),
                details_expire_at = NOW() + make_interval(hours => $21),
                updated_at = NOW()
            WHERE a.id = $1
            RETURNING a.id
            "#,
        )
        .bind(target_id)
        .bind(non_blank(&payload.description))
        .bind(non_blank(&payload.target_street))
        .bind(non_blank(&payload.target_segment))
        .bind(non_blank(&payload.target_locality))
        .bind(non_blank(&payload.target_municipality))
        .bind(non_blank(&payload.target_region))
        .bind(non_blank(&payload.target_object))
        .bind(non_blank(&payload.target_object_type))
        .bind(payload.longitude)
        .bind(payload.latitude)
        .bind(non_blank(&payload.transport_street))
        .bind(non_blank(&payload.transport_locality))
        .bind(non_blank(&payload.transport_city))
        .bind(non_blank(&payload.patient_last_name))
        .bind(non_blank(&payload.patient_first_name))
        .bind(non_blank(&payload.patient_gender))
        .bind(payload.patient_age)
        .bind(resource_called)
        .bind(
            payload
                .resources
                .as_ref()
                .filter(|r| !r.is_empty())
                .map(|v| Json(v.clone())),
        )
        .bind(self.detail_retention_hours)
        .fetch_one(&mut *tx)
        .await?;

        // A concurrent delivery of the same mail waits on the alarm's row lock above and then
        // conflicts here; its update is rolled back.
        let recorded: Option<String> = sqlx::query_scalar(
            r#"
            INSERT INTO alarm_follow_up_mails (message_id, alarm_id)
            VALUES ($1, $2)
            ON CONFLICT (message_id) DO NOTHING
            RETURNING message_id
            "#,
        )
        .bind(&payload.alarm_message_id)
        .bind(alarm_id)
        .fetch_optional(&mut *tx)
        .await?;
        if recorded.is_none() {
            tx.rollback().await?;
            return Ok(FollowUpOutcome::AlreadyApplied(alarm_id));
        }
        tx.commit().await?;

        Ok(FollowUpOutcome::Updated(alarm_id))
    }

    /// The called shift of an alarm after a follow-up mail was applied. An alarm that already
    /// has one keeps it; otherwise the shift is resolved from the merged `resource_called` at the
    /// stored alarm time (a follow-up may name the unit the first mail lacked) and written back.
    async fn ensure_called_roster(
        &self,
        alarm_id: uuid::Uuid,
        payload: &AlarmIngestPayload,
    ) -> AppResult<Option<uuid::Uuid>> {
        let (roster_id, resource_called, alarm_datetime): (
            Option<uuid::Uuid>,
            Option<String>,
            Option<DateTime<Utc>>,
        ) = sqlx::query_as(
            "SELECT roster_id, resource_called, alarm_datetime FROM alarms WHERE id = $1",
        )
        .bind(alarm_id)
        .fetch_one(&self.pool)
        .await?;
        if roster_id.is_some() {
            return Ok(roster_id);
        }

        let merged = AlarmIngestPayload {
            resource_called,
            alarm_datetime: alarm_datetime.or(payload.alarm_datetime),
            ..payload.clone()
        };
        let Some(resolved) = self.resolve_called_roster_id(&merged).await? else {
            return Ok(None);
        };
        sqlx::query("UPDATE alarms SET roster_id = $2 WHERE id = $1 AND roster_id IS NULL")
            .bind(alarm_id)
            .bind(resolved)
            .execute(&self.pool)
            .await?;
        tracing::info!(
            alarm_id = %alarm_id,
            roster_id = %resolved,
            "Follow-up alarm mail resolved the called shift"
        );
        Ok(Some(resolved))
    }

    /// Resolve an alarm's coordinates, geocoding the target address once if needed.
    ///
    /// Coordinates from the alarm feed win. Otherwise the address is geocoded via
    /// the backend proxy and the result is written back to the alarm row, so any
    /// later reader (including the kiosk payload) gets it without another lookup.
    /// A failed lookup records `geocode_attempted_at` so repeated polling does not
    /// hammer the upstream provider; it is retried after `retry_after_hours`.
    pub async fn ensure_coordinates(
        &self,
        geocoder: &GeocodingService,
        alarm_id: uuid::Uuid,
    ) -> AppResult<Option<(f64, f64)>> {
        let row = sqlx::query_as::<_, AlarmGeocodeRow>(
            r#"
            SELECT
                latitude,
                longitude,
                target_street,
                target_locality,
                target_municipality,
                geocode_attempted_at,
                details_expire_at
            FROM alarms
            WHERE id = $1
            "#,
        )
        .bind(alarm_id)
        .fetch_optional(&self.pool)
        .await?;

        let Some(row) = row else {
            return Ok(None);
        };

        if let (Some(lat), Some(lon)) = (row.latitude, row.longitude) {
            return Ok(Some((lat, lon)));
        }

        if !geocoder.is_enabled() {
            return Ok(None);
        }

        // Scrubbed alarms stay without coordinates: geocoding the locality that is left would
        // write a position back that the cleanup just removed.
        if row.details_expire_at.is_none_or(|at| at <= Utc::now()) {
            return Ok(None);
        }

        // Back off from addresses that already failed to resolve recently.
        if let Some(attempted_at) = row.geocode_attempted_at {
            let retry_after = chrono::Duration::hours(geocoder.retry_after_hours());
            if Utc::now() - attempted_at < retry_after {
                return Ok(None);
            }
        }

        let query = build_geocode_query(
            row.target_street.as_deref(),
            row.target_locality.as_deref(),
            row.target_municipality.as_deref(),
        );

        let coords = match query {
            Some(ref q) => geocoder.geocode(q).await,
            None => None,
        };

        // Record the attempt either way, so a miss is not retried on every poll.
        sqlx::query(
            r#"
            UPDATE alarms
            SET latitude = COALESCE($2, latitude),
                longitude = COALESCE($3, longitude),
                geocode_attempted_at = NOW()
            WHERE id = $1 AND details_expire_at > NOW()
            "#,
        )
        .bind(alarm_id)
        .bind(coords.map(|(lat, _)| lat))
        .bind(coords.map(|(_, lon)| lon))
        .execute(&self.pool)
        .await?;

        Ok(coords)
    }

    pub async fn user_can_view_alarm(
        &self,
        alarm_id: uuid::Uuid,
        user_id: uuid::Uuid,
        see_all: bool,
    ) -> AppResult<bool> {
        if see_all {
            return Ok(true);
        }

        let allowed: bool = sqlx::query_scalar(
            r#"
            SELECT EXISTS (
                SELECT 1
                FROM alarms a
                JOIN roster_assignments ra ON ra.roster_shift_id = a.roster_id
                WHERE a.id = $1
                  AND ra.user_id = $2
            ) OR EXISTS (
                SELECT 1
                FROM alarm_responses r
                WHERE r.alarm_id = $1
                  AND r.user_id = $2
                  AND r.answer IN ('coming', 'coming_later')
            )
            "#,
        )
        .bind(alarm_id)
        .bind(user_id)
        .fetch_one(&self.pool)
        .await?;

        Ok(allowed)
    }

    /// Every shift the alarm called, as `(shift, unit, unit name)`: the linked `roster_id` shift
    /// first, then each unit named in `resource_called` that has a shift at the alarm time (the
    /// newest one per unit). Derived at read time, so a follow-up mail adding a unit shows up
    /// without a backfill. Response counting and the backup rules use the same selection
    /// (`AlarmResponseService::called_shifts`); visibility still uses `roster_id` alone.
    pub async fn called_shift_units(
        &self,
        alarm_id: uuid::Uuid,
    ) -> AppResult<Vec<(uuid::Uuid, uuid::Uuid, String)>> {
        let rows = sqlx::query_as::<_, (uuid::Uuid, uuid::Uuid, String)>(
            r#"
            SELECT shift_id, unit_id, unit_name
            FROM (
                SELECT DISTINCT ON (u.id)
                       rs.id AS shift_id, u.id AS unit_id, u.name AS unit_name,
                       (rs.id = a.roster_id) AS is_primary
                FROM alarms a
                JOIN roster_shifts rs ON rs.id = a.roster_id
                   OR (rs.start_at <= COALESCE(a.alarm_datetime, a.created_at)
                       AND rs.end_at >= COALESCE(a.alarm_datetime, a.created_at))
                JOIN units u ON u.id = rs.unit_id
                WHERE a.id = $1
                  AND (rs.id = a.roster_id
                       OR upper(u.name) = ANY(alarm_resource_units(a.resource_called)))
                ORDER BY u.id, (rs.id IS NOT DISTINCT FROM a.roster_id) DESC, rs.start_at DESC
            ) called
            ORDER BY is_primary IS TRUE DESC, unit_name
            "#,
        )
        .bind(alarm_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows)
    }

    pub async fn get_detail(&self, alarm_id: uuid::Uuid) -> AppResult<Option<AlarmDetail>> {
        let row = sqlx::query_as::<_, AlarmListRow>(
            r#"
            SELECT
                id,
                alarm_message_id,
                incident_number,
                keyword,
                description,
                target_street,
                target_segment,
                target_locality,
                target_municipality,
                target_region,
                target_object,
                target_object_type,
                longitude,
                latitude,
                transport_street,
                transport_locality,
                transport_city,
                patient_last_name,
                patient_first_name,
                patient_gender,
                patient_age,
                resource_called,
                resources,
                alarm_datetime,
                roster_id,
                created_at,
                (details_expire_at IS NULL OR details_expire_at <= NOW()) AS details_expired
            FROM alarms
            WHERE id = $1
            "#,
        )
        .bind(alarm_id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(|row| AlarmDetail {
            id: row.id,
            incident_number: row.incident_number,
            keyword: row.keyword,
            description: row.description,
            target_street: row.target_street,
            target_segment: row.target_segment,
            target_locality: row.target_locality,
            target_municipality: row.target_municipality,
            target_region: row.target_region,
            target_object: row.target_object,
            target_object_type: row.target_object_type,
            longitude: row.longitude,
            latitude: row.latitude,
            transport_street: row.transport_street,
            transport_locality: row.transport_locality,
            transport_city: row.transport_city,
            resource_called: row.resource_called,
            resources: row.resources.map(|v| v.0),
            alarm_datetime: row.alarm_datetime,
            roster_id: row.roster_id,
            created_at: row.created_at,
            details_expired: row.details_expired,
        }))
    }

    pub async fn list_recent(
        &self,
        user_id: uuid::Uuid,
        see_all: bool,
        view_details: bool,
        hours: i64,
    ) -> AppResult<Vec<RecentInterventionItem>> {
        #[derive(sqlx::FromRow)]
        struct Row {
            id: uuid::Uuid,
            incident_number: String,
            keyword: Option<String>,
            resource_called: Option<String>,
            alarm_datetime: Option<DateTime<Utc>>,
            can_view_details: bool,
        }

        let rows = sqlx::query_as::<_, Row>(
            r#"
            SELECT
                a.id,
                a.incident_number,
                a.keyword,
                a.resource_called,
                a.alarm_datetime,
                -- same rule as handlers::alarms::can_view_alarm
                ($4 OR EXISTS (
                    SELECT 1
                    FROM alarm_responses r
                    JOIN alarm_response_round_groups rg ON rg.round_id = r.round_id
                    JOIN user_groups ug ON ug.group_id = rg.group_id AND ug.user_id = r.user_id
                    WHERE r.round_id = a.backup_round_id
                      AND r.user_id = $3
                      AND r.answer IN ('coming', 'coming_later')
                )) AS can_view_details
            FROM alarms a
            WHERE COALESCE(a.alarm_datetime, a.created_at) >= NOW() - make_interval(hours => $1::int)
              AND (
                  $2 = true
                  OR EXISTS (
                      SELECT 1
                      FROM roster_assignments ra
                      WHERE ra.roster_shift_id = a.roster_id
                        AND ra.user_id = $3
                  )
                  -- backup members who answered that they are coming
                  OR EXISTS (
                      SELECT 1
                      FROM alarm_responses r
                      WHERE r.alarm_id = a.id
                        AND r.user_id = $3
                        AND r.answer IN ('coming', 'coming_later')
                  )
              )
            ORDER BY COALESCE(a.alarm_datetime, a.created_at) DESC, a.created_at DESC
            "#,
        )
        .bind(hours as i32)
        .bind(see_all)
        .bind(user_id)
        .bind(view_details)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|row| RecentInterventionItem {
                id: row.id,
                incident_number: row.incident_number,
                keyword: row.keyword,
                resource_called: row.resource_called,
                alarm_datetime: row.alarm_datetime,
                can_view_details: row.can_view_details,
            })
            .collect())
    }

    pub async fn list_on_duty_member_ids_for_roster(
        &self,
        roster_id: uuid::Uuid,
    ) -> AppResult<Vec<uuid::Uuid>> {
        let members = sqlx::query_scalar::<_, uuid::Uuid>(
            r#"
            SELECT DISTINCT ra.user_id
            FROM roster_assignments ra
            WHERE ra.roster_shift_id = $1
              AND ra.user_id IS NOT NULL
            "#,
        )
        .bind(roster_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(members)
    }

    /// Most recent alarm linked to a unit (via roster shift or resource_called name).
    pub async fn get_last_intervention_for_unit(
        &self,
        unit_id: uuid::Uuid,
        unit_name: &str,
    ) -> AppResult<Option<LastInterventionSummary>> {
        #[derive(sqlx::FromRow)]
        struct Row {
            id: uuid::Uuid,
            incident_number: String,
            keyword: Option<String>,
            description: Option<String>,
            target_street: Option<String>,
            target_locality: Option<String>,
            target_municipality: Option<String>,
            target_region: Option<String>,
            target_object: Option<String>,
            latitude: Option<f64>,
            longitude: Option<f64>,
            alarm_datetime: Option<DateTime<Utc>>,
            roster_id: Option<uuid::Uuid>,
            created_at: DateTime<Utc>,
        }

        let row = sqlx::query_as::<_, Row>(
            r#"
            SELECT
                a.id,
                a.incident_number,
                a.keyword,
                a.description,
                a.target_street,
                a.target_locality,
                a.target_municipality,
                a.target_region,
                a.target_object,
                a.latitude,
                a.longitude,
                a.alarm_datetime,
                a.roster_id,
                a.created_at
            FROM alarms a
            LEFT JOIN roster_shifts rs ON rs.id = a.roster_id
            WHERE rs.unit_id = $1
               OR upper($2) = ANY(alarm_resource_units(a.resource_called))
            ORDER BY COALESCE(a.alarm_datetime, a.created_at) DESC, a.created_at DESC
            LIMIT 1
            "#,
        )
        .bind(unit_id)
        .bind(unit_name)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(|r| LastInterventionSummary {
            id: r.id,
            incident_number: r.incident_number,
            keyword: r.keyword,
            description: r.description,
            target_street: r.target_street,
            target_locality: r.target_locality,
            target_municipality: r.target_municipality,
            target_region: r.target_region,
            target_object: r.target_object,
            latitude: r.latitude,
            longitude: r.longitude,
            alarm_datetime: r.alarm_datetime,
            roster_id: r.roster_id,
            created_at: r.created_at,
        }))
    }

    /// Whether the unit has an intervention whose alarm time is within the last hour.
    pub async fn has_active_intervention_for_unit(
        &self,
        unit_id: uuid::Uuid,
        unit_name: &str,
    ) -> AppResult<bool> {
        let Some(intervention) = self
            .get_last_intervention_for_unit(unit_id, unit_name)
            .await?
        else {
            return Ok(false);
        };
        let alarm_dt = intervention
            .alarm_datetime
            .unwrap_or(intervention.created_at);

        let elapsed = chrono::Utc::now().signed_duration_since(alarm_dt);
        Ok(elapsed >= chrono::Duration::zero() && elapsed <= chrono::Duration::hours(1))
    }

    /// Count interventions since local midnight, Monday 00:00, and 1st of month (Europe/Luxembourg).
    pub async fn intervention_stats(&self) -> AppResult<InterventionStats> {
        let now_local = Utc::now().with_timezone(&Luxembourg);
        let today_start = intervention_period_start(InterventionStatsPeriod::Today, now_local);
        let week_start = intervention_period_start(InterventionStatsPeriod::Week, now_local);
        let month_start = intervention_period_start(InterventionStatsPeriod::Month, now_local);

        let row: (i64, i64, i64) = sqlx::query_as(
            r#"
            SELECT
                COUNT(*) FILTER (
                    WHERE COALESCE(alarm_datetime, created_at) >= $1
                ) AS today,
                COUNT(*) FILTER (
                    WHERE COALESCE(alarm_datetime, created_at) >= $2
                ) AS this_week,
                COUNT(*) FILTER (
                    WHERE COALESCE(alarm_datetime, created_at) >= $3
                ) AS this_month
            FROM alarms
            "#,
        )
        .bind(today_start)
        .bind(week_start)
        .bind(month_start)
        .fetch_one(&self.pool)
        .await?;

        Ok(InterventionStats {
            today: row.0 as u64,
            this_week: row.1 as u64,
            this_month: row.2 as u64,
        })
    }

    pub async fn intervention_stats_by_unit(
        &self,
        period: InterventionStatsPeriod,
        user_id: uuid::Uuid,
        can_view_all: bool,
    ) -> AppResult<InterventionStatsByUnitResponse> {
        let now_local = Utc::now().with_timezone(&Luxembourg);
        let since = intervention_period_start(period, now_local);

        let total: i64 = sqlx::query_scalar(
            r#"
            SELECT COUNT(*)
            FROM alarms
            WHERE COALESCE(alarm_datetime, created_at) >= $1
            "#,
        )
        .bind(since)
        .fetch_one(&self.pool)
        .await?;

        #[derive(sqlx::FromRow)]
        struct UnitCountRow {
            unit_id: uuid::Uuid,
            unit_name: String,
            entity_name: Option<String>,
            count: i64,
        }

        let rows = sqlx::query_as::<_, UnitCountRow>(
            r#"
            SELECT
                u.id AS unit_id,
                u.name AS unit_name,
                e.name AS entity_name,
                COALESCE((
                    SELECT COUNT(DISTINCT a.id)
                    FROM alarms a
                    LEFT JOIN roster_shifts rs ON rs.id = a.roster_id
                    WHERE COALESCE(a.alarm_datetime, a.created_at) >= $1
                      AND (
                          rs.unit_id = u.id
                          OR upper(u.name) = ANY(alarm_resource_units(a.resource_called))
                      )
                ), 0) AS count
            FROM units u
            LEFT JOIN entities e ON e.id = u.entity_id
            WHERE ($2 OR u.entity_id IN (
                SELECT entity_id FROM user_entities WHERE user_id = $3
            ))
            ORDER BY count DESC, e.name NULLS LAST, u.name
            "#,
        )
        .bind(since)
        .bind(can_view_all)
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(InterventionStatsByUnitResponse {
            period,
            total: total as u64,
            units: rows
                .into_iter()
                .map(|row| InterventionStatsByUnitItem {
                    unit_id: row.unit_id,
                    unit_name: row.unit_name,
                    entity_name: row.entity_name,
                    count: row.count as u64,
                })
                .collect(),
        })
    }

    pub async fn search(
        &self,
        q: Option<&str>,
        limit: u32,
        offset: u32,
        user_id: uuid::Uuid,
        see_all: bool,
        view_details: bool,
    ) -> AppResult<(Vec<AlarmListItem>, u64)> {
        let q = q.map(str::trim).filter(|s| !s.is_empty());

        let rows = sqlx::query_as::<_, AlarmListRow>(
            r#"
            SELECT
                a.id,
                a.alarm_message_id,
                a.incident_number,
                a.keyword,
                a.description,
                a.target_street,
                a.target_segment,
                a.target_locality,
                a.target_municipality,
                a.target_region,
                a.target_object,
                a.target_object_type,
                a.longitude,
                a.latitude,
                a.transport_street,
                a.transport_locality,
                a.transport_city,
                a.patient_last_name,
                a.patient_first_name,
                a.patient_gender,
                a.patient_age,
                a.resource_called,
                a.resources,
                a.alarm_datetime,
                a.roster_id,
                a.created_at,
                -- same rule as handlers::alarms::can_view_alarm
                ($6 OR EXISTS (
                    SELECT 1
                    FROM alarm_responses r
                    JOIN alarm_response_round_groups rg ON rg.round_id = r.round_id
                    JOIN user_groups ug ON ug.group_id = rg.group_id AND ug.user_id = r.user_id
                    WHERE r.round_id = a.backup_round_id
                      AND r.user_id = $5
                      AND r.answer IN ('coming', 'coming_later')
                )) AS can_view_details
            FROM alarms a
            -- Sensitive columns only match for callers with `alarms:view_details`; otherwise
            -- a hit count would confirm a patient name or address the caller may not read.
            WHERE (
                $1::text IS NULL
                OR position(lower($1) in lower(a.incident_number)) > 0
                OR position(lower($1) in lower(COALESCE(a.keyword, ''))) > 0
                OR ($6 AND position(lower($1) in lower(COALESCE(a.description, ''))) > 0)
                OR ($6 AND position(lower($1) in lower(COALESCE(a.target_street, ''))) > 0)
                OR ($6 AND position(lower($1) in lower(COALESCE(a.target_segment, ''))) > 0)
                OR position(lower($1) in lower(COALESCE(a.target_locality, ''))) > 0
                OR position(lower($1) in lower(COALESCE(a.target_municipality, ''))) > 0
                OR position(lower($1) in lower(COALESCE(a.target_region, ''))) > 0
                OR ($6 AND position(lower($1) in lower(COALESCE(a.target_object, ''))) > 0)
                OR ($6 AND position(lower($1) in lower(COALESCE(a.target_object_type, ''))) > 0)
                OR ($6 AND position(lower($1) in lower(COALESCE(a.transport_street, ''))) > 0)
                OR ($6 AND position(lower($1) in lower(COALESCE(a.transport_locality, ''))) > 0)
                OR ($6 AND position(lower($1) in lower(COALESCE(a.transport_city, ''))) > 0)
                OR ($6 AND position(lower($1) in lower(COALESCE(a.patient_last_name, ''))) > 0)
                OR ($6 AND position(lower($1) in lower(COALESCE(a.patient_first_name, ''))) > 0)
                OR ($6 AND position(lower($1) in lower(COALESCE(a.patient_gender, ''))) > 0)
                OR ($6 AND position(lower($1) in lower(COALESCE(a.patient_age::text, ''))) > 0)
                OR position(lower($1) in lower(COALESCE(a.resource_called, ''))) > 0
                OR position(lower($1) in lower(COALESCE(a.resources::text, ''))) > 0
                OR position(
                    lower($1) in lower(COALESCE(
                        to_char(a.alarm_datetime AT TIME ZONE 'Europe/Luxembourg', 'DD.MM.YYYY HH24:MI:SS'),
                        ''
                    ))
                ) > 0
            )
            AND (
                $4 = true
                OR EXISTS (
                    SELECT 1
                    FROM roster_assignments ra
                    WHERE ra.roster_shift_id = a.roster_id
                      AND ra.user_id = $5
                )
                -- backup members who answered that they are coming
                OR EXISTS (
                    SELECT 1
                    FROM alarm_responses r
                    WHERE r.alarm_id = a.id
                      AND r.user_id = $5
                      AND r.answer IN ('coming', 'coming_later')
                )
            )
            ORDER BY COALESCE(a.alarm_datetime, a.created_at) DESC, a.created_at DESC
            LIMIT $2 OFFSET $3
            "#,
        )
        .bind(q)
        .bind(limit as i64)
        .bind(offset as i64)
        .bind(see_all)
        .bind(user_id)
        .bind(view_details)
        .fetch_all(&self.pool)
        .await?;

        let total: i64 = sqlx::query_scalar(
            r#"
            SELECT COUNT(*)
            FROM alarms a
            WHERE (
                $1::text IS NULL
                OR position(lower($1) in lower(a.incident_number)) > 0
                OR position(lower($1) in lower(COALESCE(a.keyword, ''))) > 0
                OR ($4 AND position(lower($1) in lower(COALESCE(a.description, ''))) > 0)
                OR ($4 AND position(lower($1) in lower(COALESCE(a.target_street, ''))) > 0)
                OR ($4 AND position(lower($1) in lower(COALESCE(a.target_segment, ''))) > 0)
                OR position(lower($1) in lower(COALESCE(a.target_locality, ''))) > 0
                OR position(lower($1) in lower(COALESCE(a.target_municipality, ''))) > 0
                OR position(lower($1) in lower(COALESCE(a.target_region, ''))) > 0
                OR ($4 AND position(lower($1) in lower(COALESCE(a.target_object, ''))) > 0)
                OR ($4 AND position(lower($1) in lower(COALESCE(a.target_object_type, ''))) > 0)
                OR ($4 AND position(lower($1) in lower(COALESCE(a.transport_street, ''))) > 0)
                OR ($4 AND position(lower($1) in lower(COALESCE(a.transport_locality, ''))) > 0)
                OR ($4 AND position(lower($1) in lower(COALESCE(a.transport_city, ''))) > 0)
                OR ($4 AND position(lower($1) in lower(COALESCE(a.patient_last_name, ''))) > 0)
                OR ($4 AND position(lower($1) in lower(COALESCE(a.patient_first_name, ''))) > 0)
                OR ($4 AND position(lower($1) in lower(COALESCE(a.patient_gender, ''))) > 0)
                OR ($4 AND position(lower($1) in lower(COALESCE(a.patient_age::text, ''))) > 0)
                OR position(lower($1) in lower(COALESCE(a.resource_called, ''))) > 0
                OR position(lower($1) in lower(COALESCE(a.resources::text, ''))) > 0
                OR position(
                    lower($1) in lower(COALESCE(
                        to_char(a.alarm_datetime AT TIME ZONE 'Europe/Luxembourg', 'DD.MM.YYYY HH24:MI:SS'),
                        ''
                    ))
                ) > 0
            )
            AND (
                $2 = true
                OR EXISTS (
                    SELECT 1
                    FROM roster_assignments ra
                    WHERE ra.roster_shift_id = a.roster_id
                      AND ra.user_id = $3
                )
                -- backup members who answered that they are coming
                OR EXISTS (
                    SELECT 1
                    FROM alarm_responses r
                    WHERE r.alarm_id = a.id
                      AND r.user_id = $3
                      AND r.answer IN ('coming', 'coming_later')
                )
            )
            "#,
        )
        .bind(q)
        .bind(see_all)
        .bind(user_id)
        .bind(view_details)
        .fetch_one(&self.pool)
        .await?;

        let alarms = rows
            .into_iter()
            .map(|row| {
                // Without detail access the row carries only what the list shows.
                let details = row.can_view_details;
                AlarmListItem {
                    id: row.id,
                    alarm_message_id: row.alarm_message_id,
                    incident_number: row.incident_number,
                    keyword: row.keyword,
                    description: row.description.filter(|_| details),
                    target_street: row.target_street.filter(|_| details),
                    target_segment: row.target_segment.filter(|_| details),
                    target_locality: row.target_locality,
                    target_municipality: row.target_municipality,
                    target_region: row.target_region,
                    target_object: row.target_object.filter(|_| details),
                    target_object_type: row.target_object_type.filter(|_| details),
                    longitude: row.longitude.filter(|_| details),
                    latitude: row.latitude.filter(|_| details),
                    transport_street: row.transport_street.filter(|_| details),
                    transport_locality: row.transport_locality.filter(|_| details),
                    transport_city: row.transport_city.filter(|_| details),
                    patient_last_name: row.patient_last_name.filter(|_| details),
                    patient_first_name: row.patient_first_name.filter(|_| details),
                    patient_gender: row.patient_gender.filter(|_| details),
                    patient_age: row.patient_age.filter(|_| details),
                    resource_called: row.resource_called,
                    resources: row.resources.map(|v| v.0),
                    alarm_datetime: row.alarm_datetime,
                    roster_id: row.roster_id,
                    created_at: row.created_at,
                    can_view_details: row.can_view_details,
                }
            })
            .collect();

        Ok((alarms, total as u64))
    }

    /// Scrub the details of every alarm whose `details_expire_at` has passed. Kept for
    /// statistics: incident number, time, keyword, locality, municipality, called vehicles,
    /// the called shift and the responses. `details_expire_at` is server-set, so nothing in
    /// an alarm mail can postpone this.
    pub async fn scrub_expired_details(&self) -> AppResult<u64> {
        let result = sqlx::query(
            r#"
            UPDATE alarms
            SET
                description = NULL,
                target_street = NULL,
                target_segment = NULL,
                target_region = NULL,
                target_object = NULL,
                target_object_type = NULL,
                longitude = NULL,
                latitude = NULL,
                geocode_attempted_at = NULL,
                transport_street = NULL,
                transport_locality = NULL,
                transport_city = NULL,
                patient_last_name = NULL,
                patient_first_name = NULL,
                patient_gender = NULL,
                patient_age = NULL,
                details_expire_at = NULL,
                updated_at = NOW()
            WHERE details_expire_at <= NOW()
            "#,
        )
        .execute(&self.pool)
        .await?;

        Ok(result.rows_affected())
    }

    pub fn parse_alarm_mail(
        raw: &[u8],
        subject_filter: &str,
        sender_filter: Option<&str>,
        max_raw_bytes: usize,
    ) -> Option<AlarmIngestPayload> {
        if raw.len() > max_raw_bytes {
            tracing::warn!(
                "Skipping alarm email: raw size {} exceeds {} byte cap",
                raw.len(),
                max_raw_bytes
            );
            return None;
        }

        let parsed = MessageParser::default().parse(raw)?;
        let subject = parsed.subject()?.to_string();
        if !subject
            .to_lowercase()
            .contains(&subject_filter.trim().to_lowercase())
        {
            return None;
        }

        let sender = parsed
            .from()
            .and_then(|address| {
                address
                    .first()
                    .and_then(|entry| entry.address().map(ToString::to_string))
            })
            .or_else(|| parsed.return_address().map(ToString::to_string));

        if let Some(sender_filter) = sender_filter {
            let sender_value = sender.as_deref().unwrap_or_default().to_lowercase();
            if sender_value != sender_filter.to_lowercase() {
                return None;
            }
        }

        let mut lines: Vec<String> = Vec::new();
        for idx in 0..parsed.html_body_count() {
            if let Some(body) = parsed.body_html(idx) {
                lines.extend(html_to_lines(&body));
            }
        }
        for idx in 0..parsed.text_body_count() {
            if let Some(body) = parsed.body_text(idx) {
                lines.extend(
                    body.lines()
                        .map(clean_line)
                        .filter(|line| !line.is_empty())
                        .collect::<Vec<_>>(),
                );
            }
        }
        if lines.is_empty() {
            if let Some(preview) = parsed.body_preview(MAX_ALARM_BODY_PREVIEW) {
                lines.extend(html_to_lines(&preview));
            }
        }

        let fields = extract_alarm_fields(&lines);

        let incident_number = fields
            .incident_number
            .filter(|v| !v.trim().is_empty())
            .or_else(|| parsed.message_id().map(|v| format!("mail:{v}")))
            .unwrap_or_else(|| format!("mail-subject:{subject}"));

        let alarm_message_id = parsed
            .message_id()
            .map(ToString::to_string)
            .or_else(|| parsed.header_raw("Message-Id").map(ToString::to_string))
            .unwrap_or_else(|| format!("fallback-{incident_number}"));

        let payload = AlarmIngestPayload {
            alarm_message_id,
            incident_number,
            keyword: fields.keyword,
            description: fields.description,
            target_street: fields.target_street,
            target_segment: fields.target_segment,
            target_locality: fields.target_locality,
            target_municipality: fields.target_municipality,
            target_region: fields.target_region,
            target_object: fields.target_object,
            target_object_type: fields.target_object_type,
            longitude: fields.longitude,
            latitude: fields.latitude,
            transport_street: fields.transport_street,
            transport_locality: fields.transport_locality,
            transport_city: fields.transport_city,
            patient_last_name: fields.patient_last_name,
            patient_first_name: fields.patient_first_name,
            patient_gender: fields.patient_gender,
            patient_age: fields.patient_age,
            resource_called: fields.resource_called,
            resources: fields.resources,
            alarm_datetime: parse_alarm_datetime(
                fields.alarm_datetime_raw.as_deref(),
                parsed.date().and_then(mail_date_to_fixed),
            ),
            roster_id: None,
        };

        Some(payload)
    }
}

fn intervention_period_start(
    period: InterventionStatsPeriod,
    now_local: chrono::DateTime<chrono_tz::Tz>,
) -> DateTime<Utc> {
    let local_date = now_local.date_naive();
    let start_local = match period {
        InterventionStatsPeriod::Today => {
            local_date.and_hms_opt(0, 0, 0).expect("midnight is valid")
        }
        InterventionStatsPeriod::Week => {
            let days_from_monday = now_local.weekday().num_days_from_monday();
            (local_date - chrono::Duration::days(i64::from(days_from_monday)))
                .and_hms_opt(0, 0, 0)
                .expect("midnight is valid")
        }
        InterventionStatsPeriod::Month => local_date
            .with_day(1)
            .expect("first of month is valid")
            .and_hms_opt(0, 0, 0)
            .expect("midnight is valid"),
    };
    resolve_luxembourg_earliest(start_local).with_timezone(&Utc)
}

#[derive(Debug, sqlx::FromRow)]
struct AlarmListRow {
    id: uuid::Uuid,
    alarm_message_id: String,
    incident_number: String,
    keyword: Option<String>,
    description: Option<String>,
    target_street: Option<String>,
    target_segment: Option<String>,
    target_locality: Option<String>,
    target_municipality: Option<String>,
    target_region: Option<String>,
    target_object: Option<String>,
    target_object_type: Option<String>,
    longitude: Option<f64>,
    latitude: Option<f64>,
    transport_street: Option<String>,
    transport_locality: Option<String>,
    transport_city: Option<String>,
    patient_last_name: Option<String>,
    patient_first_name: Option<String>,
    patient_gender: Option<String>,
    patient_age: Option<i32>,
    resource_called: Option<String>,
    resources: Option<Json<Vec<AlarmResourceEntry>>>,
    alarm_datetime: Option<DateTime<Utc>>,
    roster_id: Option<uuid::Uuid>,
    created_at: DateTime<Utc>,
    /// Only selected by `search`; `get_detail` leaves it out.
    #[sqlx(default)]
    can_view_details: bool,
    /// Only selected by `get_detail`.
    #[sqlx(default)]
    details_expired: bool,
}

impl AlarmService {
    async fn resolve_called_roster_id(
        &self,
        payload: &AlarmIngestPayload,
    ) -> AppResult<Option<uuid::Uuid>> {
        let candidate_resources = extract_resource_called_candidates(payload);
        if candidate_resources.is_empty() {
            return Ok(None);
        }

        let at = payload.alarm_datetime.unwrap_or_else(Utc::now);

        let roster_id = sqlx::query_scalar::<_, uuid::Uuid>(
            r#"
            SELECT rs.id
            FROM roster_shifts rs
            JOIN units u ON u.id = rs.unit_id
            WHERE rs.start_at <= $1
              AND rs.end_at >= $1
              AND upper(u.name) IN (SELECT upper(c) FROM unnest($2::text[]) AS c)
            ORDER BY rs.start_at DESC
            LIMIT 1
            "#,
        )
        .bind(at)
        .bind(&candidate_resources)
        .fetch_optional(&self.pool)
        .await?;

        if roster_id.is_none() {
            tracing::warn!(
                incident_number = %payload.incident_number,
                candidates = ?candidate_resources,
                "No active roster match found for alarm resources"
            );
        }

        Ok(roster_id)
    }
}

#[cfg(test)]
fn extract_resource_candidates(payload: &AlarmIngestPayload) -> Vec<String> {
    let mut raw_values = Vec::new();
    if let Some(resource_called) = &payload.resource_called {
        raw_values.push(resource_called.to_string());
    }
    if let Some(resources) = &payload.resources {
        for entry in resources {
            raw_values.push(entry.resource.clone());
        }
    }

    let mut candidates: Vec<String> = Vec::new();
    for value in raw_values {
        let tokenized = value
            .split(|ch: char| ch == ',' || ch == ';' || ch.is_whitespace())
            .map(str::trim)
            .filter(|part| !part.is_empty());
        for token in tokenized {
            let upper = token.to_uppercase();
            candidates.push(upper.clone());

            let mut parts = upper.split('-');
            let _prefix = parts.next();
            let remainder = parts.collect::<Vec<_>>().join("-");
            if !remainder.is_empty() {
                candidates.push(remainder.clone());
            }

            if let Some(last) = upper.rsplit('-').next() {
                if !last.is_empty() {
                    candidates.push(last.to_string());
                }
            }
        }
    }

    candidates.sort();
    candidates.dedup();
    candidates
}

fn extract_resource_called_candidates(payload: &AlarmIngestPayload) -> Vec<String> {
    match &payload.resource_called {
        Some(resource_called) => resource_called_candidates(resource_called),
        None => Vec::new(),
    }
}

/// The unit names in an alarm's `resource_called`: split on `,` / `;`, trimmed, sorted and
/// deduped. Shared by the shift lookup and the manual-vehicle backup lookup. Case is kept:
/// callers compare with `upper()` on both sides in SQL, because Rust and Postgres uppercase
/// non-ASCII letters differently (`ß` → `SS` vs `ß`). The SQL mirror, uppercased, is
/// `alarm_resource_units()` from `migrations/018_alarm_resource_units.sql`.
pub(crate) fn resource_called_candidates(resource_called: &str) -> Vec<String> {
    let mut candidates: Vec<String> = resource_called
        .split([',', ';'])
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect();

    candidates.sort();
    candidates.dedup();
    candidates
}

/// The `resource_called` of an alarm after a follow-up mail: the units of both, sorted,
/// deduped and joined with `", "`. `None` only when neither names a unit.
fn merge_resource_called(existing: Option<&str>, incoming: Option<&str>) -> Option<String> {
    let mut units: Vec<String> = [existing, incoming]
        .into_iter()
        .flatten()
        .flat_map(resource_called_candidates)
        .collect();
    units.sort();
    units.dedup();
    (!units.is_empty()).then(|| units.join(", "))
}

fn html_to_lines(html: &str) -> Vec<String> {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    let mut tag_buf = String::new();

    for ch in html.chars() {
        if in_tag {
            if ch == '>' {
                in_tag = false;
                let tag = tag_buf.trim().to_lowercase();
                if tag.starts_with("br")
                    || tag.starts_with("/tr")
                    || tag.starts_with("tr")
                    || tag.starts_with("/p")
                    || tag.starts_with("p")
                    || tag.starts_with("/div")
                    || tag.starts_with("div")
                    || tag.starts_with("/td")
                    || tag.starts_with("td")
                {
                    out.push('\n');
                }
                tag_buf.clear();
            } else {
                tag_buf.push(ch);
            }
            continue;
        }

        if ch == '<' {
            in_tag = true;
            continue;
        }
        out.push(ch);
    }

    out.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .split('\n')
        .map(clean_line)
        .filter(|line| !line.is_empty())
        .collect()
}

fn clean_line(line: &str) -> String {
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[derive(Default)]
struct ParsedAlarmFields {
    incident_number: Option<String>,
    keyword: Option<String>,
    description: Option<String>,
    target_street: Option<String>,
    target_segment: Option<String>,
    target_locality: Option<String>,
    target_municipality: Option<String>,
    target_region: Option<String>,
    target_object: Option<String>,
    target_object_type: Option<String>,
    longitude: Option<f64>,
    latitude: Option<f64>,
    transport_street: Option<String>,
    transport_locality: Option<String>,
    transport_city: Option<String>,
    patient_last_name: Option<String>,
    patient_first_name: Option<String>,
    patient_gender: Option<String>,
    patient_age: Option<i32>,
    resource_called: Option<String>,
    resources: Option<Vec<AlarmResourceEntry>>,
    alarm_datetime_raw: Option<String>,
}

fn extract_alarm_fields(lines: &[String]) -> ParsedAlarmFields {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Section {
        Root,
        Einsatzziel,
        Transportziel,
        Patient,
        Einsatzmittelliste,
        Other,
    }

    let mut result = ParsedAlarmFields::default();
    let mut pending_key: Option<&str> = None;
    let mut section = Section::Root;
    let mut einsatzmittel_lines: Vec<String> = Vec::new();

    for line in lines {
        let normalized_line = normalize_key(line);
        if normalized_line.is_empty() {
            continue;
        }

        if normalized_line == "einsatzziel" {
            section = Section::Einsatzziel;
            pending_key = None;
            continue;
        }
        if normalized_line == "transportziel" {
            section = Section::Transportziel;
            pending_key = None;
            continue;
        }
        if normalized_line == "patient" {
            section = Section::Patient;
            pending_key = None;
            continue;
        }
        if normalized_line == "einsatzmittelliste" {
            section = Section::Einsatzmittelliste;
            pending_key = None;
            continue;
        }
        if normalized_line == "einsatzende" {
            section = Section::Other;
            pending_key = None;
            continue;
        }

        if section == Section::Einsatzmittelliste {
            einsatzmittel_lines.push(line.trim().to_string());
            continue;
        }

        if let Some(key) = pending_key {
            if section == Section::Root
                && key == "einsatznummer"
                && result.incident_number.is_none()
            {
                result.incident_number = Some(line.trim().to_string());
                pending_key = None;
                continue;
            }
            if section == Section::Root
                && key == "druckdatum"
                && result.alarm_datetime_raw.is_none()
            {
                result.alarm_datetime_raw = Some(line.trim().to_string());
                pending_key = None;
                continue;
            }
            if section == Section::Root && key == "einsatzstichwort" && result.keyword.is_none() {
                result.keyword = Some(line.trim().to_string());
                pending_key = None;
                continue;
            }
            if section == Section::Root && key == "sachverhalt" && result.description.is_none() {
                result.description = Some(line.trim().to_string());
                pending_key = None;
                continue;
            }
            if section == Section::Root
                && key == "alarmierteseinsatzmittel"
                && result.resource_called.is_none()
            {
                result.resource_called = Some(line.trim().to_string());
                pending_key = None;
                continue;
            }
            if section == Section::Einsatzziel
                && key == "strassehsnr"
                && result.target_street.is_none()
            {
                result.target_street = Some(line.trim().to_string());
                pending_key = None;
                continue;
            }
            if section == Section::Einsatzziel
                && key == "segment"
                && result.target_segment.is_none()
            {
                result.target_segment = Some(line.trim().to_string());
                pending_key = None;
                continue;
            }
            if section == Section::Einsatzziel
                && (key == "plzort" || key == "ort")
                && result.target_locality.is_none()
            {
                result.target_locality = parse_locality_value(line);
                pending_key = None;
                continue;
            }
            if section == Section::Einsatzziel
                && key == "stadt"
                && result.target_municipality.is_none()
            {
                result.target_municipality = Some(line.trim().to_string());
                pending_key = None;
                continue;
            }
            if section == Section::Einsatzziel && key == "region" && result.target_region.is_none()
            {
                result.target_region = Some(line.trim().to_string());
                pending_key = None;
                continue;
            }
            if section == Section::Einsatzziel && key == "objekt" && result.target_object.is_none()
            {
                result.target_object = Some(line.trim().to_string());
                pending_key = None;
                continue;
            }
            if section == Section::Einsatzziel
                && key == "objekttyp"
                && result.target_object_type.is_none()
            {
                result.target_object_type = Some(line.trim().to_string());
                pending_key = None;
                continue;
            }
            if section == Section::Transportziel
                && key == "strassehsnr"
                && result.transport_street.is_none()
            {
                result.transport_street = Some(line.trim().to_string());
                pending_key = None;
                continue;
            }
            if section == Section::Transportziel
                && key == "plzort"
                && result.transport_locality.is_none()
            {
                result.transport_locality = Some(line.trim().to_string());
                pending_key = None;
                continue;
            }
            if section == Section::Transportziel
                && key == "stadt"
                && result.transport_city.is_none()
            {
                result.transport_city = Some(line.trim().to_string());
                pending_key = None;
                continue;
            }
            if section == Section::Patient
                && key == "nachname"
                && result.patient_last_name.is_none()
            {
                result.patient_last_name = Some(line.trim().to_string());
                pending_key = None;
                continue;
            }
            if section == Section::Patient
                && key == "vorname"
                && result.patient_first_name.is_none()
            {
                result.patient_first_name = Some(line.trim().to_string());
                pending_key = None;
                continue;
            }
            if section == Section::Patient && key == "geschlecht" && result.patient_gender.is_none()
            {
                result.patient_gender = Some(line.trim().to_string());
                pending_key = None;
                continue;
            }
            if section == Section::Patient
                && key == "patientenalter"
                && result.patient_age.is_none()
            {
                result.patient_age = parse_patient_age(line);
                pending_key = None;
                continue;
            }
        }

        if let Some((raw_key, raw_value)) = line.split_once(':') {
            let key = normalize_key(raw_key);
            let value = raw_value.trim();
            if section == Section::Root && key == "einsatznummer" {
                if !value.is_empty() {
                    result.incident_number = Some(value.to_string());
                } else {
                    pending_key = Some("einsatznummer");
                }
                continue;
            }
            if section == Section::Root && key == "druckdatum" {
                if !value.is_empty() {
                    result.alarm_datetime_raw = Some(value.to_string());
                } else {
                    pending_key = Some("druckdatum");
                }
                continue;
            }
            if section == Section::Root && key == "einsatzstichwort" {
                if !value.is_empty() {
                    result.keyword = Some(value.to_string());
                } else {
                    pending_key = Some("einsatzstichwort");
                }
                continue;
            }
            if section == Section::Root && key == "sachverhalt" {
                if !value.is_empty() {
                    result.description = Some(value.to_string());
                } else {
                    pending_key = Some("sachverhalt");
                }
                continue;
            }
            if section == Section::Root && key == "alarmierteseinsatzmittel" {
                if !value.is_empty() {
                    result.resource_called = Some(value.to_string());
                } else {
                    pending_key = Some("alarmierteseinsatzmittel");
                }
                continue;
            }
            if section == Section::Einsatzziel && (key == "strassehsnr" || key == "strasse") {
                if !value.is_empty() {
                    result.target_street = Some(value.to_string());
                } else {
                    pending_key = Some("strassehsnr");
                }
                continue;
            }
            if section == Section::Einsatzziel && key == "segment" {
                if !value.is_empty() {
                    result.target_segment = Some(value.to_string());
                } else {
                    pending_key = Some("segment");
                }
                continue;
            }
            if section == Section::Einsatzziel && (key == "plzort" || key == "ort") {
                if !value.is_empty() {
                    result.target_locality = parse_locality_value(value);
                } else {
                    pending_key = Some("plzort");
                }
                continue;
            }
            if section == Section::Einsatzziel && key == "stadt" {
                if !value.is_empty() {
                    result.target_municipality = Some(value.to_string());
                } else {
                    pending_key = Some("stadt");
                }
                continue;
            }
            if section == Section::Einsatzziel && key == "region" {
                if !value.is_empty() {
                    result.target_region = Some(value.to_string());
                } else {
                    pending_key = Some("region");
                }
                continue;
            }
            if section == Section::Einsatzziel && key == "objekt" {
                if !value.is_empty() {
                    result.target_object = Some(value.to_string());
                } else {
                    pending_key = Some("objekt");
                }
                continue;
            }
            if section == Section::Einsatzziel && key == "objekttyp" {
                if !value.is_empty() {
                    result.target_object_type = Some(value.to_string());
                } else {
                    pending_key = Some("objekttyp");
                }
                continue;
            }
            if section == Section::Einsatzziel && key == "geopositionen" {
                let (lon, lat) = extract_geoposition_parts(value);
                if result.longitude.is_none() {
                    result.longitude = lon;
                }
                if result.latitude.is_none() {
                    result.latitude = lat;
                }
                continue;
            }
            if section == Section::Transportziel && (key == "strassehsnr" || key == "strasse") {
                if !value.is_empty() {
                    result.transport_street = Some(value.to_string());
                } else {
                    pending_key = Some("strassehsnr");
                }
                continue;
            }
            if section == Section::Transportziel && key == "plzort" {
                if !value.is_empty() {
                    result.transport_locality = Some(value.to_string());
                } else {
                    pending_key = Some("plzort");
                }
                continue;
            }
            if section == Section::Transportziel && key == "stadt" {
                if !value.is_empty() {
                    result.transport_city = Some(value.to_string());
                } else {
                    pending_key = Some("stadt");
                }
                continue;
            }
            if section == Section::Patient && key == "nachname" {
                if !value.is_empty() {
                    result.patient_last_name = Some(value.to_string());
                } else {
                    pending_key = Some("nachname");
                }
                continue;
            }
            if section == Section::Patient && key == "vorname" {
                if !value.is_empty() {
                    result.patient_first_name = Some(value.to_string());
                } else {
                    pending_key = Some("vorname");
                }
                continue;
            }
            if section == Section::Patient && key == "geschlecht" {
                if !value.is_empty() {
                    result.patient_gender = Some(value.to_string());
                } else {
                    pending_key = Some("geschlecht");
                }
                continue;
            }
            if section == Section::Patient && key == "patientenalter" {
                if !value.is_empty() {
                    result.patient_age = parse_patient_age(value);
                } else {
                    pending_key = Some("patientenalter");
                }
                continue;
            }
        }

        // Some mails flatten table cells without ":" separators.
        if section == Section::Root
            && result.incident_number.is_none()
            && normalized_line.contains("einsatznummer")
        {
            if let Some((_, v)) = split_after_label(line, "einsatznummer") {
                if !v.is_empty() {
                    result.incident_number = Some(v.to_string());
                } else {
                    pending_key = Some("einsatznummer");
                }
            }
            continue;
        }
        if section == Section::Root
            && result.alarm_datetime_raw.is_none()
            && normalized_line.contains("druckdatum")
        {
            if let Some((_, v)) = split_after_label(line, "druckdatum") {
                if !v.is_empty() {
                    result.alarm_datetime_raw = Some(v.to_string());
                } else {
                    pending_key = Some("druckdatum");
                }
            }
            continue;
        }
        if section == Section::Root
            && result.keyword.is_none()
            && normalized_line.contains("einsatzstichwort")
        {
            if let Some((_, v)) = split_after_label(line, "einsatzstichwort") {
                if !v.is_empty() {
                    result.keyword = Some(v.to_string());
                } else {
                    pending_key = Some("einsatzstichwort");
                }
            }
            continue;
        }
        if section == Section::Root
            && result.description.is_none()
            && normalized_line.contains("sachverhalt")
        {
            if let Some((_, v)) = split_after_label(line, "sachverhalt") {
                if !v.is_empty() {
                    result.description = Some(v.to_string());
                } else {
                    pending_key = Some("sachverhalt");
                }
            }
            continue;
        }
        if section == Section::Root
            && result.resource_called.is_none()
            && normalized_line.contains("alarmierteseinsatzmittel")
        {
            if let Some((_, v)) = split_after_label(line, "alarmiertes einsatzmittel") {
                if !v.is_empty() {
                    result.resource_called = Some(v.to_string());
                } else {
                    pending_key = Some("alarmierteseinsatzmittel");
                }
            }
            continue;
        }
        if section == Section::Einsatzziel
            && result.target_street.is_none()
            && (normalized_line.contains("strassehsnr") || normalized_line.contains("strasse"))
        {
            if let Some((_, v)) = split_after_label_any(line, &["strasse / hs.-nr.", "strasse"]) {
                if !v.is_empty() {
                    result.target_street = Some(v.to_string());
                } else {
                    pending_key = Some("strassehsnr");
                }
            }
            continue;
        }
        if section == Section::Einsatzziel
            && result.target_segment.is_none()
            && normalized_line.contains("segment")
        {
            if let Some((_, v)) = split_after_label(line, "segment") {
                if !v.is_empty() {
                    result.target_segment = Some(v.to_string());
                } else {
                    pending_key = Some("segment");
                }
            }
            continue;
        }
        if section == Section::Einsatzziel
            && result.target_locality.is_none()
            && (normalized_line.contains("plzort") || normalized_line.contains("ort"))
        {
            if let Some((_, v)) = split_after_label_any(line, &["plz / ort", "ort"]) {
                if !v.is_empty() {
                    result.target_locality = parse_locality_value(v);
                } else {
                    pending_key = Some("plzort");
                }
            }
            continue;
        }
        if section == Section::Einsatzziel
            && result.target_municipality.is_none()
            && normalized_line.contains("stadt")
        {
            if let Some((_, v)) = split_after_label(line, "stadt") {
                if !v.is_empty() {
                    result.target_municipality = Some(v.to_string());
                } else {
                    pending_key = Some("stadt");
                }
            }
            continue;
        }
        if section == Section::Einsatzziel
            && result.target_region.is_none()
            && normalized_line.contains("region")
        {
            if let Some((_, v)) = split_after_label(line, "region") {
                if !v.is_empty() {
                    result.target_region = Some(v.to_string());
                } else {
                    pending_key = Some("region");
                }
            }
            continue;
        }
        if section == Section::Einsatzziel
            && result.target_object.is_none()
            && normalized_line.contains("objekt")
        {
            if let Some((_, v)) = split_after_label(line, "objekt") {
                if !v.is_empty() {
                    result.target_object = Some(v.to_string());
                } else {
                    pending_key = Some("objekt");
                }
            }
            continue;
        }
        if section == Section::Einsatzziel
            && result.target_object_type.is_none()
            && normalized_line.contains("objekttyp")
        {
            if let Some((_, v)) = split_after_label(line, "objekttyp") {
                if !v.is_empty() {
                    result.target_object_type = Some(v.to_string());
                } else {
                    pending_key = Some("objekttyp");
                }
            }
            continue;
        }
        if section == Section::Transportziel
            && result.transport_street.is_none()
            && (normalized_line.contains("strassehsnr") || normalized_line.contains("strasse"))
        {
            if let Some((_, v)) = split_after_label_any(line, &["strasse / hs.-nr.", "strasse"]) {
                if !v.is_empty() {
                    result.transport_street = Some(v.to_string());
                } else {
                    pending_key = Some("strassehsnr");
                }
            }
            continue;
        }
        if section == Section::Transportziel
            && result.transport_locality.is_none()
            && normalized_line.contains("plzort")
        {
            if let Some((_, v)) = split_after_label(line, "plz / ort") {
                if !v.is_empty() {
                    result.transport_locality = Some(v.to_string());
                } else {
                    pending_key = Some("plzort");
                }
            }
            continue;
        }
        if section == Section::Transportziel
            && result.transport_city.is_none()
            && normalized_line.contains("stadt")
        {
            if let Some((_, v)) = split_after_label(line, "stadt") {
                if !v.is_empty() {
                    result.transport_city = Some(v.to_string());
                } else {
                    pending_key = Some("stadt");
                }
            }
            continue;
        }
        if section == Section::Patient
            && result.patient_last_name.is_none()
            && normalized_line.contains("nachname")
        {
            if let Some((_, v)) = split_after_label(line, "nachname") {
                if !v.is_empty() {
                    result.patient_last_name = Some(v.to_string());
                } else {
                    pending_key = Some("nachname");
                }
            }
            continue;
        }
        if section == Section::Patient
            && result.patient_first_name.is_none()
            && normalized_line.contains("vorname")
        {
            if let Some((_, v)) = split_after_label(line, "vorname") {
                if !v.is_empty() {
                    result.patient_first_name = Some(v.to_string());
                } else {
                    pending_key = Some("vorname");
                }
            }
            continue;
        }
        if section == Section::Patient
            && result.patient_gender.is_none()
            && normalized_line.contains("geschlecht")
        {
            if let Some((_, v)) = split_after_label(line, "geschlecht") {
                if !v.is_empty() {
                    result.patient_gender = Some(v.to_string());
                } else {
                    pending_key = Some("geschlecht");
                }
            }
            continue;
        }
        if section == Section::Patient
            && result.patient_age.is_none()
            && normalized_line.contains("patientenalter")
        {
            if let Some((_, v)) = split_after_label(line, "patientenalter") {
                if !v.is_empty() {
                    result.patient_age = parse_patient_age(v);
                } else {
                    pending_key = Some("patientenalter");
                }
            }
            continue;
        }

        if section == Section::Einsatzziel && is_longitude_line(&normalized_line) {
            if let Some((_, v)) = split_after_label_any(
                line,
                &[
                    "geogr. länge",
                    "geogr. laenge",
                    "geogr. lÃ¤nge",
                    "geogr. l�nge",
                ],
            ) {
                if result.longitude.is_none() {
                    result.longitude = parse_geo_value(v);
                }
            } else if result.longitude.is_none() {
                // Fallback for odd encodings where label parsing fails but number is present.
                result.longitude = parse_geo_value(line);
            }
            continue;
        }
        if section == Section::Einsatzziel && is_latitude_line(&normalized_line) {
            if let Some((_, v)) = split_after_label(line, "geogr. breite") {
                if result.latitude.is_none() {
                    result.latitude = parse_geo_value(v);
                }
            } else if result.latitude.is_none() {
                result.latitude = parse_geo_value(line);
            }
            continue;
        }
    }

    let resources = parse_resource_entries(&einsatzmittel_lines);
    if !resources.is_empty() {
        result.resources = Some(resources);
    }

    result
}

fn normalize_key(input: &str) -> String {
    input
        .to_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}

fn split_after_label<'a>(line: &'a str, label: &str) -> Option<(&'a str, &'a str)> {
    let lower = line.to_lowercase();
    let pos = lower.find(label)?;
    let (_, rest) = line.split_at(pos + label.len());
    let value = rest.trim_start_matches([':', ' ', '\t']);
    Some((line, value))
}

fn split_after_label_any<'a>(line: &'a str, labels: &[&str]) -> Option<(&'a str, &'a str)> {
    for label in labels {
        if let Some(found) = split_after_label(line, label) {
            return Some(found);
        }
    }
    None
}

fn parse_geo_value(raw: &str) -> Option<f64> {
    let cleaned = raw.trim().replace(',', ".");
    let mut token = String::new();
    for ch in cleaned.chars() {
        if ch.is_ascii_digit() || ch == '.' || ch == '-' {
            token.push(ch);
        } else if !token.is_empty() {
            break;
        }
    }
    if token.is_empty() {
        return None;
    }
    token.parse::<f64>().ok()
}

fn parse_patient_age(raw: &str) -> Option<i32> {
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return None;
    }
    digits.parse::<i32>().ok()
}

fn parse_locality_value(raw: &str) -> Option<String> {
    let mut value = raw.trim();
    if value.is_empty() {
        return None;
    }

    if let Some(paren_index) = value.find('(') {
        value = value[..paren_index].trim();
    }

    let mut parts = value.split_whitespace();
    let first = parts.next();
    let remainder = parts.collect::<Vec<_>>().join(" ");

    let normalized = match first {
        Some(token) if token.chars().all(|c| c.is_ascii_digit()) && !remainder.is_empty() => {
            remainder
        }
        _ => value.to_string(),
    };

    let normalized = normalized.trim();
    if normalized.is_empty() {
        None
    } else {
        Some(normalized.to_string())
    }
}

fn parse_resource_entries(lines: &[String]) -> Vec<AlarmResourceEntry> {
    let tokens: Vec<String> = lines
        .iter()
        .map(|line| line.trim())
        .filter(|line| !line.is_empty())
        .filter(|line| {
            let normalized = normalize_key(line);
            !matches!(
                normalized.as_str(),
                "ressourcen" | "ressource" | "typ" | "alarm" | "an" | "s"
            )
        })
        .map(ToString::to_string)
        .collect();

    if tokens.len() < 3 {
        return Vec::new();
    }

    let mut resources = Vec::new();
    let mut i = 0usize;

    // Token stream from the table often looks like:
    // resource, type, status, [alarm_time], [an_time], resource, ...
    while i < tokens.len() {
        let token = tokens[i].trim();
        if !is_resource_token(token) {
            i += 1;
            continue;
        }

        let resource = token.to_string();
        i += 1;
        if i >= tokens.len() {
            break;
        }

        // Skip "Typ" column.
        i += 1;
        if i >= tokens.len() {
            break;
        }

        let status_token = tokens[i].trim();
        if !is_status_token(status_token) {
            continue;
        }
        let status = status_token.to_string();
        i += 1;

        resources.push(AlarmResourceEntry { resource, status });

        // Optional columns "Alarm" and "an" can be present as times.
        while i < tokens.len() && is_time_like_token(tokens[i].trim()) {
            i += 1;
        }
    }
    resources
}

fn is_resource_token(token: &str) -> bool {
    let t = token.trim();
    if t.is_empty() || t.contains(':') {
        return false;
    }
    // Resources are typically names like JUNGLINSTER-RTW1, ECHTERNACH-HLF21, etc.
    t.contains('-') && t.chars().any(|c| c.is_ascii_alphabetic())
}

fn is_status_token(token: &str) -> bool {
    let t = token.trim();
    !t.is_empty() && t.chars().all(|c| c.is_ascii_digit())
}

fn is_time_like_token(token: &str) -> bool {
    let t = token.trim();
    if t == "--:--" {
        return true;
    }
    let parts: Vec<&str> = t.split(':').collect();
    if parts.len() != 2 {
        return false;
    }
    parts[0].chars().all(|c| c.is_ascii_digit()) && parts[1].chars().all(|c| c.is_ascii_digit())
}

fn is_longitude_line(normalized_line: &str) -> bool {
    normalized_line.contains("geogr")
        && (normalized_line.contains("lange")
            || normalized_line.contains("laenge")
            || normalized_line.contains("lnge"))
}

fn is_latitude_line(normalized_line: &str) -> bool {
    normalized_line.contains("geogr") && normalized_line.contains("breite")
}

fn extract_geoposition_parts(raw: &str) -> (Option<f64>, Option<f64>) {
    let cleaned = raw.replace(',', ".");
    let mut values: Vec<f64> = Vec::new();
    let mut current = String::new();
    for ch in cleaned.chars() {
        if ch.is_ascii_digit() || ch == '.' || ch == '-' {
            current.push(ch);
        } else if !current.is_empty() {
            if let Ok(v) = current.parse::<f64>() {
                values.push(v);
            }
            current.clear();
        }
    }
    if !current.is_empty() {
        if let Ok(v) = current.parse::<f64>() {
            values.push(v);
        }
    }
    (values.first().copied(), values.get(1).copied())
}

/// Earliest reading of a Luxembourg wall-clock time. A time inside the spring-forward gap
/// does not exist and is moved forward by an hour instead of failing.
fn resolve_luxembourg_earliest(naive: NaiveDateTime) -> DateTime<chrono_tz::Tz> {
    Luxembourg
        .from_local_datetime(&naive)
        .earliest()
        .or_else(|| {
            Luxembourg
                .from_local_datetime(&(naive + chrono::Duration::hours(1)))
                .earliest()
        })
        .unwrap_or_else(|| Luxembourg.from_utc_datetime(&naive))
}

/// The mail `Date` header as a fixed-offset time, `None` when it is out of range.
fn mail_date_to_fixed(date: &mail_parser::DateTime) -> Option<DateTime<FixedOffset>> {
    DateTime::parse_from_rfc3339(&date.to_rfc3339()).ok()
}

/// Parses the `Druckdatum` (Luxembourg wall-clock time). The mail `Date` header resolves the
/// DST cases: it picks the reading of an ambiguous fall-back time whose offset matches, and it
/// stands in when the field is missing, garbled or falls in the spring-forward gap.
fn parse_alarm_datetime(
    value: Option<&str>,
    header_date: Option<DateTime<FixedOffset>>,
) -> Option<DateTime<Utc>> {
    let header_utc = header_date.map(|d| d.with_timezone(&Utc));
    let Some(naive) = value
        .map(str::trim)
        .filter(|raw| !raw.is_empty())
        .and_then(|raw| NaiveDateTime::parse_from_str(raw, "%d.%m.%Y %H:%M:%S").ok())
    else {
        return header_utc;
    };
    match Luxembourg.from_local_datetime(&naive) {
        LocalResult::Single(dt) => Some(dt.with_timezone(&Utc)),
        LocalResult::Ambiguous(earliest, latest) => {
            let header_offset = header_date.map(|d| d.offset().local_minus_utc());
            let chosen = if header_offset == Some(latest.offset().fix().local_minus_utc()) {
                latest
            } else {
                earliest
            };
            Some(chosen.with_timezone(&Utc))
        }
        LocalResult::None => header_utc,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        extract_resource_candidates, intervention_period_start, merge_resource_called,
        parse_alarm_datetime, AlarmIngestPayload, AlarmResourceEntry, AlarmService,
        InterventionStatsPeriod, DEFAULT_ALARM_MAIL_MAX_BYTES,
    };
    use chrono::Utc;

    /// Reads a local-only fixture (real alarm mails are not committed).
    /// Returns None when absent so the suite still runs on fresh checkouts.
    fn read_fixture(name: &str) -> Option<Vec<u8>> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tmp/depechen")
            .join(name);
        match std::fs::read(&path) {
            Ok(raw) => Some(raw),
            Err(_) => {
                eprintln!("skipping: fixture {path:?} not present");
                None
            }
        }
    }

    #[test]
    fn parses_alarm_fixture() {
        let Some(raw) = read_fixture("secur. AlarmMail.eml") else {
            return;
        };
        let parsed = AlarmService::parse_alarm_mail(
            &raw,
            "secur. AlarmMail",
            None,
            DEFAULT_ALARM_MAIL_MAX_BYTES,
        )
        .expect("alarm should parse");
        assert!(!parsed.incident_number.is_empty());
        // Druckdatum 25.10.2026 02:40:43 falls in the fall-back hour; the +0100 Date header
        // picks the second reading.
        assert_eq!(parsed.alarm_datetime, Some(utc("2026-10-25T01:40:43Z")));
    }

    fn detailed_payload(incident_number: &str) -> AlarmIngestPayload {
        AlarmIngestPayload {
            alarm_message_id: crate::test_support::unique_name("retention-test"),
            incident_number: incident_number.to_string(),
            keyword: Some("RTW Notfall".into()),
            description: Some("Sachverhalt".into()),
            target_street: Some("Rue Test 1".into()),
            target_segment: Some("Segment".into()),
            target_locality: Some("Ort".into()),
            target_municipality: Some("Gemeinde".into()),
            target_region: Some("Region".into()),
            target_object: Some("Objekt".into()),
            target_object_type: Some("Typ".into()),
            longitude: Some(6.1),
            latitude: Some(49.6),
            transport_street: Some("Klinikweg".into()),
            transport_locality: Some("Klinikort".into()),
            transport_city: Some("Klinikstadt".into()),
            patient_last_name: Some("Muster".into()),
            patient_first_name: Some("Max".into()),
            patient_gender: Some("M".into()),
            patient_age: Some(70),
            resource_called: Some("ZZ-RETENTION-RTW1".into()),
            resources: None,
            alarm_datetime: Some(Utc::now()),
            roster_id: None,
        }
    }

    /// Number of detail columns that still hold a value, and what is kept for statistics.
    async fn detail_state(
        pool: &sqlx::PgPool,
        alarm_id: uuid::Uuid,
    ) -> (i32, bool, Option<String>, Option<String>, Option<String>) {
        sqlx::query_as(
            "SELECT num_nonnulls(description, target_street, target_segment, target_region, \
             target_object, target_object_type, longitude, latitude, geocode_attempted_at, \
             transport_street, transport_locality, transport_city, patient_last_name, \
             patient_first_name, patient_gender, patient_age), \
             details_expire_at IS NOT NULL, keyword, target_locality, target_municipality \
             FROM alarms WHERE id = $1",
        )
        .bind(alarm_id)
        .fetch_one(pool)
        .await
        .unwrap()
    }

    async fn expire_details(pool: &sqlx::PgPool, alarm_id: uuid::Uuid) {
        sqlx::query(
            "UPDATE alarms SET details_expire_at = NOW() - INTERVAL '1 minute' WHERE id = $1",
        )
        .bind(alarm_id)
        .execute(pool)
        .await
        .unwrap();
    }

    /// Details go three hours after the alarm; a follow-up mail fills them in again and they
    /// go three hours after that. Keyword, locality, municipality and vehicles stay.
    #[tokio::test]
    async fn details_are_scrubbed_on_expiry_and_refilled_by_a_follow_up() {
        let Some(pool) = crate::test_support::pool().await else {
            return;
        };
        let service = AlarmService::new(pool.clone());
        let incident_number = crate::test_support::unique_name("RET");
        let first = detailed_payload(&incident_number);
        let follow_up = detailed_payload(&incident_number);
        let follow_up_id = follow_up.alarm_message_id.clone();

        let ingested = service.ingest_payload(first).await.expect("ingest");
        assert!(ingested.inserted);
        let alarm_id = ingested.alarm_id;
        let expires_in: f64 = sqlx::query_scalar(
            "SELECT EXTRACT(EPOCH FROM details_expire_at - NOW())::float8 FROM alarms WHERE id = $1",
        )
        .bind(alarm_id)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert!((expires_in - 3.0 * 3600.0).abs() < 60.0, "{expires_in}");

        // Not yet due: nothing is touched.
        assert!(
            !service
                .get_detail(alarm_id)
                .await
                .unwrap()
                .unwrap()
                .details_expired
        );
        service.scrub_expired_details().await.unwrap();
        assert_eq!(detail_state(&pool, alarm_id).await.0, 15);

        expire_details(&pool, alarm_id).await;
        assert!(service.scrub_expired_details().await.unwrap() >= 1);
        let (details, pending, keyword, locality, municipality) =
            detail_state(&pool, alarm_id).await;
        assert_eq!(details, 0);
        assert!(!pending);
        assert!(
            service
                .get_detail(alarm_id)
                .await
                .unwrap()
                .unwrap()
                .details_expired
        );
        assert_eq!(keyword.as_deref(), Some("RTW Notfall"));
        assert_eq!(locality.as_deref(), Some("Ort"));
        assert_eq!(municipality.as_deref(), Some("Gemeinde"));
        let (incident, resource_called): (String, Option<String>) =
            sqlx::query_as("SELECT incident_number, resource_called FROM alarms WHERE id = $1")
                .bind(alarm_id)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(incident, incident_number);
        assert_eq!(resource_called.as_deref(), Some("ZZ-RETENTION-RTW1"));

        // A scrubbed alarm is not geocoded again from the locality that is left.
        // The geocoder is enabled but points nowhere: an attempt would stamp
        // geocode_attempted_at, which detail_state counts.
        let mut geocoding = crate::test_support::config().geocoding;
        geocoding.enabled = true;
        geocoding.nominatim_url = "http://127.0.0.1:9/search".into();
        geocoding.user_agent = "oscar-test".into();
        let geocoder = crate::services::geocoding::GeocodingService::new(geocoding);
        assert!(service
            .ensure_coordinates(&geocoder, alarm_id)
            .await
            .unwrap()
            .is_none());
        assert_eq!(detail_state(&pool, alarm_id).await.0, 0);

        // The follow-up updates the same alarm, restores the details and restarts the clock.
        let updated = service.ingest_payload(follow_up).await.expect("follow-up");
        assert_eq!(updated.alarm_id, alarm_id);
        assert!(updated.updated);
        // The follow-up refilled the details and started a new period.
        assert!(
            !service
                .get_detail(alarm_id)
                .await
                .unwrap()
                .unwrap()
                .details_expired
        );
        let (details, pending, ..) = detail_state(&pool, alarm_id).await;
        assert_eq!(details, 15);
        assert!(pending);

        expire_details(&pool, alarm_id).await;
        service.scrub_expired_details().await.unwrap();
        assert_eq!(detail_state(&pool, alarm_id).await.0, 0);

        sqlx::query("DELETE FROM alarm_follow_up_mails WHERE message_id = $1")
            .bind(&follow_up_id)
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("DELETE FROM alarms WHERE id = $1")
            .bind(alarm_id)
            .execute(&pool)
            .await
            .unwrap();
    }

    /// The list must not hand out what the detail page is gated for, and a search must not
    /// confirm a patient name to someone who may not read it.
    #[tokio::test]
    async fn search_withholds_sensitive_fields_without_detail_access() {
        let Some(pool) = crate::test_support::pool().await else {
            return;
        };
        let service = AlarmService::new(pool.clone());
        let user_id = crate::test_support::user(&pool).await;
        let tag = crate::test_support::unique_name("LIST");
        let patient = crate::test_support::unique_name("Patient");
        let alarm_id: uuid::Uuid = sqlx::query_scalar(
            "INSERT INTO alarms (alarm_message_id, incident_number, alarm_datetime, keyword, \
             description, target_street, target_locality, target_object, latitude, longitude, \
             transport_city, patient_last_name, patient_age) \
             VALUES ($1, $1, NOW(), 'RTW', 'Sachverhalt', 'Rue Test 1', 'Ort', 'Objekt', 49.6, 6.1, \
             'Klinik', $2, 70) RETURNING id",
        )
        .bind(&tag)
        .bind(&patient)
        .fetch_one(&pool)
        .await
        .unwrap();

        let (with_details, total) = service
            .search(Some(&patient), 10, 0, user_id, true, true)
            .await
            .unwrap();
        assert_eq!(total, 1);
        assert_eq!(
            with_details[0].patient_last_name.as_deref(),
            Some(patient.as_str())
        );
        assert_eq!(with_details[0].target_street.as_deref(), Some("Rue Test 1"));

        // Without view_details the patient name finds nothing ...
        let (rows, total) = service
            .search(Some(&patient), 10, 0, user_id, true, false)
            .await
            .unwrap();
        assert!(rows.is_empty());
        assert_eq!(total, 0);

        // ... and the row found by incident number is stripped.
        let (rows, total) = service
            .search(Some(&tag), 10, 0, user_id, true, false)
            .await
            .unwrap();
        assert_eq!(total, 1);
        let row = &rows[0];
        assert_eq!(row.keyword.as_deref(), Some("RTW"));
        assert_eq!(row.target_locality.as_deref(), Some("Ort"));
        assert!(row.description.is_none());
        assert!(row.target_street.is_none());
        assert!(row.target_object.is_none());
        assert!(row.latitude.is_none() && row.longitude.is_none());
        assert!(row.transport_city.is_none());
        assert!(row.patient_last_name.is_none() && row.patient_age.is_none());

        sqlx::query("DELETE FROM alarms WHERE id = $1")
            .bind(alarm_id)
            .execute(&pool)
            .await
            .unwrap();
        crate::test_support::delete_user(&pool, user_id).await;
    }

    #[tokio::test]
    async fn ingested_fixture_keeps_its_dst_time_and_sorts_by_it() {
        let Some(raw) = read_fixture("secur. AlarmMail.eml") else {
            return;
        };
        let Some(pool) = crate::test_support::pool().await else {
            return;
        };
        let service = AlarmService::new(pool.clone());
        let mut payload = AlarmService::parse_alarm_mail(
            &raw,
            "secur. AlarmMail",
            None,
            DEFAULT_ALARM_MAIL_MAX_BYTES,
        )
        .expect("alarm should parse");
        payload.alarm_message_id = crate::test_support::unique_name("dst-test");
        // One tag per run, so the search below sees exactly this run's two alarms.
        let tag = crate::test_support::unique_name("DST");
        payload.incident_number = format!("{tag}-dated");
        let undated = AlarmIngestPayload {
            alarm_message_id: crate::test_support::unique_name("dst-test-undated"),
            incident_number: format!("{tag}-undated"),
            alarm_datetime: None,
            ..payload.clone()
        };

        let dated = service
            .ingest_payload(payload.clone())
            .await
            .expect("ingest");
        let undated = service.ingest_payload(undated).await.expect("ingest");

        let stored: Vec<Option<chrono::DateTime<Utc>>> = sqlx::query_scalar(
            "SELECT alarm_datetime FROM alarms WHERE id = ANY($1) ORDER BY created_at",
        )
        .bind(vec![dated.alarm_id, undated.alarm_id])
        .fetch_all(&pool)
        .await
        .expect("select");
        assert_eq!(stored[0], Some(utc("2026-10-25T01:40:43Z")));
        assert!(stored[1].is_some(), "an undated alarm gets the ingest time");

        let (items, _) = service
            .search(Some(&tag), 100, 0, uuid::Uuid::nil(), true, true)
            .await
            .expect("search");
        let ids: Vec<uuid::Uuid> = items.iter().map(|item| item.id).collect();
        assert_eq!(ids, vec![undated.alarm_id, dated.alarm_id]);
        service
            .list_recent(uuid::Uuid::nil(), true, true, 24)
            .await
            .expect("recent");
        service
            .has_active_intervention_for_unit(uuid::Uuid::nil(), &payload.incident_number)
            .await
            .expect("last intervention");

        sqlx::query("DELETE FROM alarms WHERE id = ANY($1)")
            .bind(vec![dated.alarm_id, undated.alarm_id])
            .execute(&pool)
            .await
            .expect("cleanup");
    }

    #[tokio::test]
    async fn follow_up_mail_for_another_unit_keeps_both_vehicles() {
        let (Some(hlf), Some(rtw)) = (
            read_fixture("secur. AlarmMail(1).eml"),
            read_fixture("secur. AlarmMail(2).eml"),
        ) else {
            return;
        };
        let Some(pool) = crate::test_support::pool().await else {
            return;
        };
        let service = AlarmService::new(pool.clone());
        let incident_number = crate::test_support::unique_name("UNITS");
        let parse = |raw: &[u8]| {
            let mut payload = AlarmService::parse_alarm_mail(
                raw,
                "secur. AlarmMail",
                None,
                DEFAULT_ALARM_MAIL_MAX_BYTES,
            )
            .expect("alarm should parse");
            payload.alarm_message_id = crate::test_support::unique_name("units-test");
            payload.incident_number = incident_number.clone();
            payload
        };
        let second_mail = parse(&rtw);
        let first_mail = parse(&hlf);
        let message_ids = vec![
            second_mail.alarm_message_id.clone(),
            first_mail.alarm_message_id.clone(),
        ];

        let first = service.ingest_payload(second_mail).await.expect("ingest");
        let second = service.ingest_payload(first_mail).await.expect("ingest");

        let (resource_called, matches_rtw): (Option<String>, bool) = sqlx::query_as(
            "SELECT resource_called, upper($2) = ANY(alarm_resource_units(resource_called)) \
             FROM alarms WHERE id = $1",
        )
        .bind(first.alarm_id)
        .bind("junglinster-rtw1")
        .fetch_one(&pool)
        .await
        .expect("select");

        sqlx::query("DELETE FROM alarm_follow_up_mails WHERE message_id = ANY($1)")
            .bind(&message_ids)
            .execute(&pool)
            .await
            .expect("cleanup follow-ups");
        sqlx::query("DELETE FROM alarms WHERE id = ANY($1)")
            .bind(vec![first.alarm_id, second.alarm_id])
            .execute(&pool)
            .await
            .expect("cleanup");

        assert!(second.updated, "the second mail is a follow-up");
        assert_eq!(second.alarm_id, first.alarm_id);
        assert_eq!(
            resource_called.as_deref(),
            Some("JUNGLINSTER-HLF11, JUNGLINSTER-RTW1")
        );
        assert!(matches_rtw, "the alarm counts for the second unit");
    }

    /// An alarm at `now` with the given `resource_called` and `roster_id`.
    async fn insert_called_alarm(
        pool: &sqlx::PgPool,
        resource_called: &str,
        roster_id: Option<uuid::Uuid>,
    ) -> uuid::Uuid {
        sqlx::query_scalar(
            "INSERT INTO alarms (alarm_message_id, incident_number, resource_called, roster_id, \
             alarm_datetime) VALUES ($1, $2, $3, $4, now()) RETURNING id",
        )
        .bind(crate::test_support::unique_name("called-shifts"))
        .bind(crate::test_support::unique_name("CALLED"))
        .bind(resource_called)
        .bind(roster_id)
        .fetch_one(pool)
        .await
        .expect("insert alarm")
    }

    /// A unit with one shift around now. Returns `(unit_id, unit_name, shift_id)`.
    async fn unit_with_current_shift(
        pool: &sqlx::PgPool,
        prefix: &str,
        with_shift: bool,
    ) -> (uuid::Uuid, String, Option<uuid::Uuid>) {
        let name = crate::test_support::unique_name(prefix);
        let unit_id: uuid::Uuid =
            sqlx::query_scalar("INSERT INTO units (name) VALUES ($1) RETURNING id")
                .bind(&name)
                .fetch_one(pool)
                .await
                .expect("insert unit");
        let shift_id = if with_shift {
            Some(
                sqlx::query_scalar(
                    "INSERT INTO roster_shifts (unit_id, start_at, end_at, status) \
                     VALUES ($1, now() - interval '1 hour', now() + interval '1 hour', \
                     'COMPLETE') RETURNING id",
                )
                .bind(unit_id)
                .fetch_one(pool)
                .await
                .expect("insert shift"),
            )
        } else {
            None
        };
        (unit_id, name, shift_id)
    }

    #[tokio::test]
    async fn called_shift_units_lists_every_called_unit_primary_first() {
        let Some(pool) = crate::test_support::pool().await else {
            return;
        };
        let service = AlarmService::new(pool.clone());
        // "Z…" sorts after "A…", so the primary-first order is not just the name order.
        let (a_id, a_name, a_shift) = unit_with_current_shift(&pool, "A-Test-RTW", true).await;
        let (z_id, z_name, z_shift) = unit_with_current_shift(&pool, "Z-Test-HLF", true).await;
        let (o_id, o_name, o_shift) = unit_with_current_shift(&pool, "O-Test-MTW", true).await;
        let (n_id, n_name, _) = unit_with_current_shift(&pool, "N-Test-ELW", false).await;

        // Both named units have a shift; the primary is the later name and comes first.
        let both = insert_called_alarm(&pool, &format!("{a_name}, {z_name}"), z_shift).await;
        // The linked shift's unit is not in resource_called (manual relink).
        let relinked = insert_called_alarm(&pool, &a_name, o_shift).await;
        // A named unit without a shift at the alarm time is skipped.
        let shiftless = insert_called_alarm(&pool, &format!("{n_name}; {a_name}"), None).await;

        let both_units = service.called_shift_units(both).await.expect("both");
        let relinked_units = service
            .called_shift_units(relinked)
            .await
            .expect("relinked");
        let shiftless_units = service
            .called_shift_units(shiftless)
            .await
            .expect("shiftless");

        sqlx::query("DELETE FROM alarms WHERE id = ANY($1)")
            .bind(vec![both, relinked, shiftless])
            .execute(&pool)
            .await
            .expect("cleanup alarms");
        for unit_id in [a_id, z_id, o_id, n_id] {
            sqlx::query("DELETE FROM roster_shifts WHERE unit_id = $1")
                .bind(unit_id)
                .execute(&pool)
                .await
                .expect("cleanup shifts");
            crate::test_support::delete_unit(&pool, unit_id).await;
        }

        let (a_shift, z_shift, o_shift) = (a_shift.unwrap(), z_shift.unwrap(), o_shift.unwrap());
        assert_eq!(
            both_units,
            vec![(z_shift, z_id, z_name), (a_shift, a_id, a_name.clone())]
        );
        assert_eq!(
            relinked_units,
            vec![(o_shift, o_id, o_name), (a_shift, a_id, a_name.clone())]
        );
        assert_eq!(shiftless_units, vec![(a_shift, a_id, a_name)]);
    }

    #[test]
    fn merges_resource_called_from_follow_ups() {
        assert_eq!(merge_resource_called(None, Some("A")).as_deref(), Some("A"));
        assert_eq!(
            merge_resource_called(Some("B"), Some("A")).as_deref(),
            Some("A, B")
        );
        assert_eq!(
            merge_resource_called(Some("A, B"), Some("A")).as_deref(),
            Some("A, B")
        );
        assert_eq!(merge_resource_called(Some("A"), None).as_deref(), Some("A"));
        assert_eq!(merge_resource_called(None, None), None);
        assert_eq!(merge_resource_called(Some(" ; "), Some("")), None);
    }

    fn utc(value: &str) -> chrono::DateTime<Utc> {
        value.parse().expect("valid UTC timestamp")
    }

    fn header(value: &str) -> Option<chrono::DateTime<chrono::FixedOffset>> {
        Some(chrono::DateTime::parse_from_rfc2822(value).expect("valid mail date"))
    }

    #[test]
    fn ambiguous_time_follows_the_header_offset() {
        assert_eq!(
            parse_alarm_datetime(
                Some("25.10.2026 02:40:43"),
                header("Sun, 25 Oct 2026 02:40:43 +0200"),
            ),
            Some(utc("2026-10-25T00:40:43Z"))
        );
        assert_eq!(
            parse_alarm_datetime(
                Some("25.10.2026 02:40:43"),
                header("Sun, 25 Oct 2026 02:40:43 +0100"),
            ),
            Some(utc("2026-10-25T01:40:43Z"))
        );
    }

    #[test]
    fn ambiguous_time_without_header_takes_the_earliest_reading() {
        assert_eq!(
            parse_alarm_datetime(Some("25.10.2026 02:40:43"), None),
            Some(utc("2026-10-25T00:40:43Z"))
        );
    }

    #[test]
    fn spring_forward_gap_falls_back_to_the_header() {
        assert_eq!(
            parse_alarm_datetime(
                Some("28.03.2027 02:30:00"),
                header("Sun, 28 Mar 2027 03:30:05 +0200"),
            ),
            Some(utc("2027-03-28T01:30:05Z"))
        );
    }

    #[test]
    fn missing_or_garbled_druckdatum_falls_back_to_the_header() {
        let date = header("Tue, 13 Oct 2026 14:05:00 +0200");
        for value in [None, Some(""), Some("13.10.2026 14:05")] {
            assert_eq!(
                parse_alarm_datetime(value, date),
                Some(utc("2026-10-13T12:05:00Z"))
            );
        }
        assert_eq!(parse_alarm_datetime(Some("garbled"), None), None);
    }

    #[test]
    fn unambiguous_time_ignores_the_header() {
        assert_eq!(
            parse_alarm_datetime(
                Some("13.10.2026 14:05:00"),
                header("Tue, 13 Oct 2026 14:07:00 +0200"),
            ),
            Some(utc("2026-10-13T12:05:00Z"))
        );
    }

    #[test]
    fn period_start_on_dst_days_does_not_panic() {
        for now in ["2026-10-25T12:00:00Z", "2027-03-28T12:00:00Z"] {
            let now_local = utc(now).with_timezone(&chrono_tz::Europe::Luxembourg);
            for period in [
                InterventionStatsPeriod::Today,
                InterventionStatsPeriod::Week,
                InterventionStatsPeriod::Month,
            ] {
                intervention_period_start(period, now_local);
            }
        }
    }

    #[test]
    fn parses_second_alarm_fixture() {
        let Some(raw) = read_fixture("secur. AlarmMail(1).eml") else {
            return;
        };
        let parsed = AlarmService::parse_alarm_mail(
            &raw,
            "secur. AlarmMail",
            None,
            DEFAULT_ALARM_MAIL_MAX_BYTES,
        )
        .expect("alarm should parse");
        assert!(!parsed.incident_number.is_empty());
    }

    #[test]
    fn extracts_resource_candidates_for_roster_matching() {
        let payload = AlarmIngestPayload {
            alarm_message_id: "msg-1".to_string(),
            incident_number: "INC-1".to_string(),
            keyword: None,
            description: None,
            target_street: None,
            target_segment: None,
            target_locality: None,
            target_municipality: None,
            target_region: None,
            target_object: None,
            target_object_type: None,
            longitude: None,
            latitude: None,
            transport_street: None,
            transport_locality: None,
            transport_city: None,
            patient_last_name: None,
            patient_first_name: None,
            patient_gender: None,
            patient_age: None,
            resource_called: Some("JUNGLINSTER-RTW1".to_string()),
            resources: Some(vec![AlarmResourceEntry {
                resource: "ECHTERNACH-HLF21".to_string(),
                status: "2".to_string(),
            }]),
            alarm_datetime: Some(Utc::now()),
            roster_id: None,
        };

        let candidates = extract_resource_candidates(&payload);
        assert!(candidates.contains(&"JUNGLINSTER-RTW1".to_string()));
        assert!(candidates.contains(&"RTW1".to_string()));
        assert!(candidates.contains(&"ECHTERNACH-HLF21".to_string()));
        assert!(candidates.contains(&"HLF21".to_string()));
    }
}

#[cfg(test)]
mod geocode_query_tests {
    use super::build_geocode_query;

    #[test]
    fn builds_full_address_with_country() {
        assert_eq!(
            build_geocode_query(Some("1 Rue de la Gare"), Some("Belval"), Some("Sanem")),
            Some("1 Rue de la Gare, Belval, Sanem, Luxembourg".to_string())
        );
    }

    #[test]
    fn skips_missing_and_blank_parts() {
        assert_eq!(
            build_geocode_query(None, Some("   "), Some("Sanem")),
            Some("Sanem, Luxembourg".to_string())
        );
    }

    #[test]
    fn trims_surrounding_whitespace() {
        assert_eq!(
            build_geocode_query(Some("  Rue Haute  "), None, None),
            Some("Rue Haute, Luxembourg".to_string())
        );
    }

    /// Without any address there is nothing to look up — the caller must not
    /// fall back to querying the bare country name.
    #[test]
    fn returns_none_when_no_address_parts() {
        assert_eq!(build_geocode_query(None, None, None), None);
        assert_eq!(build_geocode_query(Some(""), Some("  "), None), None);
    }
}
