use axum::{
    body::Body,
    extract::{Multipart, Query, State},
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Extension, Json,
};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    avatar_image,
    error::{AppError, AppResult},
    middleware::auth::{require_permission, AuthUser},
    models::{CreateAuditLog, CreateUser},
    services::calendar_window::CalendarWindowMode,
    services::internship_requests::ActiveMemberInternshipSummary,
    services::{
        kiosk_display::KioskDisplayService,
        kiosk_ical::KioskIcalService,
        user_preferences::{
            MobileTabId, OverviewDashboardWidget, PatchUserPreferencesRequest,
            UserOverviewCalendarPreferences,
        },
        ActivityService, AlarmFeedbackRuleService, AlarmResponseService, AlarmService, AuthService,
        CalDavAccessService, CalendarService, GeocodingService, InternshipRequestService,
        InterventionNotificationService, MailService, NotificationService, PushNotificationService,
        RegisterPushTokenRequest, RosterService, VehicleService,
    },
};

use std::sync::Arc;

/// Max upload size before resize (multipart body limit must be higher).
const AVATAR_MAX_UPLOAD_BYTES: usize = 5 * 1024 * 1024;

pub struct AppState {
    /// This backend's identity (`instance.id`, migration 020), see `handlers/instance.rs`.
    pub instance_id: uuid::Uuid,
    pub auth_service: std::sync::Arc<AuthService>,
    pub mail_service: MailService,
    pub alarm_service: AlarmService,
    pub user_data_service: crate::services::UserDataService,
    pub geocoding_service: GeocodingService,
    pub roster_service: RosterService,
    pub internship_request_service: InternshipRequestService,
    pub notification_service: NotificationService,
    pub push_notification_service: PushNotificationService,
    pub kiosk_display_service: KioskDisplayService,
    pub kiosk_ical_service: KioskIcalService,
    pub intervention_notification_service: InterventionNotificationService,
    pub calendar_service: CalendarService,
    pub caldav_access_service: CalDavAccessService,
    pub activity_service: ActivityService,
    pub alarm_response_service: AlarmResponseService,
    pub alarm_feedback_rule_service: AlarmFeedbackRuleService,
    pub vehicle_service: VehicleService,
}

// Request/Response types
#[derive(Debug, Deserialize)]
pub struct SignupRequest {
    pub firstname: Option<String>,
    pub name: Option<String>,
    pub email: String,
    pub handle: String,
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub email: String,
}

/// Verify request - either code (email + code) or magic link token
#[derive(Debug, Deserialize)]
pub struct VerifyRequest {
    /// Email (required for code verification)
    pub email: Option<String>,
    /// 6-digit code
    pub code: Option<String>,
    /// Magic link token
    pub token: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct AuthResponse {
    pub token: String,
    #[serde(rename = "refreshToken")]
    pub refresh_token: String,
    pub user: UserResponse,
}

#[derive(Debug, Default, Deserialize)]
pub struct RefreshRequest {
    /// Optional for web clients: when absent the HttpOnly refresh cookie is used.
    #[serde(rename = "refreshToken")]
    pub refresh_token: Option<String>,
}

/// HttpOnly session cookies for the web frontend (F1). Mobile clients keep
/// using the tokens from the JSON body via the Authorization header.
pub const ACCESS_COOKIE: &str = "oscar_session";
const REFRESH_COOKIE: &str = "oscar_refresh";
/// The refresh cookie is only needed by /api/auth/refresh and /api/auth/logout.
const REFRESH_COOKIE_PATH: &str = "/api/auth";

fn session_cookies(state: &AppState, jwt: &str, refresh_token: &str) -> CookieJar {
    let config = &state.auth_service.config;
    let secure = config.is_production;

    let access = Cookie::build((ACCESS_COOKIE, jwt.to_string()))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .secure(secure)
        .max_age(time::Duration::hours(config.jwt_expiry_hours))
        .build();

    let refresh = Cookie::build((REFRESH_COOKIE, refresh_token.to_string()))
        .path(REFRESH_COOKIE_PATH)
        .http_only(true)
        .same_site(SameSite::Lax)
        .secure(secure)
        .max_age(time::Duration::days(config.refresh_token_expiry_days))
        .build();

    CookieJar::new().add(access).add(refresh)
}

fn clear_session_cookies(jar: CookieJar) -> CookieJar {
    jar.remove(Cookie::build((ACCESS_COOKIE, "")).path("/").build())
        .remove(
            Cookie::build((REFRESH_COOKIE, ""))
                .path(REFRESH_COOKIE_PATH)
                .build(),
        )
}

#[derive(Debug, Serialize)]
pub struct UserResponse {
    pub id: String,
    pub name: String,
    pub email: Option<String>,
    pub handle: String,
    pub is_active: bool,
    pub roles: Vec<String>,
    pub permissions: Vec<String>,
    #[serde(rename = "entityNames")]
    pub entity_names: Vec<String>,
    #[serde(rename = "hasAvatar")]
    pub has_avatar: bool,
    #[serde(
        rename = "activeMemberInternship",
        skip_serializing_if = "Option::is_none"
    )]
    pub active_member_internship: Option<ActiveMemberInternshipSummary>,
    #[serde(rename = "overviewCalendarWindowMode")]
    pub overview_calendar_window_mode: CalendarWindowMode,
    #[serde(rename = "overviewCalendarWindowDays")]
    pub overview_calendar_window_days: i32,
    #[serde(rename = "overviewCalendarWindowEvents")]
    pub overview_calendar_window_events: i32,
    #[serde(rename = "overviewDashboardWidgets")]
    pub overview_dashboard_widgets: Vec<OverviewDashboardWidget>,
    #[serde(rename = "recentInterventionsHours")]
    pub recent_interventions_hours: i32,
    #[serde(rename = "overviewCurrentShiftExpanded")]
    pub overview_current_shift_expanded: bool,
    #[serde(rename = "overviewRostersExpanded")]
    pub overview_rosters_expanded: bool,
    #[serde(rename = "mobileTabBar")]
    pub mobile_tab_bar: Vec<MobileTabId>,
}

