//! Admin endpoints: user management, entity (group) management, roles.

use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderName, StatusCode},
    response::IntoResponse,
    Extension, Json,
};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::Arc;
use uuid::Uuid;

use crate::{
    error::AppError,
    error::AppResult,
    handlers::AppState,
    middleware::auth::{require_any_permission, require_can_grant, require_permission, AuthUser},
    models::CreateAuditLog,
    services::auth::{AuditLogFilter, UpdateUser},
    services::lehrrettungswache::{
        CatalogExport, EvaluationPointCategoryListItem, EvaluationPointListItem,
        InternshipEvaluationPointItem, InternshipFields, InternshipListItem,
        MemberInternshipListItem,
    },
    services::vehicles::{
        CreateVehicleRequest, UpdateVehicleRequest,
        PERMISSION_ASSIGN_BACKUP_GROUP as VEHICLES_ASSIGN_BACKUP_GROUP,
        PERMISSION_MANAGE as VEHICLES_MANAGE, PERMISSION_READ as VEHICLES_READ,
    },
    services::{NotificationMessage, NotificationRecipient},
    validation::is_valid_email,
};

const PERM_INTERNSHIP_PRECEPTOR: &str = "internship_preceptor";

fn require_internships_read(auth_user: &AuthUser) -> Result<(), AppError> {
    require_any_permission(auth_user, &["internships:read", PERM_INTERNSHIP_PRECEPTOR])
}

fn require_member_internships_read(auth_user: &AuthUser) -> Result<(), AppError> {
    require_any_permission(
        auth_user,
        &["member_internships:read", PERM_INTERNSHIP_PRECEPTOR],
    )
}

fn require_member_internships_create(auth_user: &AuthUser) -> Result<(), AppError> {
    require_any_permission(
        auth_user,
        &["member_internships:create", PERM_INTERNSHIP_PRECEPTOR],
    )
}

fn require_member_internships_update(auth_user: &AuthUser) -> Result<(), AppError> {
    require_any_permission(
        auth_user,
        &["member_internships:update", PERM_INTERNSHIP_PRECEPTOR],
    )
}

fn require_evaluation_points_read(auth_user: &AuthUser) -> Result<(), AppError> {
    require_any_permission(
        auth_user,
        &["evaluation_points:read", PERM_INTERNSHIP_PRECEPTOR],
    )
}

fn require_evaluation_point_categories_read(auth_user: &AuthUser) -> Result<(), AppError> {
    require_any_permission(
        auth_user,
        &[
            "evaluation_point_categories:read",
            PERM_INTERNSHIP_PRECEPTOR,
        ],
    )
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListAuditLogsQuery {
    pub user_id: Option<Uuid>,
    /// `true` = only entries without a user (system events).
    pub system_only: Option<bool>,
    pub action: Option<String>,
    pub resource_type: Option<String>,
    pub resource_id: Option<Uuid>,
    pub ip_address: Option<String>,
    pub search: Option<String>,
    pub from: Option<chrono::DateTime<chrono::Utc>>,
    pub to: Option<chrono::DateTime<chrono::Utc>>,
    pub limit: Option<u32>,
    pub offset: Option<u32>,
}

impl ListAuditLogsQuery {
    fn into_filter(self, limit: u32, offset: u32) -> AuditLogFilter {
        let non_empty =
            |s: Option<String>| s.map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
        AuditLogFilter {
            user_id: self.user_id,
            system_only: self.system_only.unwrap_or(false),
            action: non_empty(self.action),
            resource_type: non_empty(self.resource_type),
            resource_id: self.resource_id,
            ip_address: non_empty(self.ip_address),
            search: non_empty(self.search),
            from: self.from,
            to: self.to,
            limit: i64::from(limit),
            offset: i64::from(offset),
        }
    }
}

/// Upper bound for one CSV export; the response says when it was cut off.
const AUDIT_EXPORT_MAX_ROWS: i64 = 50_000;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditLogListResponse {
    pub items: Vec<crate::services::auth::AuditLogListItem>,
    pub total: i64,
    pub limit: u32,
    pub offset: u32,
}

// ---- Users ----

/// GET /api/admin/users - List users (users:read, or Mitglieder only with users:activate)
pub async fn list_users(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    let users = if auth_user.has_permission("users:read") {
        state.auth_service.list_users().await?
    } else if auth_user.has_permission("users:activate") {
        state.auth_service.list_mitglieder_users().await?
    } else {
        return Err(AppError::Forbidden(
            "Missing required permission: users:read or users:activate".into(),
        ));
    };
    Ok(Json(users))
}

/// GET /api/admin/audit-logs - List audit logs (audit_logs:read)
pub async fn list_audit_logs(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Query(query): Query<ListAuditLogsQuery>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "audit_logs:read")?;

    let limit = query.limit.unwrap_or(50).clamp(1, 200);
    let offset = query.offset.unwrap_or(0);
    let filter = query.into_filter(limit, offset);

    let (items, total) = state.auth_service.list_audit_logs(&filter).await?;
    Ok(Json(AuditLogListResponse {
        items,
        total,
        limit,
        offset,
    }))
}

/// GET /api/admin/audit-logs/facets - Distinct actions, resource types and users for the
/// filter dropdowns (audit_logs:read)
pub async fn audit_log_facets(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "audit_logs:read")?;
    Ok(Json(state.auth_service.audit_log_facets().await?))
}

