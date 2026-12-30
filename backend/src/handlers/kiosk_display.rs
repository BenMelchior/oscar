use axum::{
    extract::{Extension, Path, State},
    response::IntoResponse,
    Json,
};
use serde::Serialize;
use std::sync::Arc;
use uuid::Uuid;

use crate::{
    error::{AppError, AppResult},
    handlers::AppState,
    middleware::auth::{require_permission, AuthUser},
    models::CreateAuditLog,
    services::{
        alarm::LastInterventionSummary,
        alarm_responses::{AlarmResponder, AlarmResponseCounts, RespondentRole},
        kiosk_display::{
            CreateKioskDisplayRequest, KioskDisplayAuth, KioskDisplaySettings,
            UpdateKioskDisplayRequest,
        },
        roster::{
            apply_kiosk_shift_window, CalledShiftResponse, RosterShiftResponse, UnitRosterResponse,
        },
    },
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct KioskDisplayPublicDto {
    id: Uuid,
    name: String,
    settings: KioskDisplaySettings,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct KioskRostersPayload {
    display: KioskDisplayPublicDto,
    rosters: Vec<UnitRosterResponse>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct KioskActiveAlarmDto {
    unit_name: String,
    unit_id: Uuid,
    intervention: LastInterventionSummary,
    /// `called_shifts[0].shift`, kept for kiosk pages loaded before `called_shifts`.
    #[serde(skip_serializing_if = "Option::is_none")]
    called_shift: Option<RosterShiftResponse>,
    called_shifts: Vec<CalledShiftResponse>,
    /// Absent when `show_responses` is off, no round was started, or the lookup failed.
    #[serde(skip_serializing_if = "Option::is_none")]
    responses: Option<KioskAlarmResponses>,
}

/// Rückmeldungen on the kiosk: counts plus who is coming. "Kommen nicht" is a count only.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct KioskAlarmResponses {
    is_open: bool,
    respond_until: chrono::DateTime<chrono::Utc>,
    backup_requested_at: Option<chrono::DateTime<chrono::Utc>>,
    backup_group_name: Option<String>,
    counts: AlarmResponseCounts,
    coming: Vec<KioskResponder>,
    coming_later: Vec<KioskResponder>,
}

/// A responder as an unauthenticated wall display may show them: no user id, no handle.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct KioskResponder {
    display_name: String,
    role: RespondentRole,
    responded_at: Option<chrono::DateTime<chrono::Utc>>,
}

impl From<AlarmResponder> for KioskResponder {
    fn from(responder: AlarmResponder) -> Self {
        Self {
            display_name: responder.display_name,
            role: responder.role,
            responded_at: responder.responded_at,
        }
    }
}

/// The kiosk shows crew by name only: an unauthenticated wall display (and anyone holding its
/// token) gets no user ids or login handles, like the responders.
fn strip_crew_identities<'a>(shifts: impl IntoIterator<Item = &'a mut RosterShiftResponse>) {
    for assignment in shifts.into_iter().flat_map(|s| s.assignments.iter_mut()) {
        assignment.user_id = None;
        assignment.user_handle = None;
    }
}