fn default_user_overview_calendar_prefs() -> UserOverviewCalendarPreferences {
    UserOverviewCalendarPreferences::default()
}

impl UserResponse {
    pub fn with_overview_calendar_prefs(mut self, prefs: &UserOverviewCalendarPreferences) -> Self {
        self.overview_calendar_window_mode = prefs.overview_calendar_window_mode;
        self.overview_calendar_window_days = prefs.overview_calendar_window_days;
        self.overview_calendar_window_events = prefs.overview_calendar_window_events;
        self.overview_dashboard_widgets = prefs.overview_dashboard_widgets.clone();
        self.recent_interventions_hours = prefs.recent_interventions_hours;
        self.overview_current_shift_expanded = prefs.overview_current_shift_expanded;
        self.overview_rosters_expanded = prefs.overview_rosters_expanded;
        self.mobile_tab_bar = prefs.mobile_tab_bar.clone();
        self
    }
}

impl From<&AuthUser> for UserResponse {
    fn from(user: &AuthUser) -> Self {
        let prefs = default_user_overview_calendar_prefs();
        Self {
            id: user.id.to_string(),
            name: user.name.clone(),
            email: user.email.clone(),
            handle: user.handle.clone(),
            is_active: user.is_active,
            roles: user.roles.clone(),
            permissions: user.permissions.clone(),
            entity_names: user.entity_names.clone(),
            has_avatar: false,
            active_member_internship: None,
            overview_calendar_window_mode: prefs.overview_calendar_window_mode,
            overview_calendar_window_days: prefs.overview_calendar_window_days,
            overview_calendar_window_events: prefs.overview_calendar_window_events,
            overview_dashboard_widgets: prefs.overview_dashboard_widgets.clone(),
            recent_interventions_hours: prefs.recent_interventions_hours,
            overview_current_shift_expanded: prefs.overview_current_shift_expanded,
            overview_rosters_expanded: prefs.overview_rosters_expanded,
            mobile_tab_bar: prefs.mobile_tab_bar,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct MessageResponse {
    pub message: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarFeedStatusResponse {
    pub configured: bool,
}

#[derive(Debug, Serialize)]
pub struct CalendarFeedIssueResponse {
    pub token: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeAssistantRosterStatusResponse {
    pub assigned: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roster_name: Option<String>,
    pub active_intervention: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeAssistantTokenStatusResponse {
    pub configured: bool,
}

#[derive(Debug, Serialize)]
pub struct HomeAssistantTokenIssueResponse {
    pub token: String,
}

/// GET /api/auth/me/calendar-feed — configured flag only; the token plaintext
/// is shown exactly once when issued (B5).
pub async fn get_calendar_feed_status(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "rosters:read")?;

    let configured = state
        .auth_service
        .get_calendar_feed_for_owner(auth_user.id)
        .await?;

    Ok(Json(CalendarFeedStatusResponse { configured }))
}

/// POST /api/auth/me/calendar-feed — create or rotate token; plaintext returned once.
pub async fn issue_calendar_feed(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "rosters:read")?;

    let token = state
        .auth_service
        .issue_calendar_feed_token(auth_user.id)
        .await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("calendar_feed_token_issued")
                .with_user(auth_user.id)
                .with_resource("user", auth_user.id)
                .with_details(json!({})),
        )
        .await?;

    Ok(Json(CalendarFeedIssueResponse { token }))
}

/// DELETE /api/auth/me/calendar-feed — revoke subscription URL.
pub async fn delete_calendar_feed(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "rosters:read")?;

    state
        .auth_service
        .revoke_calendar_feed_token(auth_user.id)
        .await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("calendar_feed_token_revoked")
                .with_user(auth_user.id)
                .with_resource("user", auth_user.id)
                .with_details(json!({})),
        )
        .await?;

    Ok(Json(MessageResponse {
        message: "Kalender-Link widerrufen.".to_string(),
    }))
}

// POST /api/admin/users - Admin creates new user
pub async fn create_user(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Json(req): Json<SignupRequest>,
) -> AppResult<impl IntoResponse> {
    // Check permission
    require_permission(&auth_user, "users:create")?;

    let create_user = CreateUser {
        firstname: req.firstname.clone(),
        name: req.name.clone(),
        email: req.email.clone(),
        handle: req.handle.clone(),
    };

    let user = state.auth_service.create_user(create_user).await?;

    // Send welcome email (admin-created users always have email)
    let email = user.email.as_ref().expect("admin-created users have email");
    state
        .mail_service
        .send_welcome_email(email, &user.display_name(), &user.handle)
        .await?;

    // Audit log
    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("user_created")
                .with_user(auth_user.id)
                .with_resource("user", user.id)
                .with_details(json!({
                    "created_email": user.email,
                    "created_handle": user.handle,
                })),
        )
        .await?;