/// GET /api/admin/audit-logs/export - CSV of every entry matching the list filters
/// (audit_logs:read). Capped at `AUDIT_EXPORT_MAX_ROWS`; `X-Export-Truncated: true` when cut off.
pub async fn export_audit_logs(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Query(query): Query<ListAuditLogsQuery>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "audit_logs:read")?;

    let filter = query.into_filter(0, 0);
    let (items, truncated) = state
        .auth_service
        .export_audit_logs(&filter, AUDIT_EXPORT_MAX_ROWS)
        .await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("audit_logs_exported")
                .with_user(auth_user.id)
                .with_details(json!({
                    "rows": items.len(),
                    "truncated": truncated,
                    "filter": {
                        "userId": filter.user_id,
                        "systemOnly": filter.system_only,
                        "action": filter.action,
                        "resourceType": filter.resource_type,
                        "resourceId": filter.resource_id,
                        "ipAddress": filter.ip_address,
                        "search": filter.search,
                        "from": filter.from,
                        "to": filter.to,
                    },
                })),
        )
        .await?;

    let filename = format!(
        "attachment; filename=\"oscar-audit-{}.csv\"",
        chrono::Utc::now()
            .with_timezone(&chrono_tz::Europe::Luxembourg)
            .format("%Y%m%d-%H%M")
    );
    Ok((
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_string()),
            (header::CONTENT_DISPOSITION, filename),
            (header::CACHE_CONTROL, "no-store".to_string()),
            (
                HeaderName::from_static("x-export-truncated"),
                truncated.to_string(),
            ),
        ],
        crate::services::audit_csv::audit_logs_to_csv(&items),
    ))
}

/// GET /api/admin/users/:id/audit-logs - List user audit logs (audit_logs:read)
pub async fn list_user_audit_logs(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(user_id): Path<Uuid>,
    Query(query): Query<ListAuditLogsQuery>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "audit_logs:read")?;

    let limit = query.limit.unwrap_or(50).clamp(1, 200);
    let offset = query.offset.unwrap_or(0);
    let filter = AuditLogFilter {
        user_id: Some(user_id),
        ..query.into_filter(limit, offset)
    };

    let (items, total) = state.auth_service.list_audit_logs(&filter).await?;
    Ok(Json(AuditLogListResponse {
        items,
        total,
        limit,
        offset,
    }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateUserRequest {
    pub firstname: Option<String>,
    pub name: Option<String>,
    pub email: Option<String>,
    pub is_active: Option<bool>,
    pub deactivation_reason_preset: Option<String>,
    pub deactivation_reason: Option<String>,
}

/// PATCH /api/admin/users/:id - Update user (users:update or limited activation via users:activate)
pub async fn update_user(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(user_id): Path<Uuid>,
    Json(req): Json<UpdateUserRequest>,
) -> AppResult<impl IntoResponse> {
    let user_before = state.auth_service.get_user_by_id(user_id).await?;
    if state.auth_service.user_is_erased(user_id).await? {
        return Err(AppError::UserNotFound);
    }
    let activated_in_request = req.is_active == Some(true) && !user_before.is_active;
    let deactivated_in_request = req.is_active == Some(false) && user_before.is_active;
    let activation_only = activated_in_request && !auth_user.has_permission("users:update");

    // Editing an account (its email above all) is a way to sign in as it, so the target
    // must not hold more than the caller.
    require_can_grant(
        &auth_user,
        &state.auth_service.user_permission_names(user_id).await?,
    )?;

    let email_changed = req
        .email
        .as_deref()
        .is_some_and(|email| Some(email) != user_before.email.as_deref());

    if activation_only {
        if !auth_user.has_permission("users:activate") {
            return Err(AppError::Forbidden(
                "Missing required permission: users:activate".into(),
            ));
        }
        if deactivated_in_request
            || req.firstname.is_some()
            || req.name.is_some()
            || req.deactivation_reason_preset.is_some()
            || req.deactivation_reason.is_some()
            // An email may be supplied for an account that has none (roster import); replacing
            // an existing one would hand the account to whoever owns the new address.
            || (email_changed && user_before.email.is_some())
        {
            return Err(AppError::Forbidden(
                "users:activate only allows activating member accounts".into(),
            ));
        }
        if !state
            .auth_service
            .user_is_mitglieder_member(user_id)
            .await?
        {
            return Err(AppError::Forbidden(
                "Only members in the Mitglieder group can be activated with this permission".into(),
            ));
        }
    } else {
        require_permission(&auth_user, "users:update")?;
    }

    let activation_email = req.email.clone().or_else(|| user_before.email.clone());
    let deactivation_email = req.email.clone().or_else(|| user_before.email.clone());
    let deactivation_reason_preset = req
        .deactivation_reason_preset
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let deactivation_reason = req
        .deactivation_reason
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    if activated_in_request {
        let Some(candidate_email) = activation_email.as_deref() else {
            return Err(AppError::Validation(
                "Benutzer kann nur mit gueltiger E-Mail aktiviert werden.".to_string(),
            ));
        };
        if !is_valid_email(candidate_email) {
            return Err(AppError::Validation(
                "Benutzer kann nur mit gueltiger E-Mail aktiviert werden.".to_string(),
            ));
        }
    }

    if deactivated_in_request {
        if deactivation_reason_preset.is_none() && deactivation_reason.is_none() {
            return Err(AppError::Validation(
                "Benutzer kann nur mit Sperrgrund gesperrt werden.".to_string(),
            ));
        }
        let Some(candidate_email) = deactivation_email.as_deref() else {
            return Err(AppError::Validation(
                "Benutzer kann nur mit gueltiger E-Mail gesperrt werden.".to_string(),
            ));
        };
        if !is_valid_email(candidate_email) {
            return Err(AppError::Validation(
                "Benutzer kann nur mit gueltiger E-Mail gesperrt werden.".to_string(),
            ));
        }
    }

    let update = UpdateUser {
        firstname: req.firstname,
        name: req.name,
        email: req.email,
        is_active: req.is_active,
    };

    let user = state.auth_service.update_user(user_id, &update).await?;
    let activated = activated_in_request && user.is_active;
    let deactivated = deactivated_in_request && !user.is_active;

    if activated {
        if let Some(email) = &user.email {
            state
                .mail_service
                .send_activation_email(email, &user.display_name())
                .await?;
        }
    }

    if deactivated {
        if let Some(email) = &user.email {
            state
                .mail_service
                .send_account_locked_email(
                    email,
                    &user.display_name(),
                    deactivation_reason_preset.as_deref(),
                    deactivation_reason.as_deref(),
                )
                .await?;
        }
    }

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("user_updated")
                .with_user(auth_user.id)
                .with_resource("user", user_id)
                .with_details(json!({
                    "handle": user.handle,
                    "emailChanged": email_changed,
                    "activated": activated,
                    "deactivated": deactivated,
                    "deactivationReasonPreset": deactivation_reason_preset,
                    "deactivationReason": deactivation_reason,
                })),
        )
        .await?;

    let user_with_perms = state
        .auth_service
        .get_user_with_permissions(user.id)
        .await?;

    Ok(Json(UserResponse::from(&user_with_perms)))
}

/// DELETE /api/admin/users/:id - Erase a person's data on their request (users:delete).
///
/// The account becomes an anonymous placeholder: name, email, handle, memberships, tokens,
/// devices, avatar and the person's own internship evaluations are removed, while rosters,
/// alarm responses and attendance keep their counts (see `UserDataService::erase`).
pub async fn delete_user(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(user_id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "users:delete")?;
    if user_id == auth_user.id {
        return Err(AppError::Validation(
            "Das eigene Konto kann nicht geloescht werden.".into(),
        ));
    }
    let target_permissions = state.auth_service.user_permission_names(user_id).await?;
    require_can_grant(&auth_user, &target_permissions)?;
    if state.auth_service.is_last_administrator(user_id).await? {
        return Err(AppError::Validation(
            "Der letzte Administrator kann nicht geloescht werden.".into(),
        ));
    }

    // Devices are removed with the account; nothing is pushed or mailed to the person.
    state.user_data_service.erase(user_id).await?;

    // Written after the erasure, so it survives the scrub of the account's audit details.
    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("user_deleted")
                .with_user(auth_user.id)
                .with_resource("user", user_id),
        )
        .await?;

    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Deserialize)]
