//! Activities with attendance surveys. Permission gates: `activities:manage` for every
//! mutation, `activities:view_all` / `activities:manage` for cross-group reads, plain members
//! see their own groups only. See `services/activities.rs` for the rules.

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Extension, Json,
};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;
use uuid::Uuid;

use crate::{
    error::{AppError, AppResult},
    handlers::AppState,
    middleware::auth::{require_permission, AuthUser},
    models::CreateAuditLog,
    services::activities::{
        self, ActivityDetail, ActivityListFilters, ActivityStatusFilter, CreateActivityRequest,
        CreateCategoryRequest, ParticipantState, SurveyAnswer, SurveyInvite, UpdateActivityRequest,
        UpdateCategoryRequest, Viewer, PERMISSION_MANAGE, PERMISSION_MANAGE_CATEGORIES,
        PERMISSION_VIEW_ALL,
    },
};

fn viewer_for(auth_user: &AuthUser) -> Viewer {
    Viewer {
        user_id: auth_user.id,
        privileged: auth_user.has_permission(PERMISSION_MANAGE)
            || auth_user.has_permission(PERMISSION_VIEW_ALL),
    }
}

async fn audit(state: &AppState, entry: CreateAuditLog) -> AppResult<()> {
    state.auth_service.create_audit_log(entry).await
}

// --- Categories -------------------------------------------------------------------------------

pub async fn list_activity_categories(
    State(state): State<Arc<AppState>>,
    Extension(_auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    Ok(Json(state.activity_service.list_categories().await?))
}

pub async fn create_activity_category(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Json(req): Json<CreateCategoryRequest>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, PERMISSION_MANAGE_CATEGORIES)?;
    let item = state.activity_service.create_category(&req).await?;
    audit(
        &state,
        CreateAuditLog::new("activity_category_created")
            .with_user(auth_user.id)
            .with_resource("activity_category", item.id)
            .with_details(json!({ "name": item.name })),
    )
    .await?;
    Ok((StatusCode::CREATED, Json(item)))
}

pub async fn update_activity_category(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(category_id): Path<Uuid>,
    Json(req): Json<UpdateCategoryRequest>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, PERMISSION_MANAGE_CATEGORIES)?;
    let item = state
        .activity_service
        .update_category(category_id, &req)
        .await?;
    audit(
        &state,
        CreateAuditLog::new("activity_category_updated")
            .with_user(auth_user.id)
            .with_resource("activity_category", item.id)
            .with_details(json!({
                "name": item.name,
                "isActive": item.is_active,
                "sortOrder": item.sort_order,
            })),
    )
    .await?;
    Ok(Json(item))
}