    // Get the created user with permissions
    let user_with_perms = state
        .auth_service
        .get_user_with_permissions(user.id)
        .await?;

    Ok((
        StatusCode::CREATED,
        Json(UserResponse {
            id: user_with_perms.id.to_string(),
            name: user_with_perms.display_name(),
            email: user_with_perms.email,
            handle: user_with_perms.handle,
            is_active: user_with_perms.is_active,
            roles: user_with_perms.roles,
            permissions: user_with_perms.permissions,
            entity_names: user_with_perms.entity_names,
            has_avatar: false,
            active_member_internship: None,
            overview_calendar_window_mode: default_user_overview_calendar_prefs()
                .overview_calendar_window_mode,
            overview_calendar_window_days: default_user_overview_calendar_prefs()
                .overview_calendar_window_days,
            overview_calendar_window_events: default_user_overview_calendar_prefs()
                .overview_calendar_window_events,
            overview_dashboard_widgets: default_user_overview_calendar_prefs()
                .overview_dashboard_widgets,
            recent_interventions_hours: default_user_overview_calendar_prefs()
                .recent_interventions_hours,
            overview_current_shift_expanded: default_user_overview_calendar_prefs()
                .overview_current_shift_expanded,
            overview_rosters_expanded: default_user_overview_calendar_prefs()
                .overview_rosters_expanded,
            mobile_tab_bar: default_user_overview_calendar_prefs().mobile_tab_bar,
        }),
    ))
}

// POST /api/auth/login - Request magic link/code
//
// Anti-enumeration: every outcome (unknown email, deactivated account, success)
// returns the same 200 response, and the expensive work (Argon2 hashing, SMTP)
// runs in a background task so response timing is uniform. Only the per-email
// rate limit returns a different status (429), which it does for unknown
// addresses too and therefore leaks nothing.
pub async fn login(
    State(state): State<Arc<AppState>>,
    Json(req): Json<LoginRequest>,
) -> AppResult<impl IntoResponse> {
    let generic_response = Json(MessageResponse {
        message: "If an account exists for this email, a login link and code have been sent."
            .to_string(),
    });

    if !state.auth_service.allow_login_email(&req.email).await? {
        return Err(AppError::TooManyRequests);
    }

    let user = match state.auth_service.get_user_by_email(&req.email).await {
        Ok(user) => user,
        Err(AppError::UserNotFound) => {
            tracing::info!("Login requested for unknown email");
            return Ok(generic_response);
        }
        Err(e) => return Err(e),
    };

    if !user.is_active {
        state
            .auth_service
            .create_audit_log(CreateAuditLog::new("login_rejected_inactive").with_user(user.id))
            .await?;
        return Ok(generic_response);
    }

    let Some(email) = user.email.clone() else {
        tracing::error!(user_id = %user.id, "User found by email lookup has no email");
        return Ok(generic_response);
    };

    let state_for_task = state.clone();
    tokio::spawn(async move {
        let result: AppResult<()> = async {
            let (magic_link_token, code) = state_for_task
                .auth_service
                .create_auth_tokens(user.id)
                .await?;
            state_for_task
                .mail_service
                .send_auth_email(&email, &user.display_name(), &magic_link_token, &code)
                .await?;
            state_for_task
                .auth_service
                .create_audit_log(CreateAuditLog::new("login_requested").with_user(user.id))
                .await?;
            Ok(())
        }
        .await;
        if let Err(e) = result {
            tracing::error!(user_id = %user.id, "Failed to send login email: {}", e);
        }
    });

    Ok(generic_response)
}