pub struct AssignGroupRoleRequest {
    pub role: String,
}

/// POST /api/admin/groups/:id/roles - Assign role to group (groups:manage_roles)
pub async fn assign_group_role(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(group_id): Path<Uuid>,
    Json(req): Json<AssignGroupRoleRequest>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "groups:manage_roles")?;
    require_can_grant(
        &auth_user,
        &state.auth_service.role_permission_names(&req.role).await?,
    )?;

    state
        .auth_service
        .assign_role_to_group(group_id, &req.role)
        .await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("group_role_assigned")
                .with_user(auth_user.id)
                .with_resource("group", group_id)
                .with_details(json!({"role": req.role})),
        )
        .await?;

    Ok(Json(
        serde_json::json!({"message": "Role assigned to group"}),
    ))
}

/// DELETE /api/admin/groups/:id/roles/:role - Remove role from group (groups:manage_roles)
pub async fn remove_group_role(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path((group_id, role)): Path<(Uuid, String)>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "groups:manage_roles")?;
    require_can_grant(
        &auth_user,
        &state.auth_service.role_permission_names(&role).await?,
    )?;

    state
        .auth_service
        .remove_role_from_group(group_id, &role)
        .await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("group_role_removed")
                .with_user(auth_user.id)
                .with_resource("group", group_id)
                .with_details(json!({"role": role})),
        )
        .await?;

    Ok(Json(
        serde_json::json!({"message": "Role removed from group"}),
    ))
}

#[derive(Debug, Deserialize)]
pub struct AssignEntityRequest {
    pub entity_id: Uuid,
}

/// POST /api/admin/users/:id/entities - Assign user to entity (entities:manage_users)
pub async fn assign_user_entity(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(user_id): Path<Uuid>,
    Json(req): Json<AssignEntityRequest>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "entities:manage_users")?;

    state
        .auth_service
        .assign_user_to_entity(user_id, req.entity_id)
        .await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("user_entity_assigned")
                .with_user(auth_user.id)
                .with_resource("user", user_id)
                .with_details(json!({"entity_id": req.entity_id})),
        )
        .await?;

    Ok(Json(
        serde_json::json!({"message": "User assigned to entity"}),
    ))
}

/// DELETE /api/admin/users/:id/entities/:entity_id - Remove user from entity (entities:manage_users)
pub async fn remove_user_entity(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path((user_id, entity_id)): Path<(Uuid, Uuid)>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "entities:manage_users")?;

    state
        .auth_service
        .remove_user_from_entity(user_id, entity_id)
        .await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("user_entity_removed")
                .with_user(auth_user.id)
                .with_resource("user", user_id)
                .with_details(json!({"entity_id": entity_id})),
        )
        .await?;

    Ok(Json(
        serde_json::json!({"message": "User removed from entity"}),
    ))
}

// ---- Entities ----

/// GET /api/admin/entities - List all entities (entities:read)
pub async fn list_entities(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "entities:read")?;

    let entities = state.auth_service.list_entities().await?;
    Ok(Json(entities))
}

#[derive(Debug, Serialize)]
pub struct EntityResponse {
    pub id: Uuid,
    pub name: String,
    #[serde(rename = "createdAt")]
    pub created_at: String,
}

#[derive(Debug, Deserialize)]
pub struct UpdateEntityRequest {
    pub name: String,
}

/// PATCH /api/admin/entities/:id - Update entity (entities:update)
pub async fn update_entity(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(entity_id): Path<Uuid>,
    Json(req): Json<UpdateEntityRequest>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "entities:update")?;

    let entity = state
        .auth_service
        .update_entity(entity_id, &req.name)
        .await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("entity_updated")
                .with_user(auth_user.id)
                .with_resource("entity", entity_id)
                .with_details(json!({"name": entity.name})),
        )
        .await?;

    Ok(Json(EntityResponse {
        id: entity.id,
        name: entity.name,
        created_at: entity.created_at.to_rfc3339(),
    }))
}

/// POST /api/admin/entities/:id/primary - Set entity as primary (entities:update)
pub async fn set_primary_entity(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(entity_id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "entities:update")?;

    let entity = state.auth_service.set_primary_entity(entity_id).await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("entity_set_primary")
                .with_user(auth_user.id)
                .with_resource("entity", entity_id)
                .with_details(json!({"name": entity.name})),
        )
        .await?;

    Ok(Json(EntityResponse {
        id: entity.id,
        name: entity.name,
        created_at: entity.created_at.to_rfc3339(),
    }))
}

