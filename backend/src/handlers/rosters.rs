use axum::{
    extract::{Path, Query, State},
    response::IntoResponse,
    Extension, Json,
};
use serde::Deserialize;
use std::sync::Arc;
use uuid::Uuid;

use crate::{
    error::AppError,
    handlers::AppState,
    middleware::auth::{require_permission, AuthUser},
    services::roster::MemberShiftListScope,
};

pub async fn list_units(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> crate::error::AppResult<impl IntoResponse> {
    require_permission(&auth_user, "rosters:read")?;

    let can_view_all = auth_user.has_permission("rosters:view_all");
    let units = state
        .roster_service
        .list_units(auth_user.id, can_view_all)
        .await?;
    Ok(Json(units))
}

pub async fn get_my_current_shift(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> crate::error::AppResult<impl IntoResponse> {
    require_permission(&auth_user, "rosters:read")?;

    let can_view_all = auth_user.has_permission("rosters:view_all");
    let current = state
        .roster_service
        .get_my_current_shift(auth_user.id, can_view_all)
        .await?;
    Ok(Json(current))
}

#[derive(Deserialize)]
pub struct ListMyShiftsQuery {
    scope: Option<String>,
}

pub async fn list_my_shifts(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Query(query): Query<ListMyShiftsQuery>,
) -> crate::error::AppResult<impl IntoResponse> {
    require_permission(&auth_user, "rosters:read")?;

    let scope = MemberShiftListScope::from_query_param(query.scope.as_deref())?;
    let can_view_all = auth_user.has_permission("rosters:view_all");
    let shifts = state
        .roster_service
        .list_member_shifts(auth_user.id, auth_user.id, can_view_all, scope)
        .await?;
    Ok(Json(shifts))
}

#[derive(Deserialize)]
pub struct MemberSearchQuery {
    pub q: Option<String>,
}

pub async fn search_roster_members(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Query(query): Query<MemberSearchQuery>,
) -> crate::error::AppResult<impl IntoResponse> {
    require_permission(&auth_user, "rosters:read")?;
    require_permission(&auth_user, "rosters:view_member_shifts")?;

    let can_view_all = auth_user.has_permission("rosters:view_all");
    let q = query.q.as_deref().unwrap_or("");
    let results = state
        .roster_service
        .search_roster_members(auth_user.id, can_view_all, q)
        .await?;
    Ok(Json(results))
}

#[derive(Deserialize)]
pub struct MemberShiftsParams {
    user_id: Uuid,
}

#[derive(Deserialize)]
pub struct ListMemberShiftsQuery {
    scope: Option<String>,
}

pub async fn list_member_shifts(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(params): Path<MemberShiftsParams>,
    Query(query): Query<ListMemberShiftsQuery>,
) -> crate::error::AppResult<impl IntoResponse> {
    require_permission(&auth_user, "rosters:read")?;
    require_permission(&auth_user, "rosters:view_member_shifts")?;

    state.auth_service.get_user_by_id(params.user_id).await?;

    let scope = MemberShiftListScope::from_query_param(query.scope.as_deref())?;
    let can_view_all = auth_user.has_permission("rosters:view_all");
    let shifts = state
        .roster_service
        .list_member_shifts(params.user_id, auth_user.id, can_view_all, scope)
        .await?;
    Ok(Json(shifts))
}

#[derive(serde::Deserialize)]
pub struct UnitIdParam {
    unit_id: Uuid,
}

pub async fn get_unit_roster(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Path(params): Path<UnitIdParam>,
) -> crate::error::AppResult<impl IntoResponse> {
    require_permission(&auth_user, "rosters:read")?;

    let can_view_all = auth_user.has_permission("rosters:view_all");
    let roster = state
        .roster_service
        .get_unit_roster(params.unit_id, auth_user.id, can_view_all)
        .await?;

    match roster {
        Some(r) => Ok(Json(r)),
        None => Err(AppError::NotFound("Unit not found".to_string())),
    }
}