// POST /api/auth/verify - Verify code or magic link token, get JWT
pub async fn verify(
    State(state): State<Arc<AppState>>,
    Json(req): Json<VerifyRequest>,
) -> AppResult<impl IntoResponse> {
    // Determine verification method based on provided fields
    let (user, audit_action) = match (&req.token, &req.email, &req.code) {
        // Magic link token provided
        (Some(token), _, _) => {
            let user = state.auth_service.verify_magic_link(token).await?;
            (user, "login_success_magic_link")
        }
        // Email + code provided
        (None, Some(email), Some(code)) => {
            let user = state.auth_service.verify_code(email, code).await?;
            (user, "login_success_code")
        }
        // Invalid request
        _ => {
            return Err(AppError::Validation(
                "Provide either 'token' or both 'email' and 'code'".to_string(),
            ));
        }
    };

    // Deactivated accounts get the same error as bad credentials (no status leak).
    if !user.is_active {
        return Err(AppError::InvalidCredentials);
    }

    let jwt = state.auth_service.generate_jwt(&user)?;
    let refresh_token = state.auth_service.create_refresh_token(user.id).await?;

    // Audit log
    state
        .auth_service
        .create_audit_log(CreateAuditLog::new(audit_action).with_user(user.id))
        .await?;

    // Get user with permissions for response
    let user_with_perms = state
        .auth_service
        .get_user_with_permissions(user.id)
        .await?;

    let has_avatar = state
        .auth_service
        .user_has_avatar(user_with_perms.id)
        .await?;
    let prefs = state
        .auth_service
        .get_overview_calendar_preferences(user_with_perms.id)
        .await?;

    // Web clients get HttpOnly session cookies (F1); the body tokens remain
    // for the mobile app, which stores them in its secure keychain.
    let jar = session_cookies(&state, &jwt, &refresh_token);

    Ok((
        jar,
        Json(AuthResponse {
            token: jwt,
            refresh_token,
            user: UserResponse {
                id: user_with_perms.id.to_string(),
                name: user_with_perms.display_name(),
                email: user_with_perms.email.clone(),
                handle: user_with_perms.handle,
                is_active: user_with_perms.is_active,
                roles: user_with_perms.roles,
                permissions: user_with_perms.permissions,
                entity_names: user_with_perms.entity_names,
                has_avatar,
                active_member_internship: None,
                overview_calendar_window_mode: prefs.overview_calendar_window_mode,
                overview_calendar_window_days: prefs.overview_calendar_window_days,
                overview_calendar_window_events: prefs.overview_calendar_window_events,
                overview_dashboard_widgets: prefs.overview_dashboard_widgets.clone(),
                recent_interventions_hours: prefs.recent_interventions_hours,
                overview_current_shift_expanded: prefs.overview_current_shift_expanded,
                overview_rosters_expanded: prefs.overview_rosters_expanded,
                mobile_tab_bar: prefs.mobile_tab_bar.clone(),
            },
        }),
    ))
}

// POST /api/auth/refresh - rotate refresh token and issue new JWT
pub async fn refresh(
    State(state): State<Arc<AppState>>,
    jar: CookieJar,
    Json(req): Json<RefreshRequest>,
) -> AppResult<impl IntoResponse> {
    // Body token (mobile) wins over the HttpOnly cookie (web).
    let presented = req
        .refresh_token
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .or_else(|| jar.get(REFRESH_COOKIE).map(|c| c.value().to_string()))
        .ok_or(AppError::InvalidToken)?;

    let (user, refresh_token) = state
        .auth_service
        .rotate_refresh_token(presented.trim())
        .await?;

    if !user.is_active {
        return Err(AppError::Forbidden("Account is deactivated".to_string()));
    }

    let jwt = state.auth_service.generate_jwt(&user)?;
    let user_with_perms = state
        .auth_service
        .get_user_with_permissions(user.id)
        .await?;
    let has_avatar = state
        .auth_service
        .user_has_avatar(user_with_perms.id)
        .await?;
    let prefs = state
        .auth_service
        .get_overview_calendar_preferences(user_with_perms.id)
        .await?;

    // Rotate the cookies alongside the rotated tokens.
    let jar = session_cookies(&state, &jwt, &refresh_token);

    Ok((
        jar,
        Json(AuthResponse {
            token: jwt,
            refresh_token,
            user: UserResponse {
                id: user_with_perms.id.to_string(),
                name: user_with_perms.display_name(),
                email: user_with_perms.email.clone(),
                handle: user_with_perms.handle,
                is_active: user_with_perms.is_active,
                roles: user_with_perms.roles,
                permissions: user_with_perms.permissions,
                entity_names: user_with_perms.entity_names,
                has_avatar,
                active_member_internship: None,
                overview_calendar_window_mode: prefs.overview_calendar_window_mode,
                overview_calendar_window_days: prefs.overview_calendar_window_days,
                overview_calendar_window_events: prefs.overview_calendar_window_events,
                overview_dashboard_widgets: prefs.overview_dashboard_widgets.clone(),
                recent_interventions_hours: prefs.recent_interventions_hours,
                overview_current_shift_expanded: prefs.overview_current_shift_expanded,
                overview_rosters_expanded: prefs.overview_rosters_expanded,
                mobile_tab_bar: prefs.mobile_tab_bar.clone(),
            },
        }),
    ))
}

