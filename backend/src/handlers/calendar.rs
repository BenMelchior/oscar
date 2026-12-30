use axum::{
    body::Body,
    extract::{Query, State},
    http::{header, StatusCode},
    response::Response,
};
use serde::Deserialize;
use std::sync::Arc;

use crate::{
    error::{AppError, AppResult},
    handlers::AppState,
    services::calendar_ics::shifts_to_ics,
    services::roster::MemberShiftListScope,
};

#[derive(Debug, Deserialize)]
pub struct ShiftCalendarQuery {
    pub token: Option<String>,
}

fn not_found_calendar() -> AppError {
    AppError::NotFound("Kalender nicht gefunden.".to_string())
}

/// GET /api/calendar/shifts.ics?token=... — public; authenticated by opaque token.
pub async fn get_shift_calendar_ics(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ShiftCalendarQuery>,
) -> AppResult<Response> {
    let token = query.token.as_deref().unwrap_or("").trim();
    if token.is_empty() {
        return Err(not_found_calendar());
    }

    let Some(user_id) = state
        .auth_service
        .resolve_calendar_feed_user_id(token)
        .await?
    else {
        return Err(not_found_calendar());
    };

    let user = state
        .auth_service
        .get_user_with_permissions(user_id)
        .await?;

    if !user.is_active || !user.permissions.iter().any(|p| p == "rosters:read") {
        return Err(not_found_calendar());
    }

    let can_view_all = user.permissions.iter().any(|p| p == "rosters:view_all");
    let shifts = state
        .roster_service
        .list_member_shifts(
            user_id,
            user_id,
            can_view_all,
            MemberShiftListScope::CurrentAndUpcoming,
        )
        .await?;

    let ics = shifts_to_ics(&shifts);

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "text/calendar; charset=utf-8")
        .header(header::CACHE_CONTROL, "private, max-age=300")
        .body(Body::from(ics))
        .map_err(|e| AppError::Internal(format!("Response build: {e}")))
}
