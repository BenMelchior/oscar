//! Kiosk-side view of external iCal calendars. Calendar CRUD lives in `handlers/calendars.rs`
//! (`/api/admin/calendars`); this module only serves the display admin page's source list and
//! the public kiosk payload.

use axum::{
    extract::{Extension, State},
    response::IntoResponse,
    Json,
};
use std::sync::Arc;

use crate::{
    error::AppResult,
    handlers::AppState,
    middleware::auth::{require_permission, AuthUser},
    services::kiosk_display::KioskDisplayAuth,
};

/// GET /api/admin/kiosk-calendars — external calendars selectable on a kiosk display
/// (`kiosk_displays:manage`; legacy feed shape).
pub async fn list_kiosk_calendars(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "kiosk_displays:manage")?;
    let items = state.kiosk_ical_service.list_ical_for_kiosk_admin().await?;
    Ok(Json(items))
}

/// GET /api/public/kiosk/calendars — Bearer kiosk token.
pub async fn get_kiosk_calendars(
    State(state): State<Arc<AppState>>,
    Extension(display): Extension<KioskDisplayAuth>,
) -> AppResult<impl IntoResponse> {
    let payload = state
        .kiosk_ical_service
        .calendars_for_display(display.id, &display.settings)
        .await?;
    Ok(Json(payload))
}
