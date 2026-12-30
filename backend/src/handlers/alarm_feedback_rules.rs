//! Admin CRUD for alarm-word rules that request the backup group (`alarm_feedback_rules:manage`).
//! See `services/alarm_feedback_rules.rs` for matching and validation.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    Extension, Json,
};
use serde_json::json;
use std::sync::Arc;
use uuid::Uuid;

use crate::{
    error::AppResult,
    handlers::AppState,
    middleware::auth::{require_permission, AuthUser},
    models::CreateAuditLog,
    services::alarm_feedback_rules::{
        AlarmFeedbackRule, CreateAlarmFeedbackRuleRequest, UpdateAlarmFeedbackRuleRequest,
        PERMISSION_MANAGE,
    },
};

fn audit_details(rule: &AlarmFeedbackRule) -> serde_json::Value {
    json!({
        "keyword": rule.keyword,
        "isActive": rule.is_active,
        "unitIds": rule.units.iter().map(|u| u.id).collect::<Vec<_>>(),
    })
}

pub async fn list_alarm_feedback_rules(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, PERMISSION_MANAGE)?;
    Ok(Json(state.alarm_feedback_rule_service.list().await?))
}

pub async fn create_alarm_feedback_rule(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Json(req): Json<CreateAlarmFeedbackRuleRequest>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, PERMISSION_MANAGE)?;
    let rule = state.alarm_feedback_rule_service.create(&req).await?;
    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("alarm_feedback_rule_created")
                .with_user(auth_user.id)
                .with_resource("alarm_feedback_rule", rule.id)
                .with_details(audit_details(&rule)),
        )
        .await?;
    Ok((StatusCode::CREATED, Json(rule)))
}

pub async fn update_alarm_feedback_rule(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(rule_id): Path<Uuid>,
    Json(req): Json<UpdateAlarmFeedbackRuleRequest>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, PERMISSION_MANAGE)?;
    let rule = state
        .alarm_feedback_rule_service
        .update(rule_id, &req)
        .await?;
    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("alarm_feedback_rule_updated")
                .with_user(auth_user.id)
                .with_resource("alarm_feedback_rule", rule.id)
                .with_details(audit_details(&rule)),
        )
        .await?;
    Ok(Json(rule))
}

pub async fn delete_alarm_feedback_rule(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(rule_id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, PERMISSION_MANAGE)?;
    let rule = state.alarm_feedback_rule_service.get(rule_id).await?;
    state.alarm_feedback_rule_service.delete(rule_id).await?;
    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("alarm_feedback_rule_deleted")
                .with_user(auth_user.id)
                .with_resource("alarm_feedback_rule", rule_id)
                .with_details(audit_details(&rule)),
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
