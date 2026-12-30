use axum::{
    extract::{Path, Query, State},
    response::{IntoResponse, Response},
    Extension, Json,
};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use std::sync::Arc;
use uuid::Uuid;

use crate::{
    error::AppResult,
    handlers::AppState,
    middleware::auth::{require_any_permission, require_permission, AuthUser},
    services::internship_requests::NewInternshipRequest,
    services::{NotificationMessage, NotificationRecipient},
};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InternshipRequestListQuery {
    /// `trainee` | `preceptor`
    pub r#as: String,
    pub created_after: Option<DateTime<Utc>>,
    pub created_before: Option<DateTime<Utc>>,
    pub before: Option<DateTime<Utc>>,
    pub limit: Option<u32>,
}

pub async fn list_internship_requests(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Query(q): Query<InternshipRequestListQuery>,
) -> AppResult<Response> {
    let role = q.r#as.trim().to_lowercase();

    if role == "training" && (q.created_after.is_some() || q.before.is_some()) {
        require_any_permission(
            &auth_user,
            &[
                "internship_preceptor",
                "internship_shift_companion",
                "internship_requests:read_all",
            ],
        )?;
        let preceptor_filter = if auth_user.has_permission("internship_preceptor")
            || auth_user.has_permission("internship_requests:read_all")
        {
            None
        } else {
            Some(auth_user.id)
        };

        let (items, has_more) = if let Some(before) = q.before {
            let limit = q.limit.unwrap_or(25).clamp(1, 100);
            let mut fetched = state
                .internship_request_service
                .list_before_cursor(preceptor_filter, before, i64::from(limit + 1))
                .await?;
            let has_more = fetched.len() > limit as usize;
            fetched.truncate(limit as usize);
            (fetched, has_more)
        } else if let Some(created_after) = q.created_after {
            let items = state
                .internship_request_service
                .list_in_created_range(preceptor_filter, created_after, q.created_before)
                .await?;
            let has_more = state
                .internship_request_service
                .has_requests_before(preceptor_filter, created_after)
                .await?;
            (items, has_more)
        } else {
            return Err(crate::error::AppError::Validation(
                "Paginated training list requires 'createdAfter' or 'before'".into(),
            ));
        };

        return Ok(Json(serde_json::json!({
            "items": items,
            "hasMore": has_more,
        }))
        .into_response());
    }

    let items = match role.as_str() {
        "trainee" => {
            require_permission(&auth_user, "internship_requests:self")?;
            state
                .internship_request_service
                .list_for_trainee(auth_user.id)
                .await?
        }
        "preceptor" => {
            require_any_permission(
                &auth_user,
                &["internship_preceptor", "internship_shift_companion"],
            )?;
            state
                .internship_request_service
                .list_for_preceptor(auth_user.id)
                .await?
        }
        "training" => {
            require_any_permission(
                &auth_user,
                &[
                    "internship_preceptor",
                    "internship_shift_companion",
                    "internship_requests:read_all",
                ],
            )?;
            if auth_user.has_permission("internship_preceptor")
                || auth_user.has_permission("internship_requests:read_all")
            {
                state.internship_request_service.list_all().await?
            } else {
                state
                    .internship_request_service
                    .list_for_preceptor(auth_user.id)
                    .await?
            }
        }
        "all" => {
            require_permission(&auth_user, "internship_requests:read_all")?;
            state.internship_request_service.list_all().await?
        }
        _ => {
            return Err(crate::error::AppError::Validation(
                "Query 'as' must be 'trainee', 'preceptor', 'training', or 'all'".into(),
            ));
        }
    };
    Ok(Json(items).into_response())
}

