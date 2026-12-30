use axum::{
    body::Body,
    extract::{Request, State},
    http::{
        header::{AUTHORIZATION, WWW_AUTHENTICATE},
        HeaderMap, HeaderValue, Method, StatusCode,
    },
    middleware::Next,
    response::{IntoResponse, Response},
};
use uuid::Uuid;

use crate::{
    error::AppError, handlers::AppState, services::caldav_access::DavAuth, services::AuthService,
};

use std::sync::Arc;

/// Authenticated user with their roles, permissions, and entity names
#[derive(Clone, Debug)]
pub struct AuthUser {
    pub id: Uuid,
    pub email: Option<String>,
    pub name: String,
    pub handle: String,
    pub is_active: bool,
    pub roles: Vec<String>,
    pub permissions: Vec<String>,
    pub entity_names: Vec<String>,
}

impl AuthUser {
    pub fn has_permission(&self, permission: &str) -> bool {
        self.permissions.contains(&permission.to_string())
    }

    pub fn has_any_permission(&self, permissions: &[&str]) -> bool {
        permissions.iter().any(|p| self.has_permission(p))
    }

    pub fn has_all_permissions(&self, permissions: &[&str]) -> bool {
        permissions.iter().all(|p| self.has_permission(p))
    }

    pub fn has_role(&self, role: &str) -> bool {
        self.roles.contains(&role.to_string())
    }

    pub fn is_admin(&self) -> bool {
        self.has_role("admin")
    }
}

pub async fn auth_middleware(
    State(auth_service): State<Arc<AuthService>>,
    mut request: Request<Body>,
    next: Next,
) -> Result<Response, AppError> {
    // Bearer header (mobile / API clients) or the HttpOnly session cookie (web).
    let token = match request
        .headers()
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
    {
        Some(bearer) => bearer.to_string(),
        None => axum_extra::extract::cookie::CookieJar::from_headers(request.headers())
            .get(crate::handlers::auth::ACCESS_COOKIE)
            .map(|c| c.value().to_string())
            .ok_or(AppError::Unauthorized)?,
    };

    let claims = auth_service.verify_jwt(&token)?;

    // Tokens denylisted via logout are dead even though their signature/expiry
    // would still pass (B4).
    if auth_service.is_jwt_revoked(&claims).await? {
        return Err(AppError::Unauthorized);
    }

    // Get user with full permissions
    let user_with_perms = auth_service.get_user_with_permissions(claims.sub).await?;

    // Check if user is active
    if !user_with_perms.is_active {
        return Err(AppError::Forbidden("Account is deactivated".to_string()));
    }

    let auth_user = AuthUser {
        id: user_with_perms.id,
        email: user_with_perms.email.clone(),
        name: user_with_perms.display_name(),
        handle: user_with_perms.handle.clone(),
        is_active: user_with_perms.is_active,
        roles: user_with_perms.roles.clone(),
        permissions: user_with_perms.permissions.clone(),
        entity_names: user_with_perms.entity_names.clone(),
    };

    request.extensions_mut().insert(auth_user);
    // The logout handler needs the token's claims (jti/exp) to denylist it.
    request.extensions_mut().insert(claims);

    Ok(next.run(request).await)
}

pub async fn home_assistant_auth_middleware(
    State(auth_service): State<Arc<AuthService>>,
    mut request: Request<Body>,
    next: Next,
) -> Result<Response, AppError> {
    let auth_header = request
        .headers()
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .ok_or(AppError::Unauthorized)?;

    let token = auth_header
        .strip_prefix("Bearer ")
        .ok_or(AppError::Unauthorized)?;

    let user_id = auth_service
        .resolve_home_assistant_user_id(token)
        .await?
        .ok_or(AppError::Unauthorized)?;

    let user_with_perms = auth_service.get_user_with_permissions(user_id).await?;
    if !user_with_perms.is_active {
        return Err(AppError::Forbidden("Account is deactivated".to_string()));
    }

    let auth_user = AuthUser {
        id: user_with_perms.id,
        email: user_with_perms.email.clone(),
        name: user_with_perms.display_name(),
        handle: user_with_perms.handle.clone(),
        is_active: user_with_perms.is_active,
        roles: user_with_perms.roles.clone(),
        permissions: user_with_perms.permissions.clone(),
        entity_names: user_with_perms.entity_names.clone(),
    };

    request.extensions_mut().insert(auth_user);
    Ok(next.run(request).await)
}

/// The one challenge every refused `/dav` request gets — unknown user, wrong password and
/// missing role look identical.
fn dav_unauthorized() -> Response {
    let mut res = StatusCode::UNAUTHORIZED.into_response();
    res.headers_mut().insert(
        WWW_AUTHENTICATE,
        HeaderValue::from_static("Basic realm=\"Oscar\""),
    );
    res
}

