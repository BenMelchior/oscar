//! Calendars (CalDAV-backed). Authorisation is resolved per calendar by
//! `CalendarService::require_access`: `calendars:manage` grants everything, otherwise access
//! comes from the user's groups. Admin endpoints (create/update/delete calendars, access lists)
//! live under `/api/admin/calendars` and require `calendars:manage`.

use axum::{
    extract::{Extension, Path, Query, State},
    response::IntoResponse,
    Json,
};
use serde_json::json;
use std::sync::Arc;
use uuid::Uuid;

use crate::{
    error::AppResult,
    handlers::AppState,
    middleware::auth::{require_permission, AuthUser},
    models::CreateAuditLog,
    services::calendars::{
        CreateCalendarRequest, DeleteEventQuery, EventWindowQuery, GetEventQuery,
        SetCalendarAccessRequest, UpdateCalendarRequest, UpdateEventRequest, UpsertEventRequest,
        PERMISSION_MANAGE,
    },
};

fn can_manage(auth_user: &AuthUser) -> bool {
    auth_user.has_permission(PERMISSION_MANAGE)
}

/// iCal URLs are bearer secrets (Google "private-…" links); audit only their host.
fn url_host(url: Option<&str>) -> Option<String> {
    let rest = url?.trim().strip_prefix("https://")?;
    Some(
        rest.split(['/', '?', '#'])
            .next()
            .unwrap_or(rest)
            .to_string(),
    )
}

// ---- User-facing: /api/calendars ----

/// GET /api/calendars - calendars the user may read or write.
pub async fn list_calendars(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    let calendars = state
        .calendar_service
        .list_accessible(auth_user.id, can_manage(&auth_user))
        .await?;
    Ok(Json(
        calendars.into_iter().map(|c| c.item).collect::<Vec<_>>(),
    ))
}

/// GET /api/calendars/events?from&to - events of every accessible calendar.
pub async fn list_all_events(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Query(window): Query<EventWindowQuery>,
) -> AppResult<impl IntoResponse> {
    let calendars = state
        .calendar_service
        .list_accessible(auth_user.id, can_manage(&auth_user))
        .await?;
    let res = state
        .calendar_service
        .list_events(&calendars, &window)
        .await?;
    Ok(Json(res))
}

/// GET /api/calendars/:id/events?from&to
pub async fn list_calendar_events(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(calendar_id): Path<Uuid>,
    Query(window): Query<EventWindowQuery>,
) -> AppResult<impl IntoResponse> {
    let cal = state
        .calendar_service
        .require_access(calendar_id, auth_user.id, can_manage(&auth_user), false)
        .await?;
    let res = state
        .calendar_service
        .list_events(std::slice::from_ref(&cal), &window)
        .await?;
    Ok(Json(res))
}

/// GET /api/calendars/:id/events/:uid?occurrenceStart= — one occurrence of a series, or the
/// first instance when `occurrenceStart` is omitted.
pub async fn get_event(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path((calendar_id, uid)): Path<(Uuid, String)>,
    Query(q): Query<GetEventQuery>,
) -> AppResult<impl IntoResponse> {
    let cal = state
        .calendar_service
        .require_access(calendar_id, auth_user.id, can_manage(&auth_user), false)
        .await?;
    let event = state
        .calendar_service
        .get_event(&cal, &uid, q.occurrence_start)
        .await?;
    Ok(Json(event))
}

/// POST /api/calendars/:id/events (write access)
pub async fn create_event(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(calendar_id): Path<Uuid>,
    Json(req): Json<UpsertEventRequest>,
) -> AppResult<impl IntoResponse> {
    let cal = state
        .calendar_service
        .require_access(calendar_id, auth_user.id, can_manage(&auth_user), true)
        .await?;
    let event = state.calendar_service.create_event(&cal, req).await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("calendar_event_created")
                .with_user(auth_user.id)
                .with_resource("calendar", calendar_id)
                // No summary/description: audit readers may lack access to this calendar.
                .with_details(json!({
                    "uid": event.uid,
                    "start_at": event.start_at,
                    "end_at": event.end_at,
                    "recurring": event.is_recurring,
                })),
        )
        .await?;

    Ok(Json(event))
}

/// PUT /api/calendars/:id/events/:uid (write access) - replace the event, or for a series apply
/// the edit with `scope` (`this` / `following` / `all`) at `occurrenceStart`.
pub async fn update_event(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path((calendar_id, uid)): Path<(Uuid, String)>,
    Json(req): Json<UpdateEventRequest>,
) -> AppResult<impl IntoResponse> {
    let cal = state
        .calendar_service
        .require_access(calendar_id, auth_user.id, can_manage(&auth_user), true)
        .await?;
    let scope = req.scope;
    let occurrence_start = req.occurrence_start;
    let event = state.calendar_service.update_event(&cal, &uid, req).await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("calendar_event_updated")
                .with_user(auth_user.id)
                .with_resource("calendar", calendar_id)
                // No summary/description: audit readers may lack access to this calendar.
                .with_details(json!({
                    "uid": uid,
                    "result_uid": event.uid,
                    "start_at": event.start_at,
                    "end_at": event.end_at,
                    "scope": scope,
                    "occurrence_start": occurrence_start,
                })),
        )
        .await?;

    Ok(Json(event))
}

