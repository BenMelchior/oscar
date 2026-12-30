use axum::{
    extract::{Path, Query, State},
    response::sse::{Event, KeepAlive, Sse},
    response::IntoResponse,
    Extension, Json,
};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::Arc;
use tokio_stream::wrappers::BroadcastStream;
use uuid::Uuid;

use crate::{
    error::{AppError, AppResult},
    handlers::AppState,
    middleware::auth::AuthUser,
    models::CreateAuditLog,
    services::{
        alarm_responses::{AlarmResponseAnswer, PendingAlarmResponse},
        notifications::{NotificationMessage, NotificationRecipient},
        roster::{CalledShiftResponse, RosterShiftResponse},
    },
};

/// Query parameters for alarm search
#[derive(Debug, Deserialize, Default)]
pub struct AlarmSearchQuery {
    #[serde(default)]
    pub q: Option<String>,
    #[serde(default)]
    pub limit: Option<u32>,
    #[serde(default)]
    pub offset: Option<u32>,
}

/// Placeholder alarm response (empty until alarms table exists)
#[derive(Debug, Serialize)]
pub struct AlarmSearchResponse {
    pub alarms: Vec<crate::services::alarm::AlarmListItem>,
    pub total: u64,
}

/// Query parameters for intervention stats by unit
#[derive(Debug, Deserialize)]
pub struct InterventionStatsByUnitQuery {
    pub period: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlarmDetailResponse {
    #[serde(flatten)]
    pub alarm: crate::services::alarm::AlarmDetail,
    /// `called_shifts[0].shift`, kept for app builds that predate `called_shifts`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub called_shift: Option<RosterShiftResponse>,
    /// Every called unit with a shift at the alarm time, the `roster_id` shift first.
    pub called_shifts: Vec<CalledShiftResponse>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentInterventionsResponse {
    pub interventions: Vec<crate::services::alarm::RecentInterventionItem>,
}

fn can_see_all_alarms(auth_user: &AuthUser) -> bool {
    auth_user.has_permission("alarms:see_all")
}

pub(crate) fn can_view_alarm_details(auth_user: &AuthUser) -> bool {
    auth_user.has_permission("alarms:view_details")
}

/// 403 of the detail, location and responses endpoints; the web shows it as is.
const MSG_NO_ALARM_ACCESS: &str = "Kein Zugriff auf diesen Einsatz";

/// Per-alarm detail access: `alarms:view_details`, or a "coming" / "coming later" answer in the
/// alarm's current response round. Part of the alarm-visibility four-way sync — the answer rule
/// reaches the clients as `canViewDetails` on list and recent items (`services/alarm.rs`), which
/// `canOpenIntervention` in `frontend/src/lib/alarm-permissions.ts`,
/// `ios/Oscar/Domain/AlarmPermissions.swift` and `android/.../domain/AlarmPermissions.kt` read.
/// Returns the basis of the access (for the audit entry), 403 without any.
async fn require_alarm_access(
    state: &AppState,
    auth_user: &AuthUser,
    alarm_id: Uuid,
) -> AppResult<&'static str> {
    if can_view_alarm_details(auth_user) {
        return Ok("permission");
    }
    if state
        .alarm_response_service
        .answered_coming(alarm_id, auth_user.id)
        .await?
    {
        return Ok("answered_coming");
    }
    Err(AppError::Forbidden(MSG_NO_ALARM_ACCESS.into()))
}

fn require_alarm_visibility(auth_user: &AuthUser) -> Result<(), AppError> {
    if can_see_all_alarms(auth_user) || auth_user.has_permission("alarms:see_own") {
        Ok(())
    } else {
        Err(AppError::Forbidden(
            "Missing permission to view interventions".into(),
        ))
    }
}

/// GET /api/alarms/stats/by-unit - Intervention counts per unit for a period
pub async fn intervention_stats_by_unit(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Query(params): Query<InterventionStatsByUnitQuery>,
) -> AppResult<impl IntoResponse> {
    // No permission check - all authenticated users can see intervention stats

    let period = crate::services::alarm::InterventionStatsPeriod::parse(&params.period)?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("alarms:stats_by_unit")
                .with_user(auth_user.id)
                .with_resource_type("alarm")
                .with_details(json!({ "period": params.period })),
        )
        .await?;