/// Standard base64 (RFC 4648 §4), padding optional.
fn decode_base64(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buffer: u32 = 0;
    let mut bits = 0u32;
    for c in input.trim().trim_end_matches('=').bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        buffer = (buffer << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    Some(out)
}

/// `Authorization: Basic <user:password>`.
fn basic_credentials(headers: &HeaderMap) -> Option<(String, String)> {
    let value = headers.get(AUTHORIZATION)?.to_str().ok()?;
    let (scheme, encoded) = value.trim().split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("basic") {
        return None;
    }
    let decoded = String::from_utf8(decode_base64(encoded)?).ok()?;
    let (user, password) = decoded.split_once(':')?;
    Some((user.to_string(), password.to_string()))
}

/// HTTP Basic with an app password for the CalDAV surface (`handlers/dav.rs`). OPTIONS passes
/// without credentials (clients probe capabilities first). Permission and active status are
/// checked on every request; 10 bad attempts from one IP lock it out for the rest of a
/// 15-minute window (a revoked or no-longer-authorised device retrying does not count).
pub async fn dav_basic_auth_middleware(
    State(app): State<Arc<AppState>>,
    mut request: Request<Body>,
    next: Next,
) -> Response {
    let access = &app.caldav_access_service;
    if !access.is_enabled() {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }
    if request.method() == Method::OPTIONS {
        return next.run(request).await;
    }
    // Without a known client IP there is no fair bucket to count in; skip the lockout.
    let ip = crate::middleware::client_ip::client_ip_for_audit();
    if ip.as_deref().is_some_and(|ip| access.is_locked_out(ip)) {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    }
    let Some((username, password)) = basic_credentials(request.headers()) else {
        // Clients send one unauthenticated request to get the challenge: not a failure.
        return dav_unauthorized();
    };
    match access
        .authenticate(&username, &password, ip.as_deref())
        .await
    {
        Ok(DavAuth::Granted(principal)) => {
            request.extensions_mut().insert(principal);
            next.run(request).await
        }
        Ok(DavAuth::BadCredentials) => {
            if let Some(ip) = ip.as_deref() {
                access.record_failure(ip);
            }
            dav_unauthorized()
        }
        Ok(DavAuth::Stale) => dav_unauthorized(),
        Err(e) => {
            tracing::error!("CalDAV authentication failed: {e}");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

pub async fn kiosk_display_auth_middleware(
    State(app): State<Arc<AppState>>,
    mut request: Request<Body>,
    next: Next,
) -> Result<Response, AppError> {
    let auth_header = request
        .headers()
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .ok_or(AppError::Unauthorized)?;

    let token = auth_header
        .strip_prefix("Bearer ")
        .ok_or(AppError::Unauthorized)?;

    let display = app
        .kiosk_display_service
        .resolve_by_token(token)
        .await?
        .ok_or(AppError::Unauthorized)?;

    request.extensions_mut().insert(display);
    Ok(next.run(request).await)
}

/// Macro-like helper to check permissions in handlers
pub fn require_permission(auth_user: &AuthUser, permission: &str) -> Result<(), AppError> {
    if auth_user.has_permission(permission) {
        Ok(())
    } else {
        Err(AppError::Forbidden(format!(
            "Missing required permission: {permission}"
        )))
    }
}

/// Permissions a group manager may hand out without holding them: the internship markers
/// that `chef_unite_formation` assigns through the Praxisbegleiter / Schichtbegleiter groups,
/// and `users:activate`, which rides on the Praxisbegleiter role and can only activate a
/// member account that passes [`require_can_grant`] itself.
pub const DELEGABLE_PERMISSIONS: &[&str] = &[
    "internship_preceptor",
    "internship_shift_companion",
    "users:activate",
];

/// No-escalation rule for RBAC administration: the caller may only hand out, take away or
/// take over (by editing an account) permissions they hold themselves. Without it
/// `groups:manage_users` alone is admin-equivalent — the holder adds themselves to
/// `Administratoren`.
pub fn require_can_grant(auth_user: &AuthUser, permissions: &[String]) -> Result<(), AppError> {
    let exceeds = permissions.iter().any(|permission| {
        !auth_user.has_permission(permission)
            && !DELEGABLE_PERMISSIONS.contains(&permission.as_str())
    });
    if exceeds {
        Err(AppError::Forbidden(
            "This would grant or affect permissions you do not hold yourself".into(),
        ))
    } else {
        Ok(())
    }
}

pub fn require_any_permission(auth_user: &AuthUser, permissions: &[&str]) -> Result<(), AppError> {
    if auth_user.has_any_permission(permissions) {
        Ok(())
    } else {
        Err(AppError::Forbidden(format!(
            "Missing required permissions: {}",
            permissions.join(" or ")
        )))
    }
}

pub fn require_role(auth_user: &AuthUser, role: &str) -> Result<(), AppError> {
    if auth_user.has_role(role) {
        Ok(())
    } else {
        Err(AppError::Forbidden(format!(
            "Missing required role: {role}"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_basic_credentials() {
        let mut headers = HeaderMap::new();
        // "MUMA01:abcd-efgh"
        headers.insert(
            AUTHORIZATION,
            HeaderValue::from_static("Basic TVVNQTAxOmFiY2QtZWZnaA=="),
        );
        assert_eq!(
            basic_credentials(&headers),
            Some(("MUMA01".into(), "abcd-efgh".into()))
        );
        headers.insert(AUTHORIZATION, HeaderValue::from_static("Bearer xyz"));
        assert_eq!(basic_credentials(&headers), None);
        headers.insert(AUTHORIZATION, HeaderValue::from_static("Basic !!!"));
        assert_eq!(basic_credentials(&headers), None);
    }

    #[test]
    fn challenge_names_the_oscar_realm() {
        let res = dav_unauthorized();
        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(
            res.headers().get(WWW_AUTHENTICATE).unwrap(),
            "Basic realm=\"Oscar\""
        );
    }
}
