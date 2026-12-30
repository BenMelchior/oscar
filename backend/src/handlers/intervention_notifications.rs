use axum::{extract::State, response::IntoResponse, Extension, Json};
use serde_json::json;
use std::sync::Arc;

use crate::{
    error::AppResult,
    handlers::AppState,
    middleware::auth::{require_permission, AuthUser},
    models::CreateAuditLog,
    services::intervention_notifications::{
        PatchInterventionNotificationSettingsRequest, SUBSCRIBE_INTERVENTIONS_PERMISSION,
    },
};

/// GET /api/auth/me/intervention-notifications
pub async fn get_my_intervention_notifications(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, SUBSCRIBE_INTERVENTIONS_PERMISSION)?;

    let settings = state
        .intervention_notification_service
        .get_settings(auth_user.id)
        .await?;

    Ok(Json(settings))
}

/// PUT /api/auth/me/intervention-notifications
pub async fn put_my_intervention_notifications(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Json(req): Json<PatchInterventionNotificationSettingsRequest>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, SUBSCRIBE_INTERVENTIONS_PERMISSION)?;

    let settings = state
        .intervention_notification_service
        .patch_settings(auth_user.id, &req)
        .await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("intervention_notifications_updated")
                .with_user(auth_user.id)
                .with_resource("user", auth_user.id)
                .with_details(json!({
                    "subscriptionCount": req.subscriptions.len(),
                })),
        )
        .await?;

    Ok(Json(settings))
}
