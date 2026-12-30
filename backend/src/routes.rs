use axum::{
    extract::{DefaultBodyLimit, State},
    http::{
        header::{HeaderValue, ACCEPT, AUTHORIZATION, CONTENT_TYPE, ORIGIN},
        Method, StatusCode,
    },
    middleware,
    response::IntoResponse,
    routing::{any, delete, get, patch, post, put},
    Router,
};
use std::collections::HashSet;
use std::sync::Arc;
use tower_http::cors::{AllowOrigin, Any, CorsLayer};
use tower_http::trace::TraceLayer;

use crate::{
    error::AppResult,
    handlers::{self, AppState},
    middleware::{
        auth::{
            auth_middleware, dav_basic_auth_middleware, home_assistant_auth_middleware,
            kiosk_display_auth_middleware,
        },
        client_ip::client_ip_middleware,
        rate_limit::governor_layer,
        security_headers,
    },
    services::AuthService,
};

/// Browser origins allowed for credentialed cross-origin API calls (session cookies).
fn cors_allowed_origins(frontend_url: &str, permissive_dev: bool) -> Vec<HeaderValue> {
    let mut candidates = vec![frontend_url.to_string()];
    if frontend_url.contains("localhost") {
        candidates.push(frontend_url.replace("localhost", "127.0.0.1"));
    } else if frontend_url.contains("127.0.0.1") {
        candidates.push(frontend_url.replace("127.0.0.1", "localhost"));
    }
    if permissive_dev {
        // Vite defaults; localhost vs 127.0.0.1 are distinct origins to the browser.
        candidates.push("http://localhost:5173".to_string());
        candidates.push("http://127.0.0.1:5173".to_string());
    }
    if candidates.is_empty() {
        candidates.push("http://localhost:5173".to_string());
    }

    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for value in candidates {
        if value.is_empty() {
            continue;
        }
        if let Ok(header) = HeaderValue::from_str(&value) {
            if seen.insert(header.clone()) {
                out.push(header);
            }
        }
    }
    out
}