/// DELETE /api/admin/entities/:id - Delete entity (entities:delete)
pub async fn delete_entity(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(entity_id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "entities:delete")?;

    let entity = state.auth_service.get_entity_by_id(entity_id).await?;

    state.auth_service.delete_entity(entity_id).await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("entity_deleted")
                .with_user(auth_user.id)
                .with_resource("entity", entity_id)
                .with_details(json!({"name": entity.name})),
        )
        .await?;

    Ok(Json(serde_json::json!({"message": "Entity deleted"})))
}

/// GET /api/admin/entities/:id/users - List users in entity (entities:read)
pub async fn list_entity_users(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(entity_id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "entities:read")?;

    let _ = state.auth_service.get_entity_by_id(entity_id).await?;
    let users = state.auth_service.list_entity_users(entity_id).await?;
    Ok(Json(users))
}

/// POST /api/admin/entities/:id/users - Add user to entity (entities:manage_users)
#[derive(Debug, Deserialize)]
pub struct AddEntityUserRequest {
    pub user_id: Uuid,
}

pub async fn add_entity_user(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(entity_id): Path<Uuid>,
    Json(req): Json<AddEntityUserRequest>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "entities:manage_users")?;

    let _ = state.auth_service.get_entity_by_id(entity_id).await?;

    state
        .auth_service
        .assign_user_to_entity(req.user_id, entity_id)
        .await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("entity_user_added")
                .with_user(auth_user.id)
                .with_resource("entity", entity_id)
                .with_details(json!({"user_id": req.user_id})),
        )
        .await?;

    Ok(Json(serde_json::json!({"message": "User added to entity"})))
}

/// DELETE /api/admin/entities/:id/users/:user_id - Remove user from entity
pub async fn remove_entity_user(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path((entity_id, user_id)): Path<(Uuid, Uuid)>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "entities:manage_users")?;

    let _ = state.auth_service.get_entity_by_id(entity_id).await?;

    state
        .auth_service
        .remove_user_from_entity(user_id, entity_id)
        .await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("entity_user_removed")
                .with_user(auth_user.id)
                .with_resource("entity", entity_id)
                .with_details(json!({"user_id": user_id})),
        )
        .await?;

    Ok(Json(
        serde_json::json!({"message": "User removed from entity"}),
    ))
}

// ---- Groups ----

/// GET /api/admin/groups - List all groups (groups:read)
pub async fn list_groups(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "groups:read")?;

    let groups = state.auth_service.list_groups().await?;
    Ok(Json(groups))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateGroupRequest {
    pub name: String,
    pub description: Option<String>,
    #[serde(default)]
    pub parent_id: Option<Uuid>,
}

/// POST /api/admin/groups - Create group (groups:create)
pub async fn create_group(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Json(req): Json<CreateGroupRequest>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "groups:create")?;

    let group = state
        .auth_service
        .create_group(&req.name, req.description.as_deref(), req.parent_id)
        .await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("group_created")
                .with_user(auth_user.id)
                .with_resource("group", group.id)
                .with_details(json!({"name": group.name, "parent_id": group.parent_id})),
        )
        .await?;

    let item = state.auth_service.get_group_list_item(group.id).await?;
    Ok(Json(item))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateGroupRequest {
    pub name: String,
    pub description: Option<String>,
    /// Omitted: keep parent. `null`: move to root. UUID: new parent.
    #[serde(default)]
    pub parent_id: Option<Option<Uuid>>,
}

/// PATCH /api/admin/groups/:id - Update group (groups:update)
pub async fn update_group(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(group_id): Path<Uuid>,
    Json(req): Json<UpdateGroupRequest>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "groups:update")?;

    let group = state
        .auth_service
        .update_group(
            group_id,
            &req.name,
            req.description.as_deref(),
            req.parent_id,
        )
        .await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("group_updated")
                .with_user(auth_user.id)
                .with_resource("group", group_id)
                .with_details(json!({"name": group.name, "parent_id": group.parent_id})),
        )
        .await?;

    let item = state.auth_service.get_group_list_item(group.id).await?;
    Ok(Json(item))
}

/// DELETE /api/admin/groups/:id - Delete group (groups:delete)
pub async fn delete_group(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(group_id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "groups:delete")?;

    let group = state.auth_service.get_group_by_id(group_id).await?;

    state.auth_service.delete_group(group_id).await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("group_deleted")
                .with_user(auth_user.id)
                .with_resource("group", group_id)
                .with_details(json!({"name": group.name})),
        )
        .await?;

    Ok(Json(serde_json::json!({"message": "Group deleted"})))
}

/// GET /api/admin/groups/:id/users - List users in group (groups:read)
pub async fn list_group_users(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(group_id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "groups:read")?;

    let users = state.auth_service.list_group_users(group_id).await?;
    Ok(Json(users))
}

#[derive(Debug, Deserialize)]
pub struct AddGroupUserRequest {
    pub user_id: Uuid,
}

/// POST /api/admin/groups/:id/users - Add user to group (groups:manage_users)
pub async fn add_group_user(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(group_id): Path<Uuid>,
    Json(req): Json<AddGroupUserRequest>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "groups:manage_users")?;

    let _ = state.auth_service.get_group_by_id(group_id).await?;
    require_can_grant(
        &auth_user,
        &state.auth_service.group_permission_names(group_id).await?,
    )?;

    state
        .auth_service
        .add_user_to_group(req.user_id, group_id)
        .await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("group_user_added")
                .with_user(auth_user.id)
                .with_resource("group", group_id)
                .with_details(json!({"user_id": req.user_id})),
        )
        .await?;

    Ok(Json(serde_json::json!({"message": "User added to group"})))
}