// GET /api/auth/me - Get current user
/// GET /api/auth/me/export - Everything stored about the caller, as a JSON download
/// (GDPR Art. 15 / 20).
pub async fn export_my_data(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    let document = state.user_data_service.export(auth_user.id).await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("user_data_exported")
                .with_user(auth_user.id)
                .with_resource("user", auth_user.id),
        )
        .await?;

    Ok((
        [
            (
                axum::http::header::CONTENT_DISPOSITION,
                "attachment; filename=\"oscar-meine-daten.json\"",
            ),
            (axum::http::header::CACHE_CONTROL, "no-store"),
        ],
        Json(document),
    ))
}

#[derive(Debug, Deserialize)]
pub struct OwnAuditLogQuery {
    #[serde(default = "default_own_audit_limit")]
    pub limit: i64,
    #[serde(default)]
    pub offset: i64,
}

fn default_own_audit_limit() -> i64 {
    25
}

/// GET /api/auth/me/audit-log - The caller's own audit entries (GDPR Art. 15), newest first.
pub async fn my_audit_log(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Query(q): Query<OwnAuditLogQuery>,
) -> AppResult<impl IntoResponse> {
    let (items, total) = state
        .auth_service
        .list_own_audit_logs(auth_user.id, q.limit, q.offset)
        .await?;
    Ok(Json(json!({ "items": items, "total": total })))
}

pub async fn me(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    let active_member_internship = state
        .internship_request_service
        .get_active_member_internship_for_user(auth_user.id)
        .await?;

    let has_avatar = state.auth_service.user_has_avatar(auth_user.id).await?;

    let prefs = state
        .auth_service
        .get_overview_calendar_preferences(auth_user.id)
        .await?;

    let mut response = UserResponse::from(&auth_user);
    response.has_avatar = has_avatar;
    response.active_member_internship = active_member_internship;
    response = response.with_overview_calendar_prefs(&prefs);
    Ok(Json(response))
}

/// GET /api/auth/me/calendars — department iCal feeds with user-specific visibility window.
pub async fn get_overview_calendars(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "calendars:read")?;

    let prefs = state
        .auth_service
        .get_overview_calendar_preferences(auth_user.id)
        .await?;
    let can_manage = auth_user.has_permission(crate::services::calendars::PERMISSION_MANAGE);
    let payload = state
        .kiosk_ical_service
        .calendars_for_overview(auth_user.id, can_manage, &prefs)
        .await?;
    Ok(Json(payload))
}

/// PATCH /api/auth/me/preferences — user preferences (`self:update`).
pub async fn patch_my_preferences(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Json(req): Json<PatchUserPreferencesRequest>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "self:update")?;

    let prefs = state
        .auth_service
        .patch_user_preferences(auth_user.id, &req)
        .await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("self_preferences_updated")
                .with_user(auth_user.id)
                .with_resource("user", auth_user.id)
                .with_details(json!({
                    "overviewCalendarWindowMode": prefs.overview_calendar_window_mode,
                    "overviewCalendarWindowDays": prefs.overview_calendar_window_days,
                    "overviewCalendarWindowEvents": prefs.overview_calendar_window_events,
                    "overviewDashboardWidgets": prefs.overview_dashboard_widgets,
                    "recentInterventionsHours": prefs.recent_interventions_hours,
                    "overviewCurrentShiftExpanded": prefs.overview_current_shift_expanded,
                    "overviewRostersExpanded": prefs.overview_rosters_expanded,
                    "mobileTabBar": prefs.mobile_tab_bar,
                })),
        )
        .await?;

    let active_member_internship = state
        .internship_request_service
        .get_active_member_internship_for_user(auth_user.id)
        .await?;
    let has_avatar = state.auth_service.user_has_avatar(auth_user.id).await?;

    let mut response = UserResponse::from(&auth_user);
    response.has_avatar = has_avatar;
    response.active_member_internship = active_member_internship;
    response = response.with_overview_calendar_prefs(&prefs);
    Ok(Json(response))
}

/// GET /api/auth/me/home-assistant/roster-status - for Home Assistant integration.
pub async fn get_home_assistant_roster_status(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "integrations:home_assistant")?;

    let status = state
        .roster_service
        .get_home_assistant_roster_status(auth_user.id)
        .await?;

    let active_intervention = match (status.unit_id, status.roster_name.as_deref()) {
        (Some(unit_id), Some(unit_name)) => {
            state
                .alarm_service
                .has_active_intervention_for_unit(unit_id, unit_name)
                .await?
        }
        _ => false,
    };

    Ok(Json(HomeAssistantRosterStatusResponse {
        assigned: status.assigned,
        roster_name: status.roster_name,
        active_intervention,
    }))
}