pub fn create_router(
    state: Arc<AppState>,
    auth_service: Arc<AuthService>,
    cors_allow_all: bool,
    is_production: bool,
    frontend_url: &str,
) -> Router {
    let cors_layer = if cors_allow_all && is_production {
        // Explicit prod override only — cannot combine Any with credentialed cookies.
        CorsLayer::new()
            .allow_origin(Any)
            .allow_methods(Any)
            .allow_headers([ACCEPT, AUTHORIZATION, CONTENT_TYPE, ORIGIN])
    } else {
        let origins = cors_allowed_origins(frontend_url, cors_allow_all);
        // Credentials (session cookies) require explicit origins — not `*`.
        CorsLayer::new()
            .allow_origin(AllowOrigin::list(origins))
            .allow_methods([
                Method::GET,
                Method::POST,
                Method::PATCH,
                Method::PUT,
                Method::DELETE,
                Method::OPTIONS,
            ])
            .allow_headers([ACCEPT, AUTHORIZATION, CONTENT_TYPE, ORIGIN])
            .allow_credentials(true)
    };

    // Public auth routes (rate limited: 6 burst, 1/sec per client IP)
    let auth_governor = governor_layer(1, 6);
    let public_routes = Router::new()
        .route("/login", post(handlers::login))
        .route("/verify", post(handlers::verify))
        .route("/refresh", post(handlers::refresh))
        .route("/confirm-email", post(handlers::confirm_email_change))
        .layer(auth_governor);

    let calendar_governor = governor_layer(2, 10);
    let calendar_public = Router::new()
        .route("/shifts.ics", get(handlers::get_shift_calendar_ics))
        .layer(calendar_governor);

    let kiosk_public_governor = governor_layer(2, 30);
    let kiosk_public_routes = Router::new()
        .route("/kiosk/rosters", get(handlers::get_kiosk_rosters_data))
        .route("/kiosk/alarm", get(handlers::get_kiosk_active_alarm))
        .route("/kiosk/calendars", get(handlers::get_kiosk_calendars))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            kiosk_display_auth_middleware,
        ))
        .layer(kiosk_public_governor);
    // Tiles load in bursts (a board has up to ~20 per view); the proxy caches them, so the
    // limit is loose. Same kiosk token as the other kiosk routes.
    let kiosk_tile_routes = Router::new()
        .route(
            "/kiosk/tiles/{kind}/{z}/{x}/{y}",
            get(handlers::get_kiosk_tile),
        )
        .layer(middleware::from_fn_with_state(
            state.clone(),
            kiosk_display_auth_middleware,
        ))
        .layer(governor_layer(50, 200));
    let kiosk_public_routes = kiosk_public_routes.merge(kiosk_tile_routes);
    // Map tiles for signed-in users (alarm detail maps), proxied so the tile providers never
    // see user addresses.
    let tiles_routes = Router::new()
        .route("/{kind}/{z}/{x}/{y}", get(handlers::get_tile))
        .layer(governor_layer(50, 200))
        .layer(middleware::from_fn_with_state(
            auth_service.clone(),
            auth_middleware,
        ));
    // Instance identity for the mobile apps' "add server" step: no auth, no kiosk token.
    // Merged into the same `/api/public` nest — a second `.nest("/api/public")` panics.
    let instance_public = Router::new()
        .route("/instance", get(handlers::get_instance_info))
        .layer(governor_layer(2, 30));

    // Auth routes (protected)
    let auth_protected = Router::new()
        .route(
            "/me",
            get(handlers::me)
                .patch(handlers::patch_me)
                .delete(handlers::delete_me),
        )
        // One export per minute, burst 3: the document spans every table about the caller.
        .route(
            "/me/export",
            get(handlers::export_my_data).layer(governor_layer(60, 3)),
        )
        .route(
            "/me/audit-log",
            get(handlers::my_audit_log).layer(governor_layer(2, 30)),
        )
        .route("/me/calendars", get(handlers::get_overview_calendars))
        .route("/me/preferences", patch(handlers::patch_my_preferences))
        .route(
            "/me/calendar-feed",
            get(handlers::get_calendar_feed_status)
                .post(handlers::issue_calendar_feed)
                .delete(handlers::delete_calendar_feed),
        )
        // Calendar apps (CalDAV): calendars:caldav, checked in the handlers.
        .route("/me/caldav", get(handlers::get_caldav_account))
        .route(
            "/me/caldav/app-passwords",
            post(handlers::issue_caldav_app_password).layer(governor_layer(6, 5)),
        )
        .route(
            "/me/caldav/app-passwords/{id}",
            delete(handlers::revoke_caldav_app_password),
        )
        .route(
            "/me/caldav/profile-tickets",
            post(handlers::create_caldav_profile_ticket).layer(governor_layer(6, 5)),
        )
        .route(
            "/me/avatar",
            get(handlers::get_my_avatar)
                .post(handlers::post_my_avatar)
                .delete(handlers::delete_my_avatar),
        )
        .route(
            "/me/push-token",
            post(handlers::register_my_push_token).delete(handlers::unregister_my_push_token),
        )
        // Each test push fans out to every device of the caller: one per 10 s, burst 3.
        .route(
            "/me/push-token/test",
            post(handlers::send_my_test_push_notification).layer(governor_layer(10, 3)),
        )
        .route(
            "/me/intervention-notifications",
            get(handlers::get_my_intervention_notifications)
                .put(handlers::put_my_intervention_notifications),
        )
        .route(
            "/me/home-assistant/roster-status",
            get(handlers::get_home_assistant_roster_status),
        )
        .route(
            "/me/home-assistant/token",
            get(handlers::get_home_assistant_token_status)
                .post(handlers::issue_home_assistant_token)
                .delete(handlers::delete_home_assistant_token),
        )
        .route("/logout", post(handlers::logout))
        // Default is 2 MiB; allow ~5 MB file + multipart overhead (else generic parse errors).
        .layer(middleware::from_fn_with_state(
            auth_service.clone(),
            auth_middleware,
        ))
        .layer(DefaultBodyLimit::max(8 * 1024 * 1024));

    // Combine auth routes
    let auth_routes = Router::new().merge(public_routes).merge(auth_protected);

    // Admin routes (protected)
    let admin_routes = Router::new()
        // Users
        .route("/users", get(handlers::list_users).post(handlers::create_user))
        .route(
            "/users/{user_id}",
            patch(handlers::update_user).delete(handlers::delete_user),
        )
        .route("/users/{user_id}/audit-logs", get(handlers::list_user_audit_logs))
        .route("/users/{user_id}/entities", post(handlers::assign_user_entity))
        .route("/users/{user_id}/entities/{entity_id}", delete(handlers::remove_user_entity))
        .route("/audit-logs", get(handlers::list_audit_logs))
        .route("/audit-logs/facets", get(handlers::audit_log_facets))
        .route("/audit-logs/export", get(handlers::export_audit_logs))
        // Entities (more specific routes first)
        .route("/entities", get(handlers::list_entities))
        .route("/entities/{entity_id}/primary", post(handlers::set_primary_entity))
        .route("/entities/{entity_id}/users", get(handlers::list_entity_users).post(handlers::add_entity_user))
        .route("/entities/{entity_id}/users/{user_id}", delete(handlers::remove_entity_user))
        .route("/entities/{entity_id}", patch(handlers::update_entity).delete(handlers::delete_entity))
        // Groups (more specific routes first)
        .route("/groups", get(handlers::list_groups).post(handlers::create_group))
        .route("/groups/{group_id}/users", get(handlers::list_group_users).post(handlers::add_group_user))
        .route("/groups/{group_id}/users/{user_id}", delete(handlers::remove_group_user))
        .route("/groups/{group_id}/roles", post(handlers::assign_group_role))
        .route("/groups/{group_id}/roles/{role}", delete(handlers::remove_group_role))
        .route("/groups/{group_id}", patch(handlers::update_group).delete(handlers::delete_group))
        // Roles & Permissions
        .route("/permissions", get(handlers::list_permissions))
        .route("/roles", get(handlers::list_roles).post(handlers::create_role))
        .route("/roles/{role_id}", patch(handlers::update_role).delete(handlers::delete_role))
        .route("/roles/{role_id}/permissions", post(handlers::add_role_permission).delete(handlers::remove_role_permission))
        // Lehrrettungswache
        .route(
            "/lehrrettungswache/export",
            get(handlers::export_lehrrettungswache_catalog),
        )
        .route(
            "/lehrrettungswache/import",
            post(handlers::import_lehrrettungswache_catalog),
        )
        .route("/lehrrettungswache/internships", get(handlers::list_internships).post(handlers::create_internship))
        .route(
            "/lehrrettungswache/member-internships",
            get(handlers::list_member_internships).post(handlers::create_member_internship),
        )
        .route(
            "/lehrrettungswache/member-internships/{member_internship_id}/evaluation-points/{evaluation_point_id}/feedbacks",
            get(handlers::list_member_internship_evaluation_feedbacks),
        )
        .route(
            "/lehrrettungswache/member-internships/{member_internship_id}/evaluation-stats",
            get(handlers::get_member_internship_evaluation_stats),
        )
        .route(
            "/lehrrettungswache/member-internships/{member_internship_id}/prolongations/{prolongation_id}",
            delete(handlers::remove_member_internship_prolongation),
        )
        .route(
            "/lehrrettungswache/member-internships/{member_internship_id}/prolongations",
            post(handlers::add_member_internship_prolongation),
        )
        .route(
            "/lehrrettungswache/member-internships/{member_internship_id}",
            get(handlers::get_member_internship).patch(handlers::update_member_internship),
        )
        .route(
            "/lehrrettungswache/internships/{internship_id}",
            patch(handlers::update_internship).delete(handlers::delete_internship),
        )
        .route(
            "/lehrrettungswache/internships/{internship_id}/evaluation-points",
            get(handlers::list_internship_evaluation_points).post(handlers::assign_internship_evaluation_point),
        )
        .route(
            "/lehrrettungswache/internships/{internship_id}/evaluation-points/{point_id}",
            patch(handlers::update_internship_evaluation_point).delete(handlers::remove_internship_evaluation_point),
        )
        .route(
            "/lehrrettungswache/evaluation-point-categories",
            get(handlers::list_evaluation_point_categories).post(handlers::create_evaluation_point_category),
        )
        .route(
            "/lehrrettungswache/evaluation-point-categories/{category_id}",
            patch(handlers::update_evaluation_point_category).delete(handlers::delete_evaluation_point_category),
        )
        .route(
            "/lehrrettungswache/evaluation-points",
            get(handlers::list_evaluation_points).post(handlers::create_evaluation_point),
        )
        .route(
            "/lehrrettungswache/evaluation-points/{point_id}",
            patch(handlers::update_evaluation_point).delete(handlers::delete_evaluation_point),
        )
        // Vehicles: roster units read-only, manual ones editable (vehicles:read / vehicles:manage)
        .route("/vehicles", get(handlers::list_vehicles).post(handlers::create_vehicle))
        .route(
            "/vehicles/{id}",
            get(handlers::get_vehicle)
                .patch(handlers::update_vehicle)
                .delete(handlers::delete_vehicle),
        )
        // Alarm words that request the backup group (alarm_feedback_rules:manage)
        .route(
            "/alarm-feedback-rules",
            get(handlers::list_alarm_feedback_rules).post(handlers::create_alarm_feedback_rule),
        )
        .route(
            "/alarm-feedback-rules/{id}",
            patch(handlers::update_alarm_feedback_rule).delete(handlers::delete_alarm_feedback_rule),
        )
        .route(
            "/kiosk-displays",
            get(handlers::list_kiosk_displays).post(handlers::create_kiosk_display),
        )
        .route(
            "/kiosk-displays/{id}",
            get(handlers::get_kiosk_display_admin)
                .patch(handlers::update_kiosk_display)
                .delete(handlers::delete_kiosk_display),
        )
        .route(
            "/kiosk-displays/{id}/rotate-token",
            post(handlers::rotate_kiosk_display_token),
        )
        // External calendars selectable on a display (kiosk_displays:manage); CRUD is under
        // /calendars (calendars:manage).
        .route("/kiosk-calendars", get(handlers::list_kiosk_calendars))
        .route(
            "/calendars",
            get(handlers::list_calendars_admin).post(handlers::create_calendar),
        )
        .route(
            "/calendars/{id}",
            get(handlers::get_calendar_admin)
                .patch(handlers::update_calendar)
                .delete(handlers::delete_calendar),
        )
        .route("/calendars/{id}/access", put(handlers::set_calendar_access))
        .route("/calendars/{id}/refresh", post(handlers::refresh_calendar))
        .layer(middleware::from_fn_with_state(
            auth_service.clone(),
            auth_middleware,
        ));

    // Alarms routes (protected; the handlers check permissions: list and recent need
    // alarms:see_all or alarms:see_own, detail, location and the responses summary
    // alarms:view_details or a "coming" answer to the alarm's current round, stats are open
    // to every authenticated user, the stream too (targeted events are filtered per
    // recipient), answering is gated by backup-group membership). Specific paths precede
    // `/{alarm_id}`.
    let alarms_routes = Router::new()
        .route("/stats/by-unit", get(handlers::intervention_stats_by_unit))
        .route("/stats", get(handlers::intervention_stats))
        .route("/recent", get(handlers::list_recent_interventions))
        .route("/stream", get(handlers::stream_alarm_notifications))
        .route(
            "/pending-responses",
            get(handlers::list_my_pending_alarm_responses),
        )
        .route("/{alarm_id}/responses", get(handlers::list_alarm_responses))
        .route(
            "/{alarm_id}/responses/me",
            get(handlers::get_my_alarm_response).put(handlers::submit_my_alarm_response),
        )
        .route("/{alarm_id}/location", get(handlers::get_alarm_location))
        .route("/{alarm_id}", get(handlers::get_alarm_detail))
        .route("/", get(handlers::search_alarms))
        .layer(middleware::from_fn_with_state(
            auth_service.clone(),
            auth_middleware,
        ));

    // Calendars (protected; per-calendar access resolved in the handler via group access or
    // calendars:manage)
    let calendars_routes = Router::new()
        .route("/", get(handlers::list_calendars))
        .route("/events", get(handlers::list_all_events))
        .route(
            "/{id}/events",
            get(handlers::list_calendar_events).post(handlers::create_event),
        )
        .route(
            "/{id}/events/{uid}",
            get(handlers::get_event)
                .put(handlers::update_event)
                .delete(handlers::delete_event),
        )
        .layer(middleware::from_fn_with_state(
            auth_service.clone(),
            auth_middleware,
        ));

    // Internship preceptor requests (self-service)
    let internship_request_routes = Router::new()
        .route(
            "/",
            get(handlers::list_internship_requests).post(handlers::create_internship_request),
        )
        .route(
            "/active/member-internships",
            get(handlers::list_my_active_member_internships),
        )
        .route(
            "/member-internships",
            get(handlers::list_my_member_internships),
        )
        .route(
            "/member-internships/{member_internship_id}/evaluation-stats",
            get(handlers::get_my_member_internship_evaluation_stats),
        )
        .route(
            "/member-internships/{member_internship_id}/evaluation-points/{evaluation_point_id}/feedbacks",
            get(handlers::list_my_member_internship_evaluation_feedbacks),
        )
        .route(
            "/active/evaluation-points",
            get(handlers::list_active_template_points),
        )
        .route(
            "/active/reserved-shifts",
            get(handlers::list_reserved_shifts),
        )
        .route(
            "/active/interventions",
            get(handlers::list_trainee_interventions),
        )
        .route(
            "/active/reserved-interventions",
            get(handlers::list_reserved_interventions),
        )
        .route(
            "/preceptor-candidates",
            get(handlers::list_preceptor_candidates),
        )
        .route("/manual", post(handlers::create_manual_training_evaluation))
        .route(
            "/manual-evaluation/member-internships",
            get(handlers::list_manual_evaluation_member_internships),
        )
        .route(
            "/manual-evaluation/internships/{internship_id}/evaluation-points",
            get(handlers::list_manual_evaluation_template_points),
        )
        .route("/{request_id}", get(handlers::get_internship_request))
        .route(
            "/{request_id}/complete",
            post(handlers::complete_internship_request),
        )
        .route(
            "/{request_id}/reject",
            post(handlers::reject_internship_request),
        )
        .layer(middleware::from_fn_with_state(
            auth_service.clone(),
            auth_middleware,
        ));

    // Activities (protected; membership / activities:view_all / activities:manage resolved in
    // the handlers). Specific paths before `/{id}`.
    let activities_routes = Router::new()
        .route(
            "/categories",
            get(handlers::list_activity_categories).post(handlers::create_activity_category),
        )
        .route(
            "/categories/{id}",
            patch(handlers::update_activity_category).delete(handlers::delete_activity_category),
        )
        .route("/groups", get(handlers::list_activity_groups))
        .route("/mine/surveys", get(handlers::list_my_open_surveys))
        .route(
            "/",
            get(handlers::list_activities).post(handlers::create_activity),
        )
        .route(
            "/{id}/participants/{user_id}",
            put(handlers::set_activity_participant).delete(handlers::delete_activity_participant),
        )
        .route("/{id}/survey/open", post(handlers::open_activity_survey))
        .route("/{id}/survey/close", post(handlers::close_activity_survey))
        .route(
            "/{id}/survey/respond",
            post(handlers::respond_activity_survey),
        )
        .route("/{id}/close", post(handlers::close_activity))
        .route("/{id}/reopen", post(handlers::reopen_activity))
        .route(
            "/{id}",
            get(handlers::get_activity)
                .patch(handlers::update_activity)
                .delete(handlers::delete_activity),
        )
        .layer(middleware::from_fn_with_state(
            auth_service.clone(),
            auth_middleware,
        ));

    // One-click survey answers from mail links (public, token only; rate limited like
    // /api/calendar).
    let activity_survey_public = Router::new()
        .route("/respond", post(handlers::respond_activity_survey_token))
        .layer(governor_layer(2, 10));

    // Rosters routes (protected, requires rosters:read)
    let rosters_routes = Router::new()
        .route("/", get(handlers::list_units))
        .route("/me/shifts", get(handlers::list_my_shifts))
        .route("/me/current", get(handlers::get_my_current_shift))
        .route("/members/search", get(handlers::search_roster_members))
        .route(
            "/members/{user_id}/shifts",
            get(handlers::list_member_shifts),
        )
        .route("/{unit_id}", get(handlers::get_unit_roster))
        .layer(middleware::from_fn_with_state(
            auth_service.clone(),
            auth_middleware,
        ));

    let home_assistant_routes = Router::new()
        .route(
            "/roster-status",
            get(handlers::get_home_assistant_roster_status),
        )
        .layer(middleware::from_fn_with_state(
            auth_service.clone(),
            home_assistant_auth_middleware,
        ));

    // iOS profile download (public; the single-use ticket is the credential).
    let caldav_profile_public = Router::new()
        .route("/{ticket}", get(handlers::download_caldav_profile))
        .layer(governor_layer(2, 10));

    // CalDAV for native calendar apps: HTTP Basic with an app password, per-calendar access
    // resolved in handlers/dav.rs. `any` because WebDAV uses its own methods (PROPFIND, REPORT).
    // Sync bursts are bursty but small; the governor still bounds brute force per IP.
    let dav_routes = Router::new()
        .route("/dav", any(handlers::dav))
        .route("/dav/", any(handlers::dav))
        .route("/dav/{*rest}", any(handlers::dav))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            dav_basic_auth_middleware,
        ))
        .layer(DefaultBodyLimit::max(handlers::dav::MAX_REQUEST_BODY_BYTES))
        .layer(governor_layer(1, 60))
        .route("/.well-known/caldav", any(handlers::well_known_caldav));

    // Liveness (public, no dependency probes — B26) and readiness (DB check).
    let health_route = Router::new()
        .route("/health", get(health_liveness))
        .route("/ready", get(health_ready));

    // Build the main router
    let router = Router::new()
        .nest("/api/auth", auth_routes)
        .nest("/api/admin", admin_routes)
        .nest("/api/alarms", alarms_routes)
        .nest("/api/tiles", tiles_routes)
        .nest("/api/rosters", rosters_routes)
        .nest("/api/calendars", calendars_routes)
        .nest("/api/home-assistant", home_assistant_routes)
        .nest("/api/internship-requests", internship_request_routes)
        .nest("/api/activities", activities_routes)
        .nest("/api/activity-survey", activity_survey_public)
        .nest("/api/calendar", calendar_public)
        .nest("/api/public", kiosk_public_routes.merge(instance_public))
        .nest("/api/caldav-profile", caldav_profile_public)
        .merge(health_route);

    let router = router
        .layer(cors_layer)
        // After the CORS layer on purpose: it answers every OPTIONS as a browser preflight,
        // which would hide the DAV capabilities from calendar apps. They are not browsers.
        .merge(dav_routes)
        .with_state(state);
    let router = router.layer(middleware::from_fn(client_ip_middleware));
    let router = router.layer(TraceLayer::new_for_http());

    security_headers::apply(router, is_production)
}

/// Process is up — always 200 so outsiders cannot fingerprint DB outages (B26).
async fn health_liveness() -> impl IntoResponse {
    (StatusCode::OK, "ok")
}

/// Readiness: DB connectivity. Use for orchestration, not public monitoring.
async fn health_ready(State(state): State<Arc<AppState>>) -> AppResult<impl IntoResponse> {
    match state.auth_service.health_check().await {
        Ok(()) => Ok((StatusCode::OK, "ready")),
        Err(e) => {
            tracing::error!("Readiness check failed: {}", e);
            Ok((StatusCode::SERVICE_UNAVAILABLE, "not ready"))
        }
    }
}