/// DELETE /api/admin/groups/:id/users/:user_id - Remove user from group
pub async fn remove_group_user(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path((group_id, user_id)): Path<(Uuid, Uuid)>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "groups:manage_users")?;

    let _ = state.auth_service.get_group_by_id(group_id).await?;
    require_can_grant(
        &auth_user,
        &state.auth_service.group_permission_names(group_id).await?,
    )?;

    state
        .auth_service
        .remove_user_from_group(user_id, group_id)
        .await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("group_user_removed")
                .with_user(auth_user.id)
                .with_resource("group", group_id)
                .with_details(json!({"user_id": user_id})),
        )
        .await?;

    Ok(Json(
        serde_json::json!({"message": "User removed from group"}),
    ))
}

// ---- Roles ----

/// GET /api/admin/roles - List all roles (roles:read)
pub async fn list_roles(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "roles:read")?;

    let roles = state.auth_service.list_roles().await?;
    Ok(Json(roles))
}

/// GET /api/admin/permissions - List all permissions (roles:read)
pub async fn list_permissions(
    State(_state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "roles:read")?;

    let permissions = _state.auth_service.list_permissions().await?;
    Ok(Json(permissions))
}

#[derive(Debug, Deserialize)]
pub struct CreateRoleRequest {
    pub name: String,
    pub description: Option<String>,
}

/// POST /api/admin/roles - Create role (roles:create)
pub async fn create_role(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Json(req): Json<CreateRoleRequest>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "roles:create")?;

    let role = state
        .auth_service
        .create_role(&req.name, req.description.as_deref())
        .await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("role_created")
                .with_user(auth_user.id)
                .with_resource("role", role.id)
                .with_details(json!({"name": role.name})),
        )
        .await?;

    Ok(Json(role))
}

#[derive(Debug, Deserialize)]
pub struct UpdateRoleRequest {
    pub name: Option<String>,
    pub description: Option<String>,
}

/// PATCH /api/admin/roles/:id - Update role (roles:update)
pub async fn update_role(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(role_id): Path<Uuid>,
    Json(req): Json<UpdateRoleRequest>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "roles:update")?;

    let role = state
        .auth_service
        .update_role(
            role_id,
            req.name.as_deref(),
            req.description.as_deref(),
            auth_user.is_admin(),
        )
        .await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("role_updated")
                .with_user(auth_user.id)
                .with_resource("role", role_id)
                .with_details(json!({"name": role.name})),
        )
        .await?;

    Ok(Json(role))
}

/// DELETE /api/admin/roles/:id - Delete role (roles:delete)
pub async fn delete_role(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(role_id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "roles:delete")?;

    state
        .auth_service
        .delete_role(role_id, auth_user.is_admin())
        .await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("role_deleted")
                .with_user(auth_user.id)
                .with_resource("role", role_id)
                .with_details(json!({})),
        )
        .await?;

    Ok(Json(serde_json::json!({"message": "Role deleted"})))
}

#[derive(Debug, Deserialize)]
pub struct AddRolePermissionRequest {
    pub permission: String,
}

/// POST /api/admin/roles/:id/permissions - Add permission to role (roles:manage_permissions)
pub async fn add_role_permission(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(role_id): Path<Uuid>,
    Json(req): Json<AddRolePermissionRequest>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "roles:manage_permissions")?;
    require_can_grant(&auth_user, std::slice::from_ref(&req.permission))?;

    state
        .auth_service
        .add_role_permission(role_id, &req.permission, auth_user.is_admin())
        .await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("role_permission_added")
                .with_user(auth_user.id)
                .with_resource("role", role_id)
                .with_details(json!({"permission": req.permission})),
        )
        .await?;

    Ok(Json(serde_json::json!({"message": "Permission added"})))
}

#[derive(Debug, Deserialize)]
pub struct RemoveRolePermissionRequest {
    pub permission: String,
}

/// DELETE /api/admin/roles/:id/permissions - Remove permission from role (roles:manage_permissions)
pub async fn remove_role_permission(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(role_id): Path<Uuid>,
    Json(req): Json<RemoveRolePermissionRequest>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "roles:manage_permissions")?;

    state
        .auth_service
        .remove_role_permission(role_id, &req.permission, auth_user.is_admin())
        .await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("role_permission_removed")
                .with_user(auth_user.id)
                .with_resource("role", role_id)
                .with_details(json!({"permission": req.permission})),
        )
        .await?;

    Ok(Json(serde_json::json!({"message": "Permission removed"})))
}

// ---- Lehrrettungswache ----

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberInternshipListQuery {
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateMemberInternshipRequest {
    pub user_id: Uuid,
    pub internship_id: Uuid,
    pub main_preceptor_user_id: Uuid,
    pub started_at: NaiveDate,
    pub completed_at: Option<NaiveDate>,
    pub status: String,
    #[serde(default)]
    pub send_email: bool,
}

pub async fn list_member_internships(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Query(query): Query<MemberInternshipListQuery>,
) -> AppResult<impl IntoResponse> {
    require_member_internships_read(&auth_user)?;
    let items: Vec<MemberInternshipListItem> = state
        .auth_service
        .list_member_internships(query.status.as_deref())
        .await?;
    Ok(Json(items))
}

pub async fn create_member_internship(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Json(req): Json<CreateMemberInternshipRequest>,
) -> AppResult<impl IntoResponse> {
    require_member_internships_create(&auth_user)?;
    let item = state
        .auth_service
        .create_member_internship(
            req.user_id,
            req.internship_id,
            req.main_preceptor_user_id,
            req.started_at,
            req.completed_at,
            &req.status,
        )
        .await?;

    let member_user_id = item.inner.user_id;
    let preceptor_name = item.inner.main_preceptor_display_name.clone();
    let preceptor_email = if let Some(preceptor_user_id) = item.inner.main_preceptor_user_id {
        state
            .auth_service
            .get_user_by_id(preceptor_user_id)
            .await
            .ok()
            .and_then(|user| user.email)
    } else {
        None
    };

    state
        .push_notification_service
        .send_member_internship_assigned(&item.inner.internship_name, item.inner.id, member_user_id)
        .await;

    state
        .notification_service
        .notify(NotificationMessage::MemberInternshipAssigned {
            member_internship_id: item.inner.id,
            internship_name: item.inner.internship_name.clone(),
            preceptor_name: preceptor_name
                .clone()
                .unwrap_or_else(|| "Praxisbegleiter".into()),
            preceptor_email: preceptor_email.clone(),
            recipients: vec![NotificationRecipient {
                user_id: member_user_id,
            }],
        });

    if req.send_email {
        if let Ok(member) = state.auth_service.get_user_by_id(member_user_id).await {
            if let Some(email) = member.email.as_deref() {
                if let Err(error) = state
                    .mail_service
                    .send_member_internship_assigned_email(
                        email,
                        &member.display_name(),
                        &item.inner.internship_name,
                        preceptor_name.as_deref().unwrap_or("Praxisbegleiter"),
                        preceptor_email.as_deref(),
                        item.inner.id,
                    )
                    .await
                {
                    tracing::error!("Failed to send member internship assigned email: {}", error);
                }
            }
        }
    }

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("member_internship_created")
                .with_user(auth_user.id)
                .with_resource("member_internship", item.inner.id)
                .with_details(json!({
                    "user_id": item.inner.user_id,
                    "internship_id": item.inner.internship_id,
                    "main_preceptor_user_id": item.inner.main_preceptor_user_id,
                    "started_at": item.inner.started_at,
                    "completed_at": item.inner.completed_at,
                    "status": item.inner.status,
                    "send_email": req.send_email
                })),
        )
        .await?;

    Ok(Json(item))
}