/// GET /api/auth/me/home-assistant/token - token configured flag (JWT only).
pub async fn get_home_assistant_token_status(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "integrations:home_assistant")?;

    let configured = state
        .auth_service
        .has_home_assistant_token(auth_user.id)
        .await?;
    Ok(Json(HomeAssistantTokenStatusResponse { configured }))
}

/// POST /api/auth/me/home-assistant/token - create or rotate token (JWT only).
pub async fn issue_home_assistant_token(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "integrations:home_assistant")?;

    let token = state
        .auth_service
        .issue_home_assistant_token(auth_user.id)
        .await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("home_assistant_token_issued")
                .with_user(auth_user.id)
                .with_resource("user", auth_user.id)
                .with_details(json!({})),
        )
        .await?;

    Ok(Json(HomeAssistantTokenIssueResponse { token }))
}

/// DELETE /api/auth/me/home-assistant/token - revoke token (JWT only).
pub async fn delete_home_assistant_token(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "integrations:home_assistant")?;

    state
        .auth_service
        .revoke_home_assistant_token(auth_user.id)
        .await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("home_assistant_token_revoked")
                .with_user(auth_user.id)
                .with_resource("user", auth_user.id)
                .with_details(json!({})),
        )
        .await?;

    Ok(Json(MessageResponse {
        message: "Home Assistant token revoked.".to_string(),
    }))
}

#[derive(Debug, Deserialize)]
pub struct UpdateSelfRequest {
    pub email: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegisterPushTokenPayload {
    pub token: String,
    pub platform: String,
    pub app_version: String,
    pub device_name: Option<String>,
}

/// PATCH /api/auth/me - Update own email (`self:update`)
pub async fn patch_me(
    State(state): State<Arc<AppState>>,
    jar: CookieJar,
    Extension(auth_user): Extension<AuthUser>,
    Json(req): Json<UpdateSelfRequest>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "self:update")?;

    let old_email = auth_user.email.clone();
    let requested = crate::validation::normalize_email(&req.email);
    let user = state.auth_service.get_user_by_id(auth_user.id).await?;
    let mut message = "E-Mail unveraendert.".to_string();

    if old_email.as_deref().map(crate::validation::normalize_email) != Some(requested.clone()) {
        let (new_email, token) = state
            .auth_service
            .request_email_change(auth_user.id, &requested)
            .await?;
        // The change applies only once the new address's owner opens the link.
        state
            .mail_service
            .send_email_change_confirmation(&new_email, &user.display_name(), &token)
            .await?;
        if let Some(old) = old_email.as_deref() {
            if let Err(e) = state
                .mail_service
                .send_email_change_notice(old, &user.display_name(), &new_email, false)
                .await
            {
                tracing::warn!(user_id = %auth_user.id, "Failed to notify old address: {e}");
            }
        }
        state
            .auth_service
            .create_audit_log(
                CreateAuditLog::new("email_change_requested")
                    .with_user(auth_user.id)
                    .with_resource("user", auth_user.id)
                    .with_details(json!({ "newEmail": new_email })),
            )
            .await?;
        message = format!("Bestaetigungslink an {new_email} gesendet. Die Adresse aendert sich erst nach der Bestaetigung.");
    }

    let active_member_internship = state
        .internship_request_service
        .get_active_member_internship_for_user(auth_user.id)
        .await?;
    let has_avatar = state.auth_service.user_has_avatar(auth_user.id).await?;
    let prefs = state
        .auth_service
        .get_overview_calendar_preferences(auth_user.id)
        .await?;

    let mut response = UserResponse::from(&auth_user);
    response.email = user.email.clone();
    response.name = user.display_name();
    response.has_avatar = has_avatar;
    response.active_member_internship = active_member_internship;
    response = response.with_overview_calendar_prefs(&prefs);
    Ok((
        jar,
        Json(json!({
            "user": response,
            "sessionRevoked": false,
            "emailChangePending": message.starts_with("Bestaetigungslink"),
            "message": message,
        })),
    ))
}

#[derive(Debug, Deserialize)]
pub struct ConfirmEmailRequest {
    pub token: String,
}

