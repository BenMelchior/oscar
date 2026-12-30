//! Instance identity for the mobile apps. A phone signed in to several Oscar backends uses
//! `id` (generated once by migration 020) to tell them apart; `name` is `INSTANCE_NAME`.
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
    pub name: String,
    pub privacy_url: String,
    pub imprint_url: String,
}

/// GET /api/public/instance
pub async fn get_instance_info(State(state): State<Arc<AppState>>) -> Json<InstanceInfoResponse> {
    let config = &state.auth_service.config;
    Json(InstanceInfoResponse {
        id: state.instance_id,
        name: config.instance_name.clone(),
        privacy_url: config.privacy_policy_url.clone(),
        imprint_url: config.imprint_url.clone(),
    })
}