pub async fn get_member_internship(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(member_internship_id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    require_member_internships_read(&auth_user)?;
    let item = state
        .auth_service
        .get_member_internship(member_internship_id)
        .await?;
    Ok(Json(item))
}

pub async fn get_member_internship_evaluation_stats(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(member_internship_id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    require_member_internships_read(&auth_user)?;
    let stats = state
        .internship_request_service
        .list_evaluation_stats_for_member_internship_by_id(member_internship_id)
        .await?;
    Ok(Json(stats))
}

pub async fn list_member_internship_evaluation_feedbacks(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path((member_internship_id, evaluation_point_id)): Path<(Uuid, Uuid)>,
) -> AppResult<impl IntoResponse> {
    require_member_internships_read(&auth_user)?;
    let items = state
        .internship_request_service
        .list_evaluation_feedbacks_for_point_by_id(member_internship_id, evaluation_point_id)
        .await?;
    Ok(Json(items))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateMemberInternshipRequest {
    pub main_preceptor_user_id: Uuid,
    pub started_at: NaiveDate,
    pub completed_at: Option<NaiveDate>,
    pub status: String,
}

pub async fn update_member_internship(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(member_internship_id): Path<Uuid>,
    Json(req): Json<UpdateMemberInternshipRequest>,
) -> AppResult<impl IntoResponse> {
    require_member_internships_update(&auth_user)?;
    let item = state
        .auth_service
        .update_member_internship(
            member_internship_id,
            req.main_preceptor_user_id,
            req.started_at,
            req.completed_at,
            &req.status,
        )
        .await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("member_internship_updated")
                .with_user(auth_user.id)
                .with_resource("member_internship", item.inner.id)
                .with_details(json!({
                    "internship_id": item.inner.internship_id,
                    "started_at": item.inner.started_at,
                    "completed_at": item.inner.completed_at,
                    "status": item.inner.status
                })),
        )
        .await?;

    Ok(Json(item))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddMemberInternshipProlongationRequest {
    pub standby_hours: i32,
    #[serde(default)]
    pub incidents: i32,
}

pub async fn add_member_internship_prolongation(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(member_internship_id): Path<Uuid>,
    Json(req): Json<AddMemberInternshipProlongationRequest>,
) -> AppResult<impl IntoResponse> {
    require_member_internships_update(&auth_user)?;
    let item = state
        .auth_service
        .add_member_internship_prolongation(member_internship_id, req.standby_hours, req.incidents)
        .await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("member_internship_prolongation_added")
                .with_user(auth_user.id)
                .with_resource("member_internship", item.inner.id)
                .with_details(json!({
                    "standby_hours": req.standby_hours,
                    "incidents": req.incidents
                })),
        )
        .await?;

    Ok(Json(item))
}

pub async fn remove_member_internship_prolongation(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path((member_internship_id, prolongation_id)): Path<(Uuid, Uuid)>,
) -> AppResult<impl IntoResponse> {
    require_member_internships_update(&auth_user)?;
    let item = state
        .auth_service
        .remove_member_internship_prolongation(member_internship_id, prolongation_id)
        .await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("member_internship_prolongation_removed")
                .with_user(auth_user.id)
                .with_resource("member_internship", item.inner.id)
                .with_details(json!({ "prolongation_id": prolongation_id })),
        )
        .await?;

    Ok(Json(item))
}

pub async fn export_lehrrettungswache_catalog(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "lehrrettungswache:export")?;
    let export = state.auth_service.export_catalog().await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("lehrrettungswache_catalog_exported")
                .with_user(auth_user.id)
                .with_details(json!({
                    "categories": export.categories.len(),
                    "evaluation_points": export.evaluation_points.len(),
                    "internships": export.internships.len()
                })),
        )
        .await?;

    Ok(Json(export))
}

pub async fn import_lehrrettungswache_catalog(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Json(req): Json<CatalogExport>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "lehrrettungswache:import")?;
    let result = state.auth_service.import_catalog(&req).await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("lehrrettungswache_catalog_imported")
                .with_user(auth_user.id)
                .with_details(json!({
                    "categories_created": result.categories_created,
                    "categories_skipped": result.categories_skipped,
                    "evaluation_points_created": result.evaluation_points_created,
                    "evaluation_points_skipped": result.evaluation_points_skipped,
                    "internships_created": result.internships_created,
                    "internships_updated": result.internships_updated,
                    "assignments_upserted": result.assignments_upserted
                })),
        )
        .await?;

    Ok(Json(result))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InternshipUpsertRequest {
    pub name: String,
    pub description: Option<String>,
    #[serde(default = "default_true")]
    pub track_standby_hours: bool,
    #[serde(default)]
    pub track_incidents: bool,
    pub standby_hours: Option<i32>,
    pub standby_hours_extension: Option<i32>,
    pub incidents: Option<i32>,
    pub incidents_extension: Option<i32>,
}

