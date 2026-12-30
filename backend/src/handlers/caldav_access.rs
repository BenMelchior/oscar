//! Calendar apps (CalDAV) account endpoints: app passwords per device and the one-tap iOS
//! profile. Everything under `/api/auth/me/caldav` needs `calendars:caldav`; the profile download
//! is public and authorised by its single-use ticket. All of it answers 503 when
//! `CALDAV_ENABLED=false`.

use axum::{
    extract::{Extension, Path, State},
    http::{header, StatusCode},
    response::IntoResponse,
    Json,
};
use serde_json::json;
use std::sync::Arc;
use uuid::Uuid;

use crate::{
    error::{AppError, AppResult},
    handlers::AppState,
    middleware::auth::{require_permission, AuthUser},
    models::CreateAuditLog,
    services::caldav_access::{
        build_mobileconfig, CreateCalDavProfileTicketRequest, IssueCalDavAppPasswordRequest,
        MobileConfig, PERMISSION_CALDAV,
    },
};

fn require_caldav(state: &AppState, auth_user: &AuthUser) -> AppResult<()> {
    require_permission(auth_user, PERMISSION_CALDAV)?;
    state.caldav_access_service.require_enabled()
}

/// GET /api/auth/me/caldav — connection details and the active devices.
pub async fn get_caldav_account(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    require_caldav(&state, &auth_user)?;
    let account = state
        .caldav_access_service
        .account(auth_user.id, &auth_user.handle)
        .await?;
    Ok(Json(account))
}

/// POST /api/auth/me/caldav/app-passwords — plaintext returned once.
pub async fn issue_caldav_app_password(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Json(req): Json<IssueCalDavAppPasswordRequest>,
) -> AppResult<impl IntoResponse> {
    require_caldav(&state, &auth_user)?;
    let issued = state
        .caldav_access_service
        .issue(auth_user.id, &auth_user.handle, &req.name)
        .await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("caldav_app_password_issued")
                .with_user(auth_user.id)
                .with_resource("caldav_app_password", issued.app_password.id)
                .with_details(json!({
                    "id": issued.app_password.id,
                    "name": issued.app_password.name,
                    "via": "manual",
                })),
        )
        .await?;

    Ok((StatusCode::CREATED, Json(issued)))
}

/// DELETE /api/auth/me/caldav/app-passwords/:id — the device's next request fails with 401.
pub async fn revoke_caldav_app_password(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    require_caldav(&state, &auth_user)?;
    let name = state.caldav_access_service.revoke(auth_user.id, id).await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("caldav_app_password_revoked")
                .with_user(auth_user.id)
                .with_resource("caldav_app_password", id)
                .with_details(json!({ "id": id, "name": name })),
        )
        .await?;

    Ok(StatusCode::NO_CONTENT)
}

/// POST /api/auth/me/caldav/profile-tickets — a 10-minute, single-use download link for the
/// iOS/macOS configuration profile (opened in Safari, which hands it to Settings).
pub async fn create_caldav_profile_ticket(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Json(req): Json<CreateCalDavProfileTicketRequest>,
) -> AppResult<impl IntoResponse> {
    require_caldav(&state, &auth_user)?;
    let ticket = state
        .caldav_access_service
        .create_profile_ticket(auth_user.id, &req.name)
        .await?;
    Ok((StatusCode::CREATED, Json(ticket)))
}

/// GET /api/caldav-profile/:ticket — public; redeeming issues a password named after the ticket
/// and embeds it in the profile. Unknown, used and expired tickets are all 404.
pub async fn download_caldav_profile(
    State(state): State<Arc<AppState>>,
    Path(ticket): Path<String>,
) -> AppResult<impl IntoResponse> {
    let access = &state.caldav_access_service;
    access.require_enabled()?;
    let redeemed = access
        .redeem_profile_ticket(&ticket)
        .await?
        .ok_or_else(|| AppError::NotFound("Link expired or already used".into()))?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("caldav_app_password_issued")
                .with_user(redeemed.user_id)
                .with_resource("caldav_app_password", redeemed.app_password.id)
                .with_details(json!({
                    "id": redeemed.app_password.id,
                    "name": redeemed.app_password.name,
                    "via": "profile",
                })),
        )
        .await?;

    let profile = build_mobileconfig(&MobileConfig {
        public_url: access.public_url(),
        principal_url: &access.principal_url(redeemed.user_id),
        username: &redeemed.username,
        password: &redeemed.password,
        device_name: &redeemed.app_password.name,
        app_password_id: redeemed.app_password.id,
    });
    let profile = access.sign_profile(profile).await;
    Ok((
        [
            (header::CONTENT_TYPE, "application/x-apple-aspen-config"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"Oscar-Kalender.mobileconfig\"",
            ),
            (header::CACHE_CONTROL, "no-store"),
        ],
        profile,
    ))
}