pub async fn delete_activity_category(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(category_id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, PERMISSION_MANAGE_CATEGORIES)?;
    state.activity_service.delete_category(category_id).await?;
    audit(
        &state,
        CreateAuditLog::new("activity_category_deleted")
            .with_user(auth_user.id)
            .with_resource("activity_category", category_id),
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

// --- Groups / own surveys ---------------------------------------------------------------------

pub async fn list_activity_groups(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    let groups = state
        .activity_service
        .list_groups_for(viewer_for(&auth_user))
        .await?;
    Ok(Json(groups))
}

pub async fn list_my_open_surveys(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    Ok(Json(
        state.activity_service.my_open_surveys(auth_user.id).await?,
    ))
}

// --- Activities -------------------------------------------------------------------------------

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ActivityListQuery {
    #[serde(default)]
    pub from: Option<DateTime<Utc>>,
    #[serde(default)]
    pub to: Option<DateTime<Utc>>,
    #[serde(default)]
    pub group_id: Option<Uuid>,
    #[serde(default)]
    pub category_id: Option<Uuid>,
    #[serde(default)]
    pub status: Option<ActivityStatusFilter>,
}

pub async fn list_activities(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Query(q): Query<ActivityListQuery>,
) -> AppResult<impl IntoResponse> {
    let (default_from, default_to) = activities::default_month_window(Utc::now())
        .ok_or_else(|| AppError::Internal("Failed to compute month window".into()))?;
    let filters = ActivityListFilters {
        from: q.from.unwrap_or(default_from),
        to: q.to.unwrap_or(default_to),
        group_id: q.group_id,
        category_id: q.category_id,
        status: q.status.unwrap_or_default(),
    };
    let items = state
        .activity_service
        .list_in_window(viewer_for(&auth_user), &filters)
        .await?;
    Ok(Json(items))
}

pub async fn create_activity(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Json(req): Json<CreateActivityRequest>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, PERMISSION_MANAGE)?;
    let detail = state
        .activity_service
        .create(req, auth_user.id, viewer_for(&auth_user))
        .await?;
    audit(
        &state,
        CreateAuditLog::new("activity_created")
            .with_user(auth_user.id)
            .with_resource("activity", detail.item.id)
            .with_details(json!({
                "categoryId": detail.item.category_id,
                "groupId": detail.item.group_id,
                "startAt": detail.item.start_at,
                "endAt": detail.item.end_at,
                "surveyOpensAt": detail.item.survey_opens_at,
                "calendarId": detail.calendar_id,
            })),
    )
    .await?;
    Ok((StatusCode::CREATED, Json(detail)))
}

pub async fn get_activity(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(activity_id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    let detail = state
        .activity_service
        .get_detail(activity_id, viewer_for(&auth_user))
        .await?;
    Ok(Json(detail))
}

pub async fn update_activity(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(activity_id): Path<Uuid>,
    Json(req): Json<UpdateActivityRequest>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, PERMISSION_MANAGE)?;
    let outcome = state
        .activity_service
        .update(activity_id, req, viewer_for(&auth_user))
        .await?;
    let detail = outcome.detail;
    audit(
        &state,
        CreateAuditLog::new("activity_updated")
            .with_user(auth_user.id)
            .with_resource("activity", activity_id)
            .with_details(json!({
                "categoryId": detail.item.category_id,
                "groupId": detail.item.group_id,
                "startAt": detail.item.start_at,
                "endAt": detail.item.end_at,
                "surveyOpensAt": detail.item.survey_opens_at,
                "surveyState": detail.item.survey_state,
                "calendarId": detail.calendar_id,
            })),
    )
    .await?;
    if outcome.survey_closed_by_change {
        audit(
            &state,
            CreateAuditLog::new("activity_survey_closed")
                .with_user(auth_user.id)
                .with_resource("activity", activity_id)
                .with_details(json!({ "trigger": "start_moved" })),
        )
        .await?;
    }
    Ok(Json(detail))
}

pub async fn delete_activity(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(activity_id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, PERMISSION_MANAGE)?;
    state.activity_service.delete(activity_id).await?;
    audit(
        &state,
        CreateAuditLog::new("activity_deleted")
            .with_user(auth_user.id)
            .with_resource("activity", activity_id),
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

// --- Attendance -------------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetParticipantRequest {
    pub state: ParticipantState,
}

pub async fn set_activity_participant(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path((activity_id, user_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<SetParticipantRequest>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, PERMISSION_MANAGE)?;
    let participant = state
        .activity_service
        .set_participant(activity_id, user_id, req.state, auth_user.id)
        .await?;
    audit(
        &state,
        CreateAuditLog::new("activity_participant_set")
            .with_user(auth_user.id)
            .with_resource("activity", activity_id)
            .with_details(json!({ "memberUserId": user_id, "state": req.state })),
    )
    .await?;
    Ok(Json(participant))
}

pub async fn delete_activity_participant(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path((activity_id, user_id)): Path<(Uuid, Uuid)>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, PERMISSION_MANAGE)?;
    state
        .activity_service
        .remove_participant(activity_id, user_id, auth_user.id)
        .await?;
    audit(
        &state,
        CreateAuditLog::new("activity_participant_removed")
            .with_user(auth_user.id)
            .with_resource("activity", activity_id)
            .with_details(json!({ "memberUserId": user_id })),
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

// --- Survey -----------------------------------------------------------------------------------

/// Mails and pushes for a freshly opened survey. Runs detached: a slow SMTP relay must not hold
/// the request, and a failed delivery is logged, never surfaced. Tokens are not logged.
pub fn deliver_survey_invites(
    state: Arc<AppState>,
    detail: &ActivityDetail,
    invites: Vec<SurveyInvite>,
) {
    let label = activities::activity_label(&detail.item.category_name, detail.item.start_at);
    let group_name = detail.item.group_name.clone();
    let start_label = activities::format_lux_datetime(detail.item.start_at);
    let end_label = activities::format_lux_datetime(detail.item.end_at);
    let closes_label = detail
        .item
        .survey_closes_at
        .map(activities::format_lux_datetime)
        .unwrap_or_default();
    let description = detail.item.description.clone();
    let activity_id = detail.item.id;

    tokio::spawn(async move {
        let user_ids: Vec<Uuid> = invites.iter().map(|invite| invite.user_id).collect();
        {
            let push = state.push_notification_service.clone();
            let label = label.clone();
            let group_name = group_name.clone();
            tokio::spawn(async move {
                push.send_activity_survey_opened(&label, &group_name, activity_id, &user_ids)
                    .await;
            });
        }
        for invite in invites {
            let Some(email) = invite.email.as_deref() else {
                continue;
            };
            if let Err(error) = state
                .mail_service
                .send_activity_survey_email(
                    email,
                    &invite.display_name,
                    &label,
                    &group_name,
                    &start_label,
                    &end_label,
                    description.as_deref(),
                    &closes_label,
                    activity_id,
                    &invite.present_token,
                    &invite.excused_token,
                )
                .await
            {
                tracing::error!(
                    user_id = %invite.user_id,
                    activity_id = %activity_id,
                    "Failed to send activity survey email: {}",
                    error
                );
            }
        }
    });
}

pub async fn open_activity_survey(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(activity_id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, PERMISSION_MANAGE)?;
    let (detail, invites) = state
        .activity_service
        .open_survey(activity_id, viewer_for(&auth_user))
        .await?;
    let invited = invites.len();
    // Mail and push go out before the audit write: the survey is already committed as open, so a
    // failed audit must not leave members without their links.
    deliver_survey_invites(state.clone(), &detail, invites);
    audit(
        &state,
        CreateAuditLog::new("activity_survey_opened")
            .with_user(auth_user.id)
            .with_resource("activity", activity_id)
            .with_details(json!({
                "trigger": "button",
                "invited": invited,
                "surveyClosesAt": detail.item.survey_closes_at,
            })),
    )
    .await?;
    Ok(Json(detail))
}

pub async fn close_activity_survey(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(activity_id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, PERMISSION_MANAGE)?;
    let detail = state
        .activity_service
        .close_survey(activity_id, viewer_for(&auth_user))
        .await?;
    audit(
        &state,
        CreateAuditLog::new("activity_survey_closed")
            .with_user(auth_user.id)
            .with_resource("activity", activity_id)
            .with_details(json!({ "trigger": "button" })),
    )
    .await?;
    Ok(Json(detail))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SurveyRespondRequest {
    pub answer: SurveyAnswer,
}

pub async fn respond_activity_survey(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(activity_id): Path<Uuid>,
    Json(req): Json<SurveyRespondRequest>,
) -> AppResult<impl IntoResponse> {
    let participant = state
        .activity_service
        .respond_in_app(activity_id, auth_user.id, req.answer)
        .await?;
    audit(
        &state,
        CreateAuditLog::new("activity_survey_response")
            .with_user(auth_user.id)
            .with_resource("activity", activity_id)
            .with_details(json!({ "answer": req.answer, "via": "app" })),
    )
    .await?;
    Ok(Json(participant))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SurveyTokenRequest {
    pub token: String,
}

/// Public, token-only. POST so mail scanners that prefetch links cannot answer for a member.
pub async fn respond_activity_survey_token(
    State(state): State<Arc<AppState>>,
    Json(req): Json<SurveyTokenRequest>,
) -> AppResult<Response> {
    let (result, member_id) = state
        .activity_service
        .respond_with_token(&req.token)
        .await?;
    audit(
        &state,
        CreateAuditLog::new("activity_survey_response")
            .with_user(member_id)
            .with_resource("activity", result.activity_id)
            .with_details(json!({ "answer": result.answer, "via": "token" })),
    )
    .await?;
    Ok(Json(result).into_response())
}

// --- Lifecycle --------------------------------------------------------------------------------

pub async fn close_activity(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(activity_id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, PERMISSION_MANAGE)?;
    let detail = state
        .activity_service
        .close_activity(activity_id, auth_user.id, viewer_for(&auth_user))
        .await?;
    audit(
        &state,
        CreateAuditLog::new("activity_closed")
            .with_user(auth_user.id)
            .with_resource("activity", activity_id),
    )
    .await?;
    Ok(Json(detail))
}

pub async fn reopen_activity(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(activity_id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, PERMISSION_MANAGE)?;
    let detail = state
        .activity_service
        .reopen_activity(activity_id, viewer_for(&auth_user))
        .await?;
    audit(
        &state,
        CreateAuditLog::new("activity_reopened")
            .with_user(auth_user.id)
            .with_resource("activity", activity_id),
    )
    .await?;
    Ok(Json(detail))
}