pub async fn get_internship_request(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(request_id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    require_any_permission(
        &auth_user,
        &[
            "internship_requests:self",
            "internship_preceptor",
            "internship_shift_companion",
            "internship_requests:read_all",
        ],
    )?;
    let detail = state
        .internship_request_service
        .get_detail(request_id, &state.roster_service)
        .await?;

    // Being a preceptor is not enough: an evaluation is read by its trainee, its preceptor
    // and holders of internship_requests:read_all.
    let can_read_all = auth_user.has_permission("internship_requests:read_all");
    if !can_read_all
        && detail.head.trainee_user_id != auth_user.id
        && detail.head.preceptor_user_id != auth_user.id
    {
        return Err(crate::error::AppError::Forbidden(
            "You are not part of this request".into(),
        ));
    }

    Ok(Json(detail))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateInternshipRequestBody {
    pub member_internship_id: Uuid,
    #[serde(default)]
    pub capture_mode: Option<String>,
    #[serde(default)]
    pub shift_ids: Vec<Uuid>,
    #[serde(default)]
    pub alarm_ids: Vec<Uuid>,
    pub preceptor_user_id: Uuid,
    pub evaluation_point_ids: Vec<Uuid>,
}

/// Who wrote or decided which evaluation. Stars, comments and reasons stay out of the log.
async fn audit(
    state: &AppState,
    auth_user: &AuthUser,
    action: &str,
    request_id: Uuid,
    details: serde_json::Value,
) -> AppResult<()> {
    state
        .auth_service
        .create_audit_log(
            crate::models::CreateAuditLog::new(action)
                .with_user(auth_user.id)
                .with_resource("internship_request", request_id)
                .with_details(details),
        )
        .await?;
    Ok(())
}

pub async fn create_internship_request(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Json(body): Json<CreateInternshipRequestBody>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "internship_requests:self")?;
    let member_internship = state
        .internship_request_service
        .get_member_internship_for_user(auth_user.id, body.member_internship_id)
        .await?;
    let capture_mode = body.capture_mode.as_deref().unwrap_or("shifts");
    let id = state
        .internship_request_service
        .create_request(
            auth_user.id,
            NewInternshipRequest {
                member_internship_id: body.member_internship_id,
                capture_mode,
                shift_ids: &body.shift_ids,
                alarm_ids: &body.alarm_ids,
                preceptor_user_id: body.preceptor_user_id,
                evaluation_point_ids: &body.evaluation_point_ids,
            },
        )
        .await?;
    audit(
        &state,
        &auth_user,
        "internship_request_created",
        id,
        serde_json::json!({ "preceptorUserId": body.preceptor_user_id }),
    )
    .await?;

    state
        .push_notification_service
        .send_internship_request_created(
            &member_internship.internship_name,
            id,
            body.preceptor_user_id,
        )
        .await;

    state
        .notification_service
        .notify(NotificationMessage::InternshipRequestCreated {
            request_id: id,
            trainee_name: auth_user.name.clone(),
            internship_name: member_internship.internship_name.clone(),
            recipients: vec![NotificationRecipient {
                user_id: body.preceptor_user_id,
            }],
        });

    if let Ok(preceptor) = state
        .auth_service
        .get_user_by_id(body.preceptor_user_id)
        .await
    {
        if let Some(email) = preceptor.email.as_deref() {
            if let Err(error) = state
                .mail_service
                .send_internship_request_created_email(
                    email,
                    &preceptor.display_name(),
                    &auth_user.name,
                    &member_internship.internship_name,
                    id,
                )
                .await
            {
                tracing::error!(
                    "Failed to send internship request created email to preceptor: {}",
                    error
                );
            }
        }
    }

    Ok(Json(serde_json::json!({ "id": id })))
}

pub async fn list_my_active_member_internships(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "internship_requests:self")?;
    let items = state
        .internship_request_service
        .list_active_member_internships_for_user(auth_user.id)
        .await?;
    Ok(Json(items))
}

pub async fn list_my_member_internships(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "internship_requests:self")?;
    let items = state
        .internship_request_service
        .list_member_internships_for_user(auth_user.id)
        .await?;
    Ok(Json(items))
}

pub async fn get_my_member_internship_evaluation_stats(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(member_internship_id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "internship_requests:self")?;
    let stats = state
        .internship_request_service
        .list_evaluation_stats_for_member_internship(auth_user.id, member_internship_id)
        .await?;
    Ok(Json(stats))
}

pub async fn list_my_member_internship_evaluation_feedbacks(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path((member_internship_id, evaluation_point_id)): Path<(Uuid, Uuid)>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "internship_requests:self")?;
    let items = state
        .internship_request_service
        .list_evaluation_feedbacks_for_point(
            auth_user.id,
            member_internship_id,
            evaluation_point_id,
        )
        .await?;
    Ok(Json(items))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReservedShiftsQuery {
    pub member_internship_id: Option<Uuid>,
}