/// POST /api/auth/confirm-email (public) - applies a pending email change. The token, mailed
/// to the new address, is the proof of ownership; every session of the account ends.
pub async fn confirm_email_change(
    State(state): State<Arc<AppState>>,
    Json(req): Json<ConfirmEmailRequest>,
) -> AppResult<impl IntoResponse> {
    let (user, old_email) = state.auth_service.confirm_email_change(&req.token).await?;
    drop_push_devices(&state, user.id, "email_changed").await?;
    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("email_changed")
                .with_user(user.id)
                .with_resource("user", user.id)
                .with_details(json!({ "oldEmail": old_email, "newEmail": user.email })),
        )
        .await?;
    if let (Some(old), Some(new)) = (old_email.as_deref(), user.email.as_deref()) {
        if let Err(e) = state
            .mail_service
            .send_email_change_notice(old, &user.display_name(), new, true)
            .await
        {
            tracing::warn!(user_id = %user.id, "Failed to notify old address: {e}");
        }
    }
    Ok(Json(MessageResponse {
        message: "E-Mail-Adresse bestaetigt. Bitte melde dich neu an.".to_string(),
    }))
}

/// GET /api/auth/me/avatar
pub async fn get_my_avatar(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<Response> {
    require_permission(&auth_user, "self:update")?;

    let Some(avatar) = state.auth_service.get_avatar(auth_user.id).await? else {
        return Err(AppError::NotFound("Kein Profilbild gespeichert.".into()));
    };

    let ct = HeaderValue::from_str(&avatar.content_type)
        .map_err(|_| AppError::Internal("Invalid stored content type".into()))?;

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, ct)
        .header(header::CACHE_CONTROL, "private, max-age=3600")
        .body(Body::from(avatar.bytes))
        .map_err(|e| AppError::Internal(format!("Response build: {e}")))
}

/// POST /api/auth/me/avatar (multipart field `file`)
pub async fn post_my_avatar(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    mut multipart: Multipart,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "self:update")?;

    let mut file_bytes: Option<Vec<u8>> = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::Validation(format!("Multipart: {e}")))?
    {
        if field.name() != Some("file") {
            continue;
        }
        let data = field
            .bytes()
            .await
            .map_err(|e| AppError::Validation(format!("Datei lesen: {e}")))?;
        if data.len() > AVATAR_MAX_UPLOAD_BYTES {
            return Err(AppError::Validation(
                "Datei zu gross (max. 5 MB).".to_string(),
            ));
        }
        file_bytes = Some(data.to_vec());
        break;
    }

    let raw = file_bytes
        .ok_or_else(|| AppError::Validation("Keine Datei im Feld 'file'.".to_string()))?;

    let (bytes, content_type) =
        tokio::task::spawn_blocking(move || avatar_image::normalize_avatar_image(&raw))
            .await
            .map_err(|e| AppError::Internal(format!("Avatar-Verarbeitung: {e}")))??;

    state
        .auth_service
        .upsert_avatar(auth_user.id, content_type, &bytes)
        .await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("self_avatar_updated")
                .with_user(auth_user.id)
                .with_resource("user", auth_user.id)
                .with_details(json!({})),
        )
        .await?;

    Ok(Json(MessageResponse {
        message: "Profilbild gespeichert.".to_string(),
    }))
}

/// DELETE /api/auth/me/avatar
pub async fn delete_my_avatar(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    require_permission(&auth_user, "self:update")?;

    let removed = state.auth_service.delete_avatar(auth_user.id).await?;
    if !removed {
        return Err(AppError::NotFound("Kein Profilbild gespeichert.".into()));
    }

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("self_avatar_removed")
                .with_user(auth_user.id)
                .with_resource("user", auth_user.id)
                .with_details(json!({})),
        )
        .await?;

    Ok(Json(MessageResponse {
        message: "Profilbild entfernt.".to_string(),
    }))
}

/// All of the user's sessions just ended; their devices must stop receiving alarms too
/// (a phone that cannot refresh any more would otherwise keep showing them).
async fn drop_push_devices(state: &AppState, user_id: uuid::Uuid, reason: &str) -> AppResult<()> {
    let removed = state
        .push_notification_service
        .remove_all_for_user(user_id)
        .await?;
    if removed > 0 {
        state
            .auth_service
            .create_audit_log(
                CreateAuditLog::new("push_tokens_pruned")
                    .with_user(user_id)
                    .with_resource("user", user_id)
                    .with_details(json!({ "reason": reason, "count": removed })),
            )
            .await?;
    }
    Ok(())
}

// POST /api/auth/logout - revokes refresh tokens and denylists the access token
pub async fn logout(
    State(state): State<Arc<AppState>>,
    jar: CookieJar,
    Extension(auth_user): Extension<AuthUser>,
    Extension(claims): Extension<crate::services::auth::Claims>,
) -> AppResult<impl IntoResponse> {
    state
        .auth_service
        .revoke_refresh_tokens_for_user(auth_user.id)
        .await?;

    // Denylist the presented access token so it dies now, not at `exp` (B4).
    state.auth_service.revoke_jwt(&claims).await?;
    drop_push_devices(&state, auth_user.id, "logout").await?;

    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("logout")
                .with_user(auth_user.id)
                .with_resource("user", auth_user.id)
                .with_details(json!({})),
        )
        .await?;

    Ok((
        clear_session_cookies(jar),
        Json(MessageResponse {
            message: "Logged out successfully".to_string(),
        }),
    ))
}