    let can_view_all = auth_user.has_permission("rosters:view_all");
    let stats = state
        .alarm_service
        .intervention_stats_by_unit(period, auth_user.id, can_view_all)
        .await?;
    Ok(Json(stats))
}

/// GET /api/alarms/stats - Intervention counts for today and current week
pub async fn intervention_stats(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    // No permission check - all authenticated users can see intervention stats

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("alarms:stats")
                .with_user(auth_user.id)
                .with_resource_type("alarm"),
        )
        .await?;

    let stats = state.alarm_service.intervention_stats().await?;
    Ok(Json(stats))
}

/// GET /api/alarms/recent - Interventions from the user's configured recent window
pub async fn list_recent_interventions(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    require_alarm_visibility(&auth_user)?;

    let prefs = state
        .auth_service
        .get_overview_calendar_preferences(auth_user.id)
        .await?;
    // see_own: only alarms whose called shift lists the user, or that they answered as coming
    let interventions = state
        .alarm_service
        .list_recent(
            auth_user.id,
            can_see_all_alarms(&auth_user),
            can_view_alarm_details(&auth_user),
            i64::from(prefs.recent_interventions_hours),
        )
        .await?;

    Ok(Json(RecentInterventionsResponse { interventions }))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlarmLocationResponse {
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
}

/// GET /api/alarms/:id/location - Resolved coordinates for an intervention.
///
/// The backend is the only thing that talks to the geocoding provider: doing it
/// from the client would leak incident addresses to a third party from every
/// user's device and blow past the provider's rate limit. Results are cached on
/// the alarm row, so this is a database read after the first call.
pub async fn get_alarm_location(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(alarm_id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    let access = require_alarm_access(&state, &auth_user, alarm_id).await?;

    let coords = state
        .alarm_service
        .ensure_coordinates(&state.geocoding_service, alarm_id)
        .await?;

    audit(
        &state,
        CreateAuditLog::new("alarms:view_location")
            .with_user(auth_user.id)
            .with_resource("alarm", alarm_id)
            .with_details(json!({ "access": access })),
    )
    .await?;

    Ok(Json(AlarmLocationResponse {
        latitude: coords.map(|(lat, _)| lat),
        longitude: coords.map(|(_, lon)| lon),
    }))
}

/// GET /api/alarms/:id - Intervention detail (`alarms:view_details`, or a "coming" / "coming
/// later" answer in the alarm's current round)
pub async fn get_alarm_detail(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(alarm_id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    let access = require_alarm_access(&state, &auth_user, alarm_id).await?;

    let alarm = state
        .alarm_service
        .get_detail(alarm_id)
        .await?
        .ok_or_else(|| AppError::NotFound("Intervention not found".into()))?;

    let units = state.alarm_service.called_shift_units(alarm_id).await?;
    let called_shifts = state.roster_service.get_called_shifts(&units).await?;
    let called_shift = called_shifts.first().map(|called| called.shift.clone());

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("alarms:view_detail")
                .with_user(auth_user.id)
                .with_resource("alarm", alarm_id)
                .with_details(json!({ "access": access })),
        )
        .await?;

    Ok(Json(AlarmDetailResponse {
        alarm,
        called_shift,
        called_shifts,
    }))
}

/// GET /api/alarms - Search alarms (`alarms:see_all`, or `alarms:see_own` for alarms of own shifts
/// and alarms the user answered "coming" / "coming later" to as a backup member)
pub async fn search_alarms(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Query(params): Query<AlarmSearchQuery>,
) -> AppResult<impl IntoResponse> {
    require_alarm_visibility(&auth_user)?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("alarms:search")
                .with_user(auth_user.id)
                .with_resource_type("alarm")
                // The search term stays out of the log: a searched patient name would
                // outlive the alarm's own details.
                .with_details(json!({
                    "hasQuery": params.q.as_deref().is_some_and(|q| !q.trim().is_empty()),
                    "limit": params.limit,
                    "offset": params.offset,
                })),
        )
        .await?;

    let limit = params.limit.unwrap_or(25).clamp(1, 100);
    let offset = params.offset.unwrap_or(0);
    // see_own: own shifts plus alarms answered as coming (`total` counts those only)
    let (alarms, total) = state
        .alarm_service
        .search(
            params.q.as_deref(),
            limit,
            offset,
            auth_user.id,
            can_see_all_alarms(&auth_user),
            can_view_alarm_details(&auth_user),
        )
        .await?;

    Ok(Json(AlarmSearchResponse { alarms, total }))
}

/// GET /api/alarms/stream - Live notifications (SSE): alarms, internship requests and alarm
/// response counts. Open to every authenticated user so backup-group members without alarm
/// permissions still get the `interventionCreated` toast they are a recipient of; targeted
/// events are filtered per recipient below. `alarmResponseUpdated` names an alarm, so it goes
/// to `alarms:see_all` holders and otherwise only to users with alarm visibility who are on
/// that alarm's called shift or backup group.
pub async fn stream_alarm_notifications(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    let user_id = auth_user.id;
    let sees_all_alarms = can_see_all_alarms(&auth_user);
    let sees_alarms =
        require_alarm_visibility(&auth_user).is_ok() || can_view_alarm_details(&auth_user);
    let stream = BroadcastStream::new(state.notification_service.subscribe()).filter_map(
        move |result| async move {
            let message = result.ok()?;
            let delivered = message.is_delivered_to(user_id, sees_all_alarms, sees_alarms);
            if !delivered {
                return None;
            }
            let event_name = match &message {
                NotificationMessage::InterventionCreated { .. } => "interventionCreated",
                NotificationMessage::InternshipRequestCreated { .. } => "internshipRequestCreated",
                NotificationMessage::InternshipRequestCompleted { .. } => {
                    "internshipRequestCompleted"
                }
                NotificationMessage::InternshipRequestRejected { .. } => {
                    "internshipRequestRejected"
                }
                NotificationMessage::MemberInternshipAssigned { .. } => "memberInternshipAssigned",
                NotificationMessage::AlarmResponseUpdated { .. } => "alarmResponseUpdated",
            };
            let payload = serde_json::to_string(&message).ok()?;
            Some(Ok::<Event, std::convert::Infallible>(
                Event::default().event(event_name).data(payload),
            ))
        },
    );

    // Permissions and the access token are checked once, at connect. Ending the stream after a
    // fixed time makes clients reconnect through the auth middleware, so a revoked session or a
    // removed role stops receiving events within `STREAM_MAX_LIFETIME`.
    let stream = stream.take_until(tokio::time::sleep(STREAM_MAX_LIFETIME));

    Ok(Sse::new(stream).keep_alive(KeepAlive::default()))
}

const STREAM_MAX_LIFETIME: std::time::Duration = std::time::Duration::from_secs(10 * 60);

// --- Alarm responses (Rückmeldung) ------------------------------------------------------------

/// The body is validated by hand so every malformed shape (`{"answer":"maybe"}`, a missing
/// or non-string `answer`) is a 400 from us rather than a 422 from the JSON extractor.
fn parse_submit_body(body: &serde_json::Value) -> AppResult<AlarmResponseAnswer> {
    body.get("answer")
        .and_then(serde_json::Value::as_str)
        .and_then(AlarmResponseAnswer::parse)
        .ok_or_else(|| {
            AppError::Validation("answer must be one of coming, coming_later, not_coming".into())
        })
}

#[derive(Debug, Serialize)]
pub struct PendingAlarmResponsesResponse {
    pub items: Vec<PendingAlarmResponse>,
}

async fn audit(state: &AppState, entry: CreateAuditLog) -> AppResult<()> {
    state.auth_service.create_audit_log(entry).await
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PendingResponsesQuery {
    #[serde(default)]
    pub include_answered: Option<bool>,
}

/// GET /api/alarms/pending-responses - Open rounds the caller still has to answer (any user).
/// `?includeAnswered=true` also lists the open rounds they already answered.
pub async fn list_my_pending_alarm_responses(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Query(params): Query<PendingResponsesQuery>,
) -> AppResult<impl IntoResponse> {
    let items = state
        .alarm_response_service
        .pending_for(auth_user.id, params.include_answered.unwrap_or(false))
        .await?;
    Ok(Json(PendingAlarmResponsesResponse { items }))
}

/// GET /api/alarms/:id/responses - Who is coming (`alarms:view_details`, or answered as coming).
pub async fn list_alarm_responses(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(alarm_id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    let access = require_alarm_access(&state, &auth_user, alarm_id).await?;
    let summary = state.alarm_response_service.summary(alarm_id).await?;
    audit(
        &state,
        CreateAuditLog::new("alarms:view_responses")
            .with_user(auth_user.id)
            .with_resource("alarm", alarm_id)
            .with_details(json!({ "access": access })),
    )
    .await?;
    Ok(Json(summary))
}

/// GET /api/alarms/:id/responses/me - The caller's own answer (eligible backup members only).
pub async fn get_my_alarm_response(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(alarm_id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    let context = state
        .alarm_response_service
        .context(alarm_id, auth_user.id)
        .await?;
    Ok(Json(context))
}

/// PUT /api/alarms/:id/responses/me - Answer (upsert) while the window is open. Only a changed
/// answer is audited (by the service, in the answer's transaction) and broadcast; repeating the
/// same answer cannot flood the stream.
pub async fn submit_my_alarm_response(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(alarm_id): Path<Uuid>,
    Json(body): Json<serde_json::Value>,
) -> AppResult<impl IntoResponse> {
    let answer = parse_submit_body(&body)?;

    let submission = state
        .alarm_response_service
        .submit(alarm_id, auth_user.id, answer)
        .await?;
    if !submission.changed {
        return Ok(Json(submission.context));
    }

    // The answer is stored by now; a failing broadcast must not report it as failed.
    if let Err(err) =
        broadcast_response_update(&state, alarm_id, &submission.context.alarm.incident_number).await
    {
        tracing::warn!(%alarm_id, error = %err, "Failed to broadcast alarm response update");
    }

    Ok(Json(submission.context))
}

async fn broadcast_response_update(
    state: &AppState,
    alarm_id: Uuid,
    incident_number: &str,
) -> AppResult<()> {
    let summary = state.alarm_response_service.summary(alarm_id).await?;
    let audience = state
        .alarm_response_service
        .notification_audience(alarm_id)
        .await?
        .into_iter()
        .map(|user_id| NotificationRecipient { user_id })
        .collect();
    state
        .notification_service
        .notify(NotificationMessage::AlarmResponseUpdated {
            alarm_id,
            incident_number: incident_number.to_owned(),
            counts: summary.counts,
            audience,
        });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn submit_body_accepts_only_a_known_answer_string() {
        assert_eq!(
            parse_submit_body(&json!({ "answer": "coming_later" })).unwrap(),
            AlarmResponseAnswer::ComingLater
        );
        for body in [
            json!({ "answer": "maybe" }),
            json!({ "answer": 1 }),
            json!({ "answer": null }),
            json!({}),
            json!("coming"),
        ] {
            assert!(matches!(
                parse_submit_body(&body),
                Err(AppError::Validation(_))
            ));
        }
    }

    #[test]
    fn pending_responses_query_reads_include_answered() {
        use axum::http::Uri;

        fn parse(uri: &str) -> PendingResponsesQuery {
            let uri: Uri = uri.parse().unwrap();
            Query::<PendingResponsesQuery>::try_from_uri(&uri)
                .unwrap()
                .0
        }

        assert_eq!(parse("/p").include_answered, None);
        assert_eq!(
            parse("/p?includeAnswered=true").include_answered,
            Some(true)
        );
        assert_eq!(
            parse("/p?includeAnswered=false").include_answered,
            Some(false)
        );
        assert!(Query::<PendingResponsesQuery>::try_from_uri(
            &"/p?includeAnswered=yes".parse::<Uri>().unwrap()
        )
        .is_err());
    }
}
