use axum::{extract::Path, response::Response, Extension};

use crate::error::{AppError, AppResult};
use crate::handlers::alarms::can_view_alarm_details;
use crate::middleware::auth::AuthUser;
use crate::services::tiles::{fetch_tile, parse_tile_path, tile_response};

async fn serve(path: Path<(String, u32, u32, String)>) -> AppResult<Response> {
    let (z, x, y) = parse_tile_path(&path)
        .ok_or_else(|| AppError::Validation("Invalid tile coordinates".into()))?;
    let (kind, bytes) = fetch_tile(&path.0 .0, z, x, y).await?;
    tile_response(kind, bytes)
}

/// GET /api/tiles/{kind}/{z}/{x}/{y} - map tiles for the alarm detail maps (`alarms:view_details`).
pub async fn get_tile(
    Extension(auth_user): Extension<AuthUser>,
    path: Path<(String, u32, u32, String)>,
) -> AppResult<Response> {
    if !can_view_alarm_details(&auth_user) {
        return Err(AppError::Forbidden(
            "Missing required permission: alarms:view_details".into(),
        ));
    }
    serve(path).await
}

/// GET /api/public/kiosk/tiles/{kind}/{z}/{x}/{y} - map tiles for the kiosk board (kiosk token).
pub async fn get_kiosk_tile(path: Path<(String, u32, u32, String)>) -> AppResult<Response> {
    serve(path).await
}