/// DELETE /api/auth/me - deletes the caller's own account (App Store guideline 5.1.1(v)).
///
/// The same erasure as `DELETE /api/admin/users/:id` (`UserDataService::erase`): the account
/// becomes an anonymous placeholder and loses its devices, tokens, memberships and avatar, so
/// nothing keeps delivering alarms to it. The last administrator cannot delete itself.
pub async fn delete_me(
    State(state): State<Arc<AppState>>,
    jar: CookieJar,
    Extension(auth_user): Extension<AuthUser>,
    Extension(claims): Extension<crate::services::auth::Claims>,
) -> AppResult<impl IntoResponse> {
    if state
        .auth_service
        .is_last_administrator(auth_user.id)
        .await?
    {
        return Err(AppError::Forbidden(
            "Das letzte Administrator-Konto kann nicht gelöscht werden".to_string(),
        ));
    }

    state.user_data_service.erase(auth_user.id).await?;
    // Refresh tokens went with the erasure; denylist the presented access token so it stops
    // working before `exp` as well.
    state.auth_service.revoke_jwt(&claims).await?;

    // Written after the erasure, so it survives the scrub of the account's audit details.
    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("account_deleted")
                .with_resource("user", auth_user.id)
                .with_details(json!({ "self_service": true })),
        )
        .await?;

    Ok((
        clear_session_cookies(jar),
        Json(MessageResponse {
            message: "Account deleted".to_string(),
        }),
    ))
}

/// POST /api/auth/me/push-token - register an APNs/FCM device token for the
/// authenticated user. Expo tokens are rejected with 400 (the Expo app ignores it).
pub async fn register_my_push_token(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Json(payload): Json<RegisterPushTokenPayload>,
) -> AppResult<impl IntoResponse> {
    // The route group allows multi-MiB bodies; these are small device facts.
    fn clip(value: &str, max_chars: usize) -> String {
        value
            .trim()
            .chars()
            .filter(|c| !c.is_control())
            .take(max_chars)
            .collect()
    }
    let push_token = payload.token.trim().to_string();
    let platform = payload.platform.trim().to_lowercase();
    let app_version = clip(&payload.app_version, 32);
    let device_name = payload
        .device_name
        .map(|name| clip(&name, 100))
        .filter(|name| !name.is_empty());

    state
        .push_notification_service
        .register_push_token(RegisterPushTokenRequest {
            user_id: auth_user.id,
            push_token: push_token.clone(),
            platform: platform.clone(),
            app_version: app_version.clone(),
            device_name: device_name.clone(),
        })
        .await?;

    // Never the token itself: the suffix is enough to correlate with a device.
    state
        .auth_service
        .create_audit_log(
            CreateAuditLog::new("push_token_registered")
                .with_user(auth_user.id)
                .with_resource("user", auth_user.id)
                .with_details(json!({
                    "platform": platform,
                    "appVersion": app_version,
                    "deviceName": device_name,
                    "tokenSuffix": crate::services::push_notifications::token_suffix(&push_token),
                })),
        )
        .await?;

    Ok(Json(MessageResponse {
        message: "Push token registered".to_string(),
    }))
}

#[derive(Debug, Deserialize)]
pub struct UnregisterPushTokenPayload {
    pub token: String,
}

/// DELETE /api/auth/me/push-token - drop one of the caller's own device tokens.
/// The apps call it on sign-out (while the access token is still valid) so a
/// shared phone stops receiving the previous user's alarms and the next user can
/// register it. Idempotent: an unknown token is not an error.
pub async fn unregister_my_push_token(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
    Json(payload): Json<UnregisterPushTokenPayload>,
) -> AppResult<impl IntoResponse> {
    let token = payload.token.trim().to_string();
    let removed = state
        .push_notification_service
        .unregister_push_token(auth_user.id, &token)
        .await?;

    if removed > 0 {
        state
            .auth_service
            .create_audit_log(
                CreateAuditLog::new("push_token_unregistered")
                    .with_user(auth_user.id)
                    .with_resource("user", auth_user.id)
                    .with_details(json!({
                        "tokenSuffix": crate::services::push_notifications::token_suffix(&token),
                    })),
            )
            .await?;
    }

    Ok(Json(MessageResponse {
        message: "Push token removed".to_string(),
    }))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TestPushNotificationResponse {
    pub device_count: u32,
    pub sent_count: u32,
}

/// POST /api/auth/me/push-token/test - send a test push to the user's registered devices.
pub async fn send_my_test_push_notification(
    State(state): State<Arc<AppState>>,
    Extension(auth_user): Extension<AuthUser>,
) -> AppResult<impl IntoResponse> {
    let result = state
        .push_notification_service
        .send_test_notification(auth_user.id)
        .await?;

    Ok(Json(result))
}