async fn kiosk_alarm_responses(state: &AppState, alarm_id: Uuid) -> Option<KioskAlarmResponses> {
    match state.alarm_response_service.summary(alarm_id).await {
        Ok(summary) if summary.has_round => Some(KioskAlarmResponses {
            is_open: summary.is_open,
            respond_until: summary.respond_until,
            backup_requested_at: summary.backup_requested_at,
            backup_group_name: summary.backup_group_name,
            counts: summary.counts,
            coming: summary.coming.into_iter().map(Into::into).collect(),
            coming_later: summary.coming_later.into_iter().map(Into::into).collect(),
        }),
        Ok(_) => None,
        // The alarm and its rosters must still render.
        Err(err) => {
            tracing::warn!(%alarm_id, error = %err, "kiosk: alarm responses lookup failed");
            None
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct KioskActiveAlarmPayload {
    active_alarm: Option<KioskActiveAlarmDto>,
}

async fn find_active_kiosk_alarm(
    state: &AppState,
    display: &KioskDisplayAuth,
) -> AppResult<Option<KioskActiveAlarmDto>> {
    if !display.settings.show_alarms {
        return Ok(None);
    }

    let window =
        chrono::Duration::minutes(display.settings.alarm_visible_minutes.clamp(1, 120) as i64);
    let now = chrono::Utc::now();
    let mut by_id: std::collections::HashMap<
        Uuid,
        (chrono::DateTime<chrono::Utc>, KioskActiveAlarmDto),
    > = std::collections::HashMap::new();

    for unit_id in display.settings.ordered_unit_ids(&display.unit_ids) {
        let (before, after) = display.settings.effective_shift_window(unit_id);
        let Some(roster) = state
            .roster_service
            .get_unit_roster_unrestricted_for_kiosk(unit_id, before, after)
            .await?
        else {
            continue;
        };

        let Some(intervention) = state
            .alarm_service
            .get_last_intervention_for_unit(unit_id, &roster.unit.name)
            .await?
        else {
            continue;
        };

        let alarm_dt = intervention
            .alarm_datetime
            .unwrap_or(intervention.created_at);

        let elapsed = now.signed_duration_since(alarm_dt);
        if elapsed < chrono::Duration::zero() || elapsed > window {
            continue;
        }

        by_id
            .entry(intervention.id)
            .and_modify(|(best_dt, _)| {
                if alarm_dt > *best_dt {
                    *best_dt = alarm_dt;
                }
            })
            .or_insert((
                alarm_dt,
                KioskActiveAlarmDto {
                    unit_name: roster.unit.name,
                    unit_id,
                    intervention,
                    called_shift: None,
                    called_shifts: Vec::new(),
                    responses: None,
                },
            ));
    }

    Ok(by_id
        .into_values()
        .max_by_key(|(dt, _)| *dt)
        .map(|(_, alarm)| alarm))
}

/// GET /api/public/kiosk/rosters — Bearer kiosk token (middleware).
pub async fn get_kiosk_rosters_data(
    State(state): State<Arc<AppState>>,
    Extension(display): Extension<KioskDisplayAuth>,
) -> AppResult<impl IntoResponse> {
    let now = chrono::Utc::now();
    let settings = display.settings.clone();

    let mut rosters: Vec<UnitRosterResponse> = Vec::new();
    for unit_id in settings.ordered_unit_ids(&display.unit_ids) {
        let (before, after) = settings.effective_shift_window(unit_id);
        if let Some(mut roster) = state
            .roster_service
            .get_unit_roster_unrestricted_for_kiosk(unit_id, before, after)
            .await?
        {
            roster = apply_kiosk_shift_window(roster, now, before, after);
            strip_crew_identities(roster.shifts.iter_mut());
            roster.last_intervention = state
                .alarm_service
                .get_last_intervention_for_unit(unit_id, &roster.unit.name)
                .await?;
            rosters.push(roster);
        }
    }

    Ok(Json(KioskRostersPayload {
        display: KioskDisplayPublicDto {
            id: display.id,
            name: display.name,
            settings,
        },
        rosters,
    }))
}

/// GET /api/public/kiosk/alarm — lightweight poll for active alarm (every few seconds).
pub async fn get_kiosk_active_alarm(
    State(state): State<Arc<AppState>>,
    Extension(display): Extension<KioskDisplayAuth>,
) -> AppResult<impl IntoResponse> {
    let mut active_alarm = find_active_kiosk_alarm(&state, &display).await?;
    if let Some(alarm) = active_alarm.as_mut() {
        let units = state
            .alarm_service
            .called_shift_units(alarm.intervention.id)
            .await?;
        alarm.called_shifts = state.roster_service.get_called_shifts(&units).await?;
        strip_crew_identities(alarm.called_shifts.iter_mut().map(|c| &mut c.shift));
        alarm.called_shift = alarm
            .called_shifts
            .first()
            .map(|called| called.shift.clone());

        if display.settings.show_responses {
            alarm.responses = kiosk_alarm_responses(&state, alarm.intervention.id).await;
        }

        // Resolve the map position here rather than in the kiosk browser: the
        // display is unattended and polls constantly, and the result is cached
        // on the alarm row so this costs one lookup per intervention.
        if alarm.intervention.latitude.is_none() || alarm.intervention.longitude.is_none() {
            if let Some((lat, lon)) = state
                .alarm_service
                .ensure_coordinates(&state.geocoding_service, alarm.intervention.id)
                .await?
            {
                alarm.intervention.latitude = Some(lat);
                alarm.intervention.longitude = Some(lon);
            }
        }
    }
    Ok(Json(KioskActiveAlarmPayload { active_alarm }))
}

// ---- Admin (JWT + kiosk_displays:manage) ----

pub async fn list_kiosk_displays(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "kiosk_displays:manage")?;
    let items = state.kiosk_display_service.list_all().await?;
    Ok(Json(items))
}

pub async fn get_kiosk_display_admin(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "kiosk_displays:manage")?;
    let mut row = state
        .kiosk_display_service
        .get_by_id(id)
        .await?
        .ok_or_else(|| AppError::NotFound("Kiosk display not found".into()))?;
    row.ical_feeds = state
        .kiosk_ical_service
        .list_display_feeds_admin(id)
        .await?;
    Ok(Json(row))
}

pub async fn create_kiosk_display(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Json(req): Json<CreateKioskDisplayRequest>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "kiosk_displays:manage")?;
    let created = state
        .kiosk_display_service
        .create(req, auth_user.id)
        .await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("kiosk_display_created")
                .with_user(auth_user.id)
                .with_resource("kiosk_display", created.id),
        )
        .await?;

    Ok(Json(created))
}