impl InternshipUpsertRequest {
    fn fields(&self) -> InternshipFields<'_> {
        InternshipFields {
            name: &self.name,
            description: self.description.as_deref(),
            track_standby_hours: self.track_standby_hours,
            track_incidents: self.track_incidents,
            standby_hours: self.standby_hours,
            standby_hours_extension: self.standby_hours_extension,
            incidents: self.incidents,
            incidents_extension: self.incidents_extension,
        }
    }
}

fn default_true() -> bool {
    true
}

pub async fn list_internships(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    require_internships_read(&auth_user)?;
    let items: Vec<InternshipListItem> = state.auth_service.list_internships().await?;
    Ok(Json(items))
}

pub async fn create_internship(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Json(req): Json<InternshipUpsertRequest>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "internships:create")?;
    let item = state.auth_service.create_internship(req.fields()).await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("internship_created")
                .with_user(auth_user.id)
                .with_resource("internship", item.id)
                .with_details(json!({
                    "name": item.name,
                    "track_standby_hours": item.track_standby_hours,
                    "track_incidents": item.track_incidents,
                    "standby_hours": item.standby_hours,
                    "standby_hours_extension": item.standby_hours_extension,
                    "incidents": item.incidents,
                    "incidents_extension": item.incidents_extension
                })),
        )
        .await?;

    Ok(Json(item))
}

pub async fn update_internship(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(internship_id): Path<Uuid>,
    Json(req): Json<InternshipUpsertRequest>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "internships:update")?;
    let item = state
        .auth_service
        .update_internship(internship_id, req.fields())
        .await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("internship_updated")
                .with_user(auth_user.id)
                .with_resource("internship", internship_id)
                .with_details(json!({
                    "name": item.name,
                    "track_standby_hours": item.track_standby_hours,
                    "track_incidents": item.track_incidents,
                    "standby_hours": item.standby_hours,
                    "standby_hours_extension": item.standby_hours_extension,
                    "incidents": item.incidents,
                    "incidents_extension": item.incidents_extension
                })),
        )
        .await?;

    Ok(Json(item))
}

pub async fn delete_internship(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(internship_id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "internships:delete")?;
    state.auth_service.delete_internship(internship_id).await?;
    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("internship_deleted")
                .with_user(auth_user.id)
                .with_resource("internship", internship_id)
                .with_details(json!({})),
        )
        .await?;
    Ok(Json(serde_json::json!({ "message": "Internship deleted" })))
}

#[derive(Debug, Deserialize)]
pub struct CategoryUpsertRequest {
    pub name: String,
}

pub async fn list_evaluation_point_categories(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    require_evaluation_point_categories_read(&auth_user)?;
    let items: Vec<EvaluationPointCategoryListItem> = state
        .auth_service
        .list_evaluation_point_categories()
        .await?;
    Ok(Json(items))
}

pub async fn create_evaluation_point_category(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Json(req): Json<CategoryUpsertRequest>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "evaluation_point_categories:create")?;
    let item = state
        .auth_service
        .create_evaluation_point_category(&req.name)
        .await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("evaluation_point_category_created")
                .with_user(auth_user.id)
                .with_resource("evaluation_point_category", item.id)
                .with_details(json!({ "name": item.name })),
        )
        .await?;

    Ok(Json(item))
}

pub async fn update_evaluation_point_category(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(category_id): Path<Uuid>,
    Json(req): Json<CategoryUpsertRequest>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "evaluation_point_categories:update")?;
    let item = state
        .auth_service
        .update_evaluation_point_category(category_id, &req.name)
        .await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("evaluation_point_category_updated")
                .with_user(auth_user.id)
                .with_resource("evaluation_point_category", category_id)
                .with_details(json!({ "name": item.name })),
        )
        .await?;

    Ok(Json(item))
}

pub async fn delete_evaluation_point_category(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(category_id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "evaluation_point_categories:delete")?;
    state
        .auth_service
        .delete_evaluation_point_category(category_id)
        .await?;
    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("evaluation_point_category_deleted")
                .with_user(auth_user.id)
                .with_resource("evaluation_point_category", category_id)
                .with_details(json!({})),
        )
        .await?;
    Ok(Json(serde_json::json!({ "message": "Category deleted" })))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvaluationPointUpsertRequest {
    pub category_id: Uuid,
    pub name: String,
    pub description: Option<String>,
}

pub async fn list_evaluation_points(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    require_evaluation_points_read(&auth_user)?;
    let items: Vec<EvaluationPointListItem> = state.auth_service.list_evaluation_points().await?;
    Ok(Json(items))
}

pub async fn create_evaluation_point(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Json(req): Json<EvaluationPointUpsertRequest>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "evaluation_points:create")?;
    let item = state
        .auth_service
        .create_evaluation_point(req.category_id, &req.name, req.description.as_deref())
        .await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("evaluation_point_created")
                .with_user(auth_user.id)
                .with_resource("evaluation_point", item.id)
                .with_details(json!({ "name": item.name, "category_id": item.category_id })),
        )
        .await?;

    Ok(Json(item))
}

pub async fn update_evaluation_point(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(point_id): Path<Uuid>,
    Json(req): Json<EvaluationPointUpsertRequest>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "evaluation_points:update")?;
    let item = state
        .auth_service
        .update_evaluation_point(
            point_id,
            req.category_id,
            &req.name,
            req.description.as_deref(),
        )
        .await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("evaluation_point_updated")
                .with_user(auth_user.id)
                .with_resource("evaluation_point", point_id)
                .with_details(json!({ "name": item.name, "category_id": item.category_id })),
        )
        .await?;

    Ok(Json(item))
}