pub async fn list_reserved_shifts(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Query(q): Query<ReservedShiftsQuery>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "internship_requests:self")?;
    let shift_ids = state
        .internship_request_service
        .list_reserved_shift_ids_for_user(auth_user.id, q.member_internship_id)
        .await?;
    Ok(Json(serde_json::json!({ "shiftIds": shift_ids })))
}

pub async fn list_trainee_interventions(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "internship_requests:self")?;
    let items = state
        .internship_request_service
        .list_trainee_interventions(auth_user.id)
        .await?;
    Ok(Json(items))
}

pub async fn list_reserved_interventions(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Query(q): Query<ReservedShiftsQuery>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "internship_requests:self")?;
    let alarm_ids = state
        .internship_request_service
        .list_reserved_alarm_ids_for_user(auth_user.id, q.member_internship_id)
        .await?;
    Ok(Json(serde_json::json!({ "alarmIds": alarm_ids })))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveTemplatePointsQuery {
    pub member_internship_id: Uuid,
}

pub async fn list_active_template_points(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Query(q): Query<ActiveTemplatePointsQuery>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "internship_requests:self")?;
    let active = state
        .internship_request_service
        .get_member_internship_for_user(auth_user.id, q.member_internship_id)
        .await?;

    let points = state
        .internship_request_service
        .list_template_points_for_internship(active.internship_id)
        .await?;

    Ok(Json(points))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreceptorCandidatesQuery {
    /// Comma-separated roster shift UUIDs (same as new-request flow).
    pub shift_ids: String,
}

pub async fn list_preceptor_candidates(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Query(q): Query<PreceptorCandidatesQuery>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "internship_requests:self")?;
    let shift_ids: Vec<Uuid> = q
        .shift_ids
        .split(',')
        .filter_map(|s| Uuid::parse_str(s.trim()).ok())
        .collect();
    if shift_ids.is_empty() {
        return Err(crate::error::AppError::Validation(
            "shiftIds must contain at least one valid UUID".into(),
        ));
    }
    let items = state
        .internship_request_service
        .list_preceptor_candidates(auth_user.id, &shift_ids)
        .await?;
    Ok(Json(items))
}

pub async fn list_manual_evaluation_member_internships(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    require_any_permission(
        &auth_user,
        &["internship_preceptor", "internship_shift_companion"],
    )?;
    let items = state
        .auth_service
        .list_member_internships(Some("active"))
        .await?;
    Ok(Json(items))
}