pub async fn update_kiosk_display(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateKioskDisplayRequest>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "kiosk_displays:manage")?;
    let ical_feeds = req.ical_feeds.clone();
    state.kiosk_display_service.update(id, req).await?;

    if let Some(feeds) = ical_feeds {
        state
            .kiosk_ical_service
            .set_display_feeds(id, &feeds)
            .await?;
    }

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("kiosk_display_updated")
                .with_user(auth_user.id)
                .with_resource("kiosk_display", id),
        )
        .await?;

    let mut row = state
        .kiosk_display_service
        .get_by_id(id)
        .await?
        .ok_or_else(|| AppError::NotFound("Kiosk display not found".into()))?;
    row.ical_feeds = state
        .kiosk_ical_service
        .list_display_feeds_admin(id)
        .await?;
    Ok(Json(row))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RotateKioskTokenResponse {
    pub plaintext_token: String,
}

pub async fn rotate_kiosk_display_token(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "kiosk_displays:manage")?;
    let token = state
        .kiosk_display_service
        .rotate_token(id)
        .await?
        .ok_or_else(|| AppError::NotFound("Kiosk display not found".into()))?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("kiosk_display_token_rotated")
                .with_user(auth_user.id)
                .with_resource("kiosk_display", id),
        )
        .await?;

    Ok(Json(RotateKioskTokenResponse {
        plaintext_token: token,
    }))
}

pub async fn delete_kiosk_display(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "kiosk_displays:manage")?;
    let deleted = state.kiosk_display_service.delete(id).await?;
    if !deleted {
        return Err(AppError::NotFound("Kiosk display not found".into()));
    }

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("kiosk_display_deleted")
                .with_user(auth_user.id)
                .with_resource("kiosk_display", id),
        )
        .await?;

    Ok(Json(serde_json::json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    use super::strip_crew_identities;
    use crate::services::roster::{
        CalledShiftResponse, RosterAssignmentResponse, RosterShiftResponse,
    };

    #[test]
    fn kiosk_shifts_keep_names_but_drop_user_ids_and_handles() {
        let now = chrono::Utc::now();
        let mut called = vec![CalledShiftResponse {
            unit_id: uuid::Uuid::new_v4(),
            unit_name: "RTW 2".into(),
            shift: RosterShiftResponse {
                id: uuid::Uuid::new_v4(),
                start_at: now,
                end_at: now,
                status: "COMPLETE".into(),
                assignments: vec![RosterAssignmentResponse {
                    position_name: "Chef".into(),
                    position_order: 0,
                    user_id: Some(uuid::Uuid::new_v4()),
                    user_handle: Some("ABCD01".into()),
                    user_display_name: "Anna Alpha".into(),
                    as_professional: None,
                    is_barracked: None,
                }],
            },
        }];

        strip_crew_identities(called.iter_mut().map(|c| &mut c.shift));
        let json = serde_json::to_value(called).unwrap();
        let assignment = &json[0]["shift"]["assignments"][0];
        assert_eq!(assignment["user_display_name"], "Anna Alpha");
        assert!(assignment["user_id"].is_null());
        assert!(assignment["user_handle"].is_null());
    }
}