pub async fn delete_evaluation_point(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(point_id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "evaluation_points:delete")?;
    state.auth_service.delete_evaluation_point(point_id).await?;
    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("evaluation_point_deleted")
                .with_user(auth_user.id)
                .with_resource("evaluation_point", point_id)
                .with_details(json!({})),
        )
        .await?;
    Ok(Json(
        serde_json::json!({ "message": "Evaluation point deleted" }),
    ))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InternshipEvaluationPointUpsertRequest {
    pub evaluation_point_id: Uuid,
    pub is_required: bool,
    pub required_evaluation_count: Option<i32>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InternshipEvaluationPointUpdateRequest {
    pub is_required: bool,
    pub required_evaluation_count: Option<i32>,
}

pub async fn list_internship_evaluation_points(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(internship_id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    require_internships_read(&auth_user)?;
    let items: Vec<InternshipEvaluationPointItem> = state
        .auth_service
        .list_internship_evaluation_points(internship_id)
        .await?;
    Ok(Json(items))
}

pub async fn assign_internship_evaluation_point(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(internship_id): Path<Uuid>,
    Json(req): Json<InternshipEvaluationPointUpsertRequest>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "internships:manage_evaluation_points")?;
    state
        .auth_service
        .assign_evaluation_point_to_internship(
            internship_id,
            req.evaluation_point_id,
            req.is_required,
            req.required_evaluation_count,
        )
        .await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("internship_evaluation_point_assigned")
                .with_user(auth_user.id)
                .with_resource("internship", internship_id)
                .with_details(json!({
                    "evaluation_point_id": req.evaluation_point_id,
                    "is_required": req.is_required,
                    "required_evaluation_count": req.required_evaluation_count,
                })),
        )
        .await?;
    Ok(Json(
        serde_json::json!({ "message": "Evaluation point assigned" }),
    ))
}

pub async fn update_internship_evaluation_point(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path((internship_id, point_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<InternshipEvaluationPointUpdateRequest>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "internships:manage_evaluation_points")?;
    state
        .auth_service
        .update_internship_evaluation_point(
            internship_id,
            point_id,
            req.is_required,
            req.required_evaluation_count,
        )
        .await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("internship_evaluation_point_updated")
                .with_user(auth_user.id)
                .with_resource("internship", internship_id)
                .with_details(json!({
                    "evaluation_point_id": point_id,
                    "is_required": req.is_required,
                    "required_evaluation_count": req.required_evaluation_count,
                })),
        )
        .await?;
    Ok(Json(serde_json::json!({ "message": "Assignment updated" })))
}

pub async fn remove_internship_evaluation_point(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path((internship_id, point_id)): Path<(Uuid, Uuid)>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "internships:manage_evaluation_points")?;
    state
        .auth_service
        .remove_evaluation_point_from_internship(internship_id, point_id)
        .await?;
    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("internship_evaluation_point_removed")
                .with_user(auth_user.id)
                .with_resource("internship", internship_id)
                .with_details(json!({ "evaluation_point_id": point_id })),
        )
        .await?;
    Ok(Json(serde_json::json!({ "message": "Assignment removed" })))
}

// ---- Response types ----

#[derive(Debug, Serialize)]
pub struct UserResponse {
    pub id: String,
    pub name: String,
    pub email: Option<String>,
    pub handle: String,
    #[serde(rename = "isActive")]
    pub is_active: bool,
    pub roles: Vec<String>,
    pub permissions: Vec<String>,
    #[serde(rename = "entityNames")]
    pub entity_names: Vec<String>,
}

impl UserResponse {
    fn from(user: &crate::models::UserWithPermissions) -> Self {
        Self {
            id: user.id.to_string(),
            name: user.display_name(),
            email: user.email.clone(),
            handle: user.handle.clone(),
            is_active: user.is_active,
            roles: user.roles.clone(),
            permissions: user.permissions.clone(),
            entity_names: user.entity_names.clone(),
        }
    }
}

// ---- Vehicles ----

fn require_vehicles_read(auth_user: &AuthUser) -> Result<(), AppError> {
    require_any_permission(auth_user, &[VEHICLES_READ, VEHICLES_MANAGE])
}

/// GET /api/admin/vehicles - Roster and manual vehicles, by name (vehicles:read)
pub async fn list_vehicles(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    require_vehicles_read(&auth_user)?;
    Ok(Json(state.vehicle_service.list().await?))
}

/// GET /api/admin/vehicles/:id - Vehicle with assignment and activity (vehicles:read)
pub async fn get_vehicle(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(vehicle_id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    require_vehicles_read(&auth_user)?;
    Ok(Json(state.vehicle_service.get(vehicle_id).await?))
}

/// POST /api/admin/vehicles - Create a manual vehicle (vehicles:manage)
pub async fn create_vehicle(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Json(req): Json<CreateVehicleRequest>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, VEHICLES_MANAGE)?;
    let vehicle = state
        .vehicle_service
        .create(
            auth_user.id,
            auth_user.has_permission(VEHICLES_ASSIGN_BACKUP_GROUP),
            &req,
        )
        .await?;
    Ok((StatusCode::CREATED, Json(vehicle)))
}

/// PATCH /api/admin/vehicles/:id - Update a manual vehicle; 409 for roster vehicles
/// (vehicles:manage)
pub async fn update_vehicle(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(vehicle_id): Path<Uuid>,
    Json(req): Json<UpdateVehicleRequest>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, VEHICLES_MANAGE)?;
    Ok(Json(
        state
            .vehicle_service
            .update(
                auth_user.id,
                auth_user.has_permission(VEHICLES_ASSIGN_BACKUP_GROUP),
                vehicle_id,
                &req,
            )
            .await?,
    ))
}

/// DELETE /api/admin/vehicles/:id - Delete a manual vehicle; 409 for roster vehicles
/// (vehicles:manage)
pub async fn delete_vehicle(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(vehicle_id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, VEHICLES_MANAGE)?;
    state
        .vehicle_service
        .delete(auth_user.id, vehicle_id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