pub async fn list_manual_evaluation_template_points(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(internship_id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    require_any_permission(
        &auth_user,
        &["internship_preceptor", "internship_shift_companion"],
    )?;
    let points = state
        .internship_request_service
        .list_template_points_for_internship(internship_id)
        .await?;
    Ok(Json(points))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvaluationEntry {
    pub evaluation_point_id: Uuid,
    pub stars: i16,
    pub comment: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompleteInternshipRequestBody {
    pub evaluations: Vec<EvaluationEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateManualTrainingEvaluationBody {
    pub member_internship_id: Uuid,
    pub evaluations: Vec<EvaluationEntry>,
}

pub async fn create_manual_training_evaluation(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Json(body): Json<CreateManualTrainingEvaluationBody>,
) -> AppResult<impl IntoResponse> {
    require_any_permission(
        &auth_user,
        &["internship_preceptor", "internship_shift_companion"],
    )?;

    let evals: Vec<(Uuid, i16, Option<String>)> = body
        .evaluations
        .into_iter()
        .map(|e| (e.evaluation_point_id, e.stars, e.comment))
        .collect();

    let request_id = state
        .internship_request_service
        .create_manual_training_evaluation(auth_user.id, body.member_internship_id, &evals)
        .await?;
    audit(
        &state,
        &auth_user,
        "internship_evaluation_created",
        request_id,
        serde_json::json!({
            "memberInternshipId": body.member_internship_id,
            "evaluations": evals.len(),
        }),
    )
    .await?;

    Ok(Json(serde_json::json!({ "id": request_id })))
}

pub async fn complete_internship_request(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(request_id): Path<Uuid>,
    Json(body): Json<CompleteInternshipRequestBody>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "internship_preceptor")?;
    let detail = state
        .internship_request_service
        .get_detail(request_id, &state.roster_service)
        .await?;
    if detail.head.preceptor_user_id != auth_user.id {
        return Err(crate::error::AppError::Forbidden(
            "Only the assigned preceptor can complete this request".into(),
        ));
    }
    if detail.head.status != "pending" {
        return Err(crate::error::AppError::Validation(
            "Request is not pending".into(),
        ));
    }

    let evals: Vec<(Uuid, i16, Option<String>)> = body
        .evaluations
        .into_iter()
        .map(|e| (e.evaluation_point_id, e.stars, e.comment))
        .collect();
    state
        .internship_request_service
        .complete_request(request_id, auth_user.id, &evals, &state.roster_service)
        .await?;
    audit(
        &state,
        &auth_user,
        "internship_request_completed",
        request_id,
        serde_json::json!({ "evaluations": evals.len() }),
    )
    .await?;

    let trainee_user_id = detail.head.trainee_user_id;
    let preceptor_name = detail.head.preceptor_display_name.clone();
    let internship_name = detail.head.internship_name.clone();

    state
        .push_notification_service
        .send_internship_request_completed(&internship_name, request_id, trainee_user_id)
        .await;

    state
        .notification_service
        .notify(NotificationMessage::InternshipRequestCompleted {
            request_id,
            preceptor_name: preceptor_name.clone(),
            internship_name: internship_name.clone(),
            recipients: vec![NotificationRecipient {
                user_id: trainee_user_id,
            }],
        });

    if let Ok(trainee) = state.auth_service.get_user_by_id(trainee_user_id).await {
        if let Some(email) = trainee.email.as_deref() {
            if let Err(error) = state
                .mail_service
                .send_internship_request_completed_email(
                    email,
                    &trainee.display_name(),
                    &preceptor_name,
                    &internship_name,
                    request_id,
                )
                .await
            {
                tracing::error!(
                    "Failed to send internship request completed email to trainee: {}",
                    error
                );
            }
        }
    }

    Ok(Json(serde_json::json!({ "ok": true })))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RejectInternshipRequestBody {
    pub reason: Option<String>,
}

pub async fn reject_internship_request(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(request_id): Path<Uuid>,
    Json(body): Json<RejectInternshipRequestBody>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "internship_preceptor")?;
    let detail = state
        .internship_request_service
        .get_detail(request_id, &state.roster_service)
        .await?;
    if detail.head.preceptor_user_id != auth_user.id {
        return Err(crate::error::AppError::Forbidden(
            "Only the assigned preceptor can reject this request".into(),
        ));
    }
    if detail.head.status != "pending" {
        return Err(crate::error::AppError::Validation(
            "Request is not pending".into(),
        ));
    }

    state
        .internship_request_service
        .reject_request(request_id, auth_user.id, body.reason.as_deref())
        .await?;
    audit(
        &state,
        &auth_user,
        "internship_request_rejected",
        request_id,
        serde_json::json!({}),
    )
    .await?;

    let trainee_user_id = detail.head.trainee_user_id;
    let preceptor_name = detail.head.preceptor_display_name.clone();
    let internship_name = detail.head.internship_name.clone();
    let rejection_reason = body.reason.clone();

    state
        .push_notification_service
        .send_internship_request_rejected(&internship_name, request_id, trainee_user_id)
        .await;

    state
        .notification_service
        .notify(NotificationMessage::InternshipRequestRejected {
            request_id,
            preceptor_name: preceptor_name.clone(),
            internship_name: internship_name.clone(),
            rejection_reason: rejection_reason.clone(),
            recipients: vec![NotificationRecipient {
                user_id: trainee_user_id,
            }],
        });

    if let Ok(trainee) = state.auth_service.get_user_by_id(trainee_user_id).await {
        if let Some(email) = trainee.email.as_deref() {
            if let Err(error) = state
                .mail_service
                .send_internship_request_rejected_email(
                    email,
                    &trainee.display_name(),
                    &preceptor_name,
                    &internship_name,
                    rejection_reason.as_deref(),
                    request_id,
                )
                .await
            {
                tracing::error!(
                    "Failed to send internship request rejected email to trainee: {}",
                    error
                );
            }
        }
    }

    Ok(Json(serde_json::json!({ "ok": true })))
}