/// DELETE /api/calendars/:id/events/:uid?scope=&occurrenceStart= (write access)
pub async fn delete_event(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path((calendar_id, uid)): Path<(Uuid, String)>,
    Query(q): Query<DeleteEventQuery>,
) -> AppResult<impl IntoResponse> {
    let cal = state
        .calendar_service
        .require_access(calendar_id, auth_user.id, can_manage(&auth_user), true)
        .await?;
    state.calendar_service.delete_event(&cal, &uid, &q).await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("calendar_event_deleted")
                .with_user(auth_user.id)
                .with_resource("calendar", calendar_id)
                .with_details(json!({
                    "uid": uid,
                    "scope": q.scope,
                    "occurrence_start": q.occurrence_start,
                })),
        )
        .await?;

    Ok(Json(json!({ "message": "Event deleted" })))
}

// ---- Admin: /api/admin/calendars (calendars:manage) ----

pub async fn list_calendars_admin(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, PERMISSION_MANAGE)?;
    Ok(Json(state.calendar_service.list_admin().await?))
}

pub async fn get_calendar_admin(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(calendar_id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, PERMISSION_MANAGE)?;
    Ok(Json(state.calendar_service.get_admin(calendar_id).await?))
}

pub async fn create_calendar(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Json(req): Json<CreateCalendarRequest>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, PERMISSION_MANAGE)?;
    let created = state.calendar_service.create(req, auth_user.id).await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("calendar_created")
                .with_user(auth_user.id)
                .with_resource("calendar", created.id)
                .with_details(json!({
                    "name": created.name,
                    "kind": created.kind,
                    "caldav_path": created.caldav_path,
                    "url_host": url_host(created.url.as_deref()),
                })),
        )
        .await?;

    Ok(Json(created))
}

pub async fn update_calendar(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(calendar_id): Path<Uuid>,
    Json(req): Json<UpdateCalendarRequest>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, PERMISSION_MANAGE)?;
    let updated = state.calendar_service.update(calendar_id, req).await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("calendar_updated")
                .with_user(auth_user.id)
                .with_resource("calendar", calendar_id)
                .with_details(json!({
                    "name": updated.name,
                    "kind": updated.kind,
                    "color": updated.color,
                    "icon": updated.icon,
                    "url_host": url_host(updated.url.as_deref()),
                })),
        )
        .await?;

    Ok(Json(updated))
}

pub async fn delete_calendar(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(calendar_id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, PERMISSION_MANAGE)?;
    let deleted = state.calendar_service.delete(calendar_id).await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("calendar_deleted")
                .with_user(auth_user.id)
                .with_resource("calendar", calendar_id)
                .with_details(json!({
                    "name": deleted.name,
                    "kind": deleted.kind,
                    "caldav_path": deleted.caldav_path,
                    "url_host": url_host(deleted.url.as_deref()),
                })),
        )
        .await?;

    Ok(Json(json!({ "message": "Calendar deleted" })))
}

/// POST /api/admin/calendars/:id/refresh - re-fetch an external calendar now.
pub async fn refresh_calendar(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(calendar_id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, PERMISSION_MANAGE)?;
    let refreshed = state.calendar_service.refresh(calendar_id).await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("calendar_refreshed")
                .with_user(auth_user.id)
                .with_resource("calendar", calendar_id)
                .with_details(json!({
                    "name": refreshed.name,
                    "fetched_at": refreshed.fetched_at,
                    "last_error": refreshed.last_error,
                })),
        )
        .await?;

    Ok(Json(refreshed))
}

/// PUT /api/admin/calendars/:id/access - replace the group access list.
pub async fn set_calendar_access(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(calendar_id): Path<Uuid>,
    Json(req): Json<SetCalendarAccessRequest>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, PERMISSION_MANAGE)?;
    let updated = state
        .calendar_service
        .set_group_access(calendar_id, req, auth_user.id)
        .await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("calendar_access_updated")
                .with_user(auth_user.id)
                .with_resource("calendar", calendar_id)
                .with_details(json!({
                    "groups": updated.groups.iter().map(|g| json!({
                        "group_id": g.group_id,
                        "group_name": g.group_name,
                        "access_level": g.access_level,
                    })).collect::<Vec<_>>(),
                })),
        )
        .await?;

    Ok(Json(updated))
}
