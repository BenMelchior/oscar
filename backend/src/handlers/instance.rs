//! Instance identity for the mobile apps. A phone signed in to several Oscar backends uses
//! `id` (generated once by migration 020) to tell them apart; `name` is `INSTANCE_NAME`,
//! `webUrl` is `FRONTEND_URL`.
//! Unauthenticated and rate limited in `routes.rs`; old backends answer 404, which the apps
//! treat as "not an Oscar server (or too old)".

use axum::{extract::State, Json};
use serde::Serialize;
use std::sync::Arc;
use uuid::Uuid;

use crate::handlers::AppState;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceInfoResponse {
    pub id: Uuid,
    /// Origin of the web app (`FRONTEND_URL`, no trailing slash). The mobile apps resolve a web
    /// address to this API through the web app's `/.well-known/oscar.json` and only accept the
    /// result when this value points back at the address the user entered.
    pub web_url: String,
    pub name: String,
    pub privacy_url: String,
    pub imprint_url: String,
}

/// GET /api/public/instance
pub async fn get_instance_info(State(state): State<Arc<AppState>>) -> Json<InstanceInfoResponse> {
    let config = &state.auth_service.config;
    Json(InstanceInfoResponse {
        id: state.instance_id,
        web_url: web_origin(&config.frontend_url),
        name: config.instance_name.clone(),
        privacy_url: config.privacy_policy_url.clone(),
        imprint_url: config.imprint_url.clone(),
    })
}

/// `FRONTEND_URL` as the apps compare it: trimmed, without a trailing slash.
fn web_origin(frontend_url: &str) -> String {
    frontend_url.trim().trim_end_matches('/').to_string()
}

#[cfg(test)]
mod tests {
    use super::web_origin;

    #[test]
    fn web_origin_drops_whitespace_and_trailing_slash() {
        assert_eq!(
            web_origin(" https://oscar.example.org/ "),
            "https://oscar.example.org"
        );
        assert_eq!(web_origin("http://localhost:5173"), "http://localhost:5173");
    }
}
