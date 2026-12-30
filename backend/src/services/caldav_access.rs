//! CalDAV access for native calendar apps: per-device app passwords, HTTP Basic verification for
//! `/dav`, single-use configuration-profile tickets and the iOS `.mobileconfig`.
//!
//! The `calendars:caldav` permission (system role `calendar_manager`) only unlocks the protocol.
//! Which calendars a device sees, and whether it may write them, is decided per calendar by
//! `CalendarService` exactly as in the app. Permission and active status are re-checked on every
//! request, so removing someone from the role or deactivating them cuts access at once.
//!
//! Passwords are stored like every other token (Argon2 `token_hash` + SHA-256 `token_lookup`);
//! the plaintext is returned once and never stored. A redeemed profile ticket issues a fresh
//! password into the profile it serves, so a ticket never holds one either.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::config::CalDavConfig;
use crate::error::{AppError, AppResult};
use crate::services::profile_signing::ProfileSigner;
use crate::services::AuthService;

pub const PERMISSION_CALDAV: &str = "calendars:caldav";
pub const MAX_ACTIVE_APP_PASSWORDS: i64 = 10;
const MAX_NAME_CHARS: usize = 100;
/// A verified password skips Argon2 for this long (phones send a burst of requests per sync).
const AUTH_CACHE_TTL: Duration = Duration::from_secs(60);
const FAILURE_WINDOW: Duration = Duration::from_secs(15 * 60);
/// Bad attempts per IP and window; the next one is answered with 429 until the window ends.
const MAX_FAILURES: u32 = 10;
const LAST_USED_INTERVAL: Duration = Duration::from_secs(5 * 60);
const TICKET_TTL_MINUTES: i64 = 10;
/// Bounds the in-memory maps; expired entries are pruned when a map grows past this.
const MAX_TRACKED_ENTRIES: usize = 10_000;

/// 120 random bits, RFC 4648 base32 → 24 characters, shown in groups of four.
const PASSWORD_BYTES: usize = 15;
const PASSWORD_CHARS: usize = 24;
const PASSWORD_GROUP: usize = 4;
const BASE32_ALPHABET: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";
const TICKET_BYTES: usize = 32;

// ---- DTOs (API contract) ----

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct CalDavAppPassword {
    pub id: Uuid,
    pub name: String,
    /// First four characters of the password, for recognising a device.
    #[sqlx(rename = "token_prefix")]
    pub prefix: String,
    pub created_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalDavAccount {
    pub server_url: String,
    pub principal_url: String,
    pub username: String,
    pub use_ssl: bool,
    /// Active passwords, newest first.
    pub app_passwords: Vec<CalDavAppPassword>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IssuedCalDavAppPassword {
    #[serde(flatten)]
    pub app_password: CalDavAppPassword,
    /// Plaintext, shown exactly once.
    pub password: String,
    pub username: String,
    pub server_url: String,
    pub principal_url: String,
}

#[derive(Debug, Deserialize)]
pub struct IssueCalDavAppPasswordRequest {
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateCalDavProfileTicketRequest {
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalDavProfileTicket {
    pub url: String,
    pub expires_at: DateTime<Utc>,
}

/// The user behind a verified `/dav` request.
#[derive(Debug, Clone)]
pub struct DavPrincipal {
    pub user_id: Uuid,
    pub display_name: String,
    pub email: Option<String>,
    pub permissions: Vec<String>,
    pub app_password_id: Uuid,
}

impl DavPrincipal {
    pub fn has_permission(&self, permission: &str) -> bool {
        self.permissions.iter().any(|p| p == permission)
    }
}

/// Outcome of verifying Basic credentials. Every refusal is the same 401 to the client.
#[derive(Debug)]
pub enum DavAuth {
    Granted(DavPrincipal),
    /// Not a valid password: counts toward the per-IP lockout.
    BadCredentials,
    /// A genuine password that may no longer sync (revoked, wrong username, user deactivated
    /// or out of the role). Not a guess, so it does not count: a stale phone retrying in the
    /// background must not lock out every other device behind the same IP.
    Stale,
}

/// A redeemed profile ticket: the password issued for it and what the profile needs.
#[derive(Debug)]
pub struct RedeemedProfile {
    pub user_id: Uuid,
    pub username: String,
    pub app_password: CalDavAppPassword,
    pub password: String,
}

// ---- Pure helpers ----

fn base32(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(5) * 8);
    let mut buffer: u32 = 0;
    let mut bits = 0u32;
    for &b in bytes {
        buffer = (buffer << 8) | u32::from(b);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(BASE32_ALPHABET[((buffer >> bits) & 31) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(BASE32_ALPHABET[((buffer << (5 - bits)) & 31) as usize] as char);
    }
    out
}

/// `abcd-efgh-ijkl-mnop-qrst-uvwx`.
fn generate_password() -> String {
    let mut bytes = [0u8; PASSWORD_BYTES];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    let raw = base32(&bytes);
    raw.as_bytes()
        .chunks(PASSWORD_GROUP)
        .map(|c| String::from_utf8_lossy(c).into_owned())
        .collect::<Vec<_>>()
        .join("-")
}

/// Hash input for a password as typed: case and group separators don't matter. `None` when it
/// cannot be an app password at all.
fn canonical_password(input: &str) -> Option<String> {
    let canonical: String = input
        .chars()
        .filter(|c| !matches!(c, '-' | ' '))
        .map(|c| c.to_ascii_lowercase())
        .collect();
    (canonical.len() == PASSWORD_CHARS && canonical.bytes().all(|b| BASE32_ALPHABET.contains(&b)))
        .then_some(canonical)
}

fn generate_ticket() -> String {
    let mut bytes = [0u8; TICKET_BYTES];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn is_ticket_shaped(ticket: &str) -> bool {
    ticket.len() == TICKET_BYTES * 2 && ticket.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Device names: trimmed, 1–100 characters, no control characters (422 otherwise).
pub fn normalize_device_name(name: &str) -> AppResult<String> {
    let trimmed = name.trim();
    let len = trimmed.chars().count();
    if len == 0 || len > MAX_NAME_CHARS || trimmed.chars().any(char::is_control) {
        return Err(AppError::Unprocessable(format!(
            "Name must be 1–{MAX_NAME_CHARS} characters without control characters"
        )));
    }
    Ok(trimmed.to_string())
}

/// `CalDAVUseSSL` / `useSsl`: the scheme of DAV_PUBLIC_URL.
pub fn uses_ssl(public_url: &str) -> bool {
    public_url
        .trim()
        .to_ascii_lowercase()
        .starts_with("https://")
}

/// Host and port of DAV_PUBLIC_URL (port defaults by scheme).
fn host_and_port(public_url: &str) -> (String, u16) {
    match reqwest::Url::parse(public_url) {
        Ok(url) => (
            url.host_str().unwrap_or_default().to_string(),
            url.port_or_known_default()
                .unwrap_or(if uses_ssl(public_url) { 443 } else { 80 }),
        ),
        Err(_) => (String::new(), 443),
    }
}

/// Escape character data for an XML property list.
pub fn plist_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if c.is_control() && !matches!(c, '\t' | '\n' | '\r') => {}
            c => out.push(c),
        }
    }
    out
}

/// Inputs of an iOS/macOS configuration profile with one `com.apple.caldav.account` payload.
pub struct MobileConfig<'a> {
    pub public_url: &'a str,
    pub principal_url: &'a str,
    pub username: &'a str,
    pub password: &'a str,
    pub device_name: &'a str,
    /// The app password's id: one profile per device, so installing a second does not replace
    /// the first.
    pub app_password_id: Uuid,
}

pub fn build_mobileconfig(p: &MobileConfig<'_>) -> String {
    let (host, port) = host_and_port(p.public_url);
    let ssl = if uses_ssl(p.public_url) {
        "<true/>"
    } else {
        "<false/>"
    };
    let id = p.app_password_id;
    let e = plist_escape;
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>PayloadContent</key>
	<array>
		<dict>
			<key>CalDAVAccountDescription</key>
			<string>Oscar</string>
			<key>CalDAVHostName</key>
			<string>{host}</string>
			<key>CalDAVPort</key>
			<integer>{port}</integer>
			<key>CalDAVPrincipalURL</key>
			<string>{principal}</string>
			<key>CalDAVUseSSL</key>
			{ssl}
			<key>CalDAVUsername</key>
			<string>{username}</string>
			<key>CalDAVPassword</key>
			<string>{password}</string>
			<key>PayloadDescription</key>
			<string>Oscar-Kalender in der Kalender-App</string>
			<key>PayloadDisplayName</key>
			<string>Oscar-Kalender</string>
			<key>PayloadIdentifier</key>
			<string>lu.osc.oscar.caldav.account.{id}</string>
			<key>PayloadType</key>
			<string>com.apple.caldav.account</string>
			<key>PayloadUUID</key>
			<string>{account_uuid}</string>
			<key>PayloadVersion</key>
			<integer>1</integer>
		</dict>
	</array>
	<key>PayloadDescription</key>
	<string>Abonniert die Oscar-Kalender, auf die Sie Zugriff haben ({device}).</string>
	<key>PayloadDisplayName</key>
	<string>Oscar-Kalender ({device})</string>
	<key>PayloadIdentifier</key>
	<string>lu.osc.oscar.caldav.{id}</string>
	<key>PayloadRemovalDisallowed</key>
	<false/>
	<key>PayloadType</key>
	<string>Configuration</string>
	<key>PayloadUUID</key>
	<string>{profile_uuid}</string>
	<key>PayloadVersion</key>
	<integer>1</integer>
</dict>
</plist>
"#,
        host = e(&host),
        principal = e(p.principal_url),
        username = e(p.username),
        password = e(p.password),
        device = e(p.device_name),
        account_uuid = Uuid::new_v4().to_string().to_uppercase(),
        profile_uuid = Uuid::new_v4().to_string().to_uppercase(),
    )
}

// ---- Service ----

struct CachedCredential {
    app_password_id: Uuid,
    user_id: Uuid,
    verified_at: Instant,
}

#[derive(Default)]
struct Memory {
    /// Verified passwords by `token_lookup`.
    credentials: Mutex<HashMap<String, CachedCredential>>,
    /// Bad attempts per client IP: (window start, count).
    failures: Mutex<HashMap<String, (Instant, u32)>>,
    /// Last `last_used_at` write per password.
    last_used: Mutex<HashMap<Uuid, Instant>>,
    /// Bumped on every revoke (under the `credentials` lock). A verification that started
    /// before a revoke does not cache its result, so a revoked password cannot be re-cached by a
    /// request that was mid-Argon2 when it was revoked.
    revocations: AtomicU64,
}

#[derive(sqlx::FromRow)]
struct CredentialRow {
    id: Uuid,
    user_id: Uuid,
    token_hash: String,
    revoked: bool,
}

#[derive(Clone)]
pub struct CalDavAccessService {
    pool: PgPool,
    auth: Arc<AuthService>,
    enabled: bool,
    /// DAV_PUBLIC_URL, no trailing slash.
    public_url: String,
    memory: Arc<Memory>,
    /// Signs `.mobileconfig` downloads when CALDAV_PROFILE_SIGNING_* is set.
    profile_signer: Option<Arc<ProfileSigner>>,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    // A panic while holding one of these maps leaves plain data behind; keep serving.
    m.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl CalDavAccessService {
    pub fn new(pool: PgPool, auth: Arc<AuthService>, config: &CalDavConfig) -> Self {
        Self {
            pool,
            auth,
            enabled: config.enabled,
            public_url: config.public_url.trim_end_matches('/').to_string(),
            memory: Arc::new(Memory::default()),
            profile_signer: config
                .profile_signing
                .as_ref()
                .map(|p| Arc::new(ProfileSigner::new(&p.cert_path, &p.key_path))),
        }
    }

    /// Startup log line about profile signing. Never fails: the exporter may write the
    /// certificate after the backend started, and each download retries.
    pub async fn log_profile_signing_status(&self) {
        let Some(signer) = self.profile_signer.clone() else {
            if self.enabled {
                tracing::info!(
                    "CalDAV profiles are sent unsigned (CALDAV_PROFILE_SIGNING_* not set)"
                );
            }
            return;
        };
        match tokio::task::spawn_blocking(move || signer.describe()).await {
            Ok(Ok(cert)) => tracing::info!("CalDAV profiles are signed with {cert}"),
            Ok(Err(e)) => tracing::warn!("CalDAV profile signing not ready, sending unsigned: {e}"),
            Err(e) => tracing::warn!("CalDAV profile signing check failed: {e}"),
        }
    }

    /// The profile signed when signing is configured and works, otherwise as it is: the ticket
    /// is already redeemed, so a signing problem must not cost the user the download.
    pub async fn sign_profile(&self, profile: String) -> Vec<u8> {
        let Some(signer) = self.profile_signer.clone() else {
            return profile.into_bytes();
        };
        let unsigned = profile.clone().into_bytes();
        match tokio::task::spawn_blocking(move || signer.sign(profile.as_bytes())).await {
            Ok(Ok(signed)) => signed,
            Ok(Err(e)) => {
                tracing::warn!("sending CalDAV profile unsigned: {e}");
                unsigned
            }
            Err(e) => {
                tracing::warn!("sending CalDAV profile unsigned: signing task failed: {e}");
                unsigned
            }
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn require_enabled(&self) -> AppResult<()> {
        if self.enabled {
            Ok(())
        } else {
            Err(AppError::ServiceUnavailable(
                "Calendar apps are not available on this server".into(),
            ))
        }
    }

    pub fn server_url(&self) -> String {
        format!("{}/dav/", self.public_url)
    }

    pub fn principal_url(&self, user_id: Uuid) -> String {
        format!("{}/dav/principals/{user_id}/", self.public_url)
    }

    pub fn public_url(&self) -> &str {
        &self.public_url
    }

    // ---- Account endpoints ----

    pub async fn account(&self, user_id: Uuid, handle: &str) -> AppResult<CalDavAccount> {
        Ok(CalDavAccount {
            server_url: self.server_url(),
            principal_url: self.principal_url(user_id),
            username: handle.to_string(),
            use_ssl: uses_ssl(&self.public_url),
            app_passwords: self.list(user_id).await?,
        })
    }

    pub async fn list(&self, user_id: Uuid) -> AppResult<Vec<CalDavAppPassword>> {
        Ok(sqlx::query_as::<_, CalDavAppPassword>(
            r#"
            SELECT id, name, token_prefix, created_at, last_used_at
              FROM caldav_app_passwords
             WHERE user_id = $1 AND revoked_at IS NULL
             ORDER BY created_at DESC, id
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?)
    }

    async fn active_count(tx: &mut Transaction<'_, Postgres>, user_id: Uuid) -> AppResult<i64> {
        Ok(sqlx::query_scalar(
            "SELECT COUNT(*) FROM caldav_app_passwords WHERE user_id = $1 AND revoked_at IS NULL",
        )
        .bind(user_id)
        .fetch_one(&mut **tx)
        .await?)
    }

    /// Issue a password inside the caller's transaction. Locks the user row so two parallel
    /// requests cannot both pass the limit.
    async fn issue_in_tx(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        user_id: Uuid,
        name: &str,
    ) -> AppResult<(CalDavAppPassword, String)> {
        sqlx::query("SELECT id FROM users WHERE id = $1 FOR UPDATE")
            .bind(user_id)
            .fetch_optional(&mut **tx)
            .await?
            .ok_or(AppError::UserNotFound)?;
        if Self::active_count(tx, user_id).await? >= MAX_ACTIVE_APP_PASSWORDS {
            return Err(AppError::Conflict(format!(
                "At most {MAX_ACTIVE_APP_PASSWORDS} devices can be connected. Remove one first."
            )));
        }
        let password = generate_password();
        let canonical = canonical_password(&password)
            .ok_or_else(|| AppError::Internal("generated password is malformed".into()))?;
        let lookup = self.auth.hash_token_lookup(&canonical);
        let auth = self.auth.clone();
        let hash = tokio::task::spawn_blocking(move || auth.hash_token(&canonical))
            .await
            .map_err(|e| AppError::Internal(format!("hash task: {e}")))??;
        let prefix: String = password.chars().take(PASSWORD_GROUP).collect();
        let row = sqlx::query_as::<_, CalDavAppPassword>(
            r#"
            INSERT INTO caldav_app_passwords (user_id, name, token_hash, token_lookup, token_prefix)
            VALUES ($1, $2, $3, $4, $5)
            RETURNING id, name, token_prefix, created_at, last_used_at
            "#,
        )
        .bind(user_id)
        .bind(name)
        .bind(&hash)
        .bind(&lookup)
        .bind(&prefix)
        .fetch_one(&mut **tx)
        .await?;
        Ok((row, password))
    }

    pub async fn issue(
        &self,
        user_id: Uuid,
        handle: &str,
        name: &str,
    ) -> AppResult<IssuedCalDavAppPassword> {
        let name = normalize_device_name(name)?;
        let mut tx = self.pool.begin().await?;
        let (app_password, password) = self.issue_in_tx(&mut tx, user_id, &name).await?;
        tx.commit().await?;
        Ok(IssuedCalDavAppPassword {
            app_password,
            password,
            username: handle.to_string(),
            server_url: self.server_url(),
            principal_url: self.principal_url(user_id),
        })
    }

    /// Revoke one of the caller's active passwords; the name for the audit log. 404 when it is
    /// someone else's or already revoked.
    pub async fn revoke(&self, user_id: Uuid, id: Uuid) -> AppResult<String> {
        let name: Option<String> = sqlx::query_scalar(
            r#"
            UPDATE caldav_app_passwords SET revoked_at = NOW()
             WHERE id = $1 AND user_id = $2 AND revoked_at IS NULL
            RETURNING name
            "#,
        )
        .bind(id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;
        let name = name.ok_or_else(|| AppError::NotFound("App password not found".into()))?;
        {
            let mut credentials = lock(&self.memory.credentials);
            self.memory.revocations.fetch_add(1, Ordering::SeqCst);
            credentials.retain(|_, c| c.app_password_id != id);
        }
        lock(&self.memory.last_used).remove(&id);
        Ok(name)
    }

    pub async fn create_profile_ticket(
        &self,
        user_id: Uuid,
        name: &str,
    ) -> AppResult<CalDavProfileTicket> {
        let name = normalize_device_name(name)?;
        let mut tx = self.pool.begin().await?;
        // Fail now rather than after the download when the device limit is reached.
        if Self::active_count(&mut tx, user_id).await? >= MAX_ACTIVE_APP_PASSWORDS {
            return Err(AppError::Conflict(format!(
                "At most {MAX_ACTIVE_APP_PASSWORDS} devices can be connected. Remove one first."
            )));
        }
        sqlx::query(
            "DELETE FROM caldav_profile_tickets WHERE expires_at < NOW() - INTERVAL '1 day'",
        )
        .execute(&mut *tx)
        .await?;
        let ticket = generate_ticket();
        let expires_at: DateTime<Utc> = sqlx::query_scalar(
            r#"
            INSERT INTO caldav_profile_tickets (ticket_lookup, user_id, name, expires_at)
            VALUES ($1, $2, $3, NOW() + make_interval(mins => $4))
            RETURNING expires_at
            "#,
        )
        .bind(self.auth.hash_token_lookup(&ticket))
        .bind(user_id)
        .bind(&name)
        .bind(TICKET_TTL_MINUTES as i32)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(CalDavProfileTicket {
            url: format!("{}/api/caldav-profile/{ticket}", self.public_url),
            expires_at,
        })
    }

    /// Redeem a ticket once: issues a password named after it. `None` for unknown, used or
    /// expired tickets — and for users who lost access since creating it (the ticket is used up
    /// either way).
    pub async fn redeem_profile_ticket(&self, ticket: &str) -> AppResult<Option<RedeemedProfile>> {
        if !is_ticket_shaped(ticket) {
            return Ok(None);
        }
        let mut tx = self.pool.begin().await?;
        let claimed: Option<(Uuid, String)> = sqlx::query_as(
            r#"
            UPDATE caldav_profile_tickets SET used_at = NOW()
             WHERE ticket_lookup = $1 AND used_at IS NULL AND expires_at > NOW()
            RETURNING user_id, name
            "#,
        )
        .bind(self.auth.hash_token_lookup(ticket))
        .fetch_optional(&mut *tx)
        .await?;
        let Some((user_id, name)) = claimed else {
            return Ok(None);
        };
        let user = match self.auth.get_user_with_permissions(user_id).await {
            Ok(u) => u,
            Err(AppError::UserNotFound) => {
                tx.commit().await?;
                return Ok(None);
            }
            Err(e) => return Err(e),
        };
        if !user.is_active || !user.permissions.iter().any(|p| p == PERMISSION_CALDAV) {
            tx.commit().await?;
            return Ok(None);
        }
        let (app_password, password) = self.issue_in_tx(&mut tx, user_id, &name).await?;
        tx.commit().await?;
        Ok(Some(RedeemedProfile {
            user_id,
            username: user.handle,
            app_password,
            password,
        }))
    }

    // ---- Basic auth for /dav ----

    /// True while `ip` has used up its failed attempts for the current window.
    pub fn is_locked_out(&self, ip: &str) -> bool {
        let mut failures = lock(&self.memory.failures);
        match failures.get(ip) {
            Some((start, _)) if start.elapsed() >= FAILURE_WINDOW => {
                failures.remove(ip);
                false
            }
            Some((_, count)) => *count >= MAX_FAILURES,
            None => false,
        }
    }

    pub fn record_failure(&self, ip: &str) {
        let mut failures = lock(&self.memory.failures);
        if failures.len() >= MAX_TRACKED_ENTRIES {
            failures.retain(|_, (start, _)| start.elapsed() < FAILURE_WINDOW);
        }
        let entry = failures
            .entry(ip.to_string())
            .or_insert((Instant::now(), 0));
        if entry.0.elapsed() >= FAILURE_WINDOW {
            *entry = (Instant::now(), 0);
        }
        entry.1 += 1;
    }

    /// Verify Basic credentials. Permission and active status are checked on every call; the
    /// cache only skips Argon2.
    pub async fn authenticate(
        &self,
        username: &str,
        password: &str,
        ip: Option<&str>,
    ) -> AppResult<DavAuth> {
        let Some(canonical) = canonical_password(password) else {
            return Ok(DavAuth::BadCredentials);
        };
        let lookup = self.auth.hash_token_lookup(&canonical);

        let cached = lock(&self.memory.credentials)
            .get(&lookup)
            .filter(|c| c.verified_at.elapsed() < AUTH_CACHE_TTL)
            .map(|c| (c.app_password_id, c.user_id));
        let (app_password_id, user_id) = match cached {
            Some(hit) => hit,
            None => {
                let generation = self.memory.revocations.load(Ordering::SeqCst);
                let Some(row) = sqlx::query_as::<_, CredentialRow>(
                    r#"
                    SELECT id, user_id, token_hash, revoked_at IS NOT NULL AS revoked
                      FROM caldav_app_passwords
                     WHERE token_lookup = $1
                    "#,
                )
                .bind(&lookup)
                .fetch_optional(&self.pool)
                .await?
                else {
                    return Ok(DavAuth::BadCredentials);
                };
                let auth = self.auth.clone();
                let hash = row.token_hash.clone();
                let ok =
                    tokio::task::spawn_blocking(move || auth.verify_token_hash(&canonical, &hash))
                        .await
                        .map_err(|e| AppError::Internal(format!("verify task: {e}")))?;
                if !ok {
                    return Ok(DavAuth::BadCredentials);
                }
                if row.revoked {
                    return Ok(DavAuth::Stale);
                }
                let mut credentials = lock(&self.memory.credentials);
                if self.memory.revocations.load(Ordering::SeqCst) != generation {
                    // Something was revoked while we verified; maybe this one. Ask again.
                    drop(credentials);
                    return Box::pin(self.authenticate(username, password, ip)).await;
                }
                if credentials.len() >= MAX_TRACKED_ENTRIES {
                    credentials.retain(|_, c| c.verified_at.elapsed() < AUTH_CACHE_TTL);
                }
                credentials.insert(
                    lookup,
                    CachedCredential {
                        app_password_id: row.id,
                        user_id: row.user_id,
                        verified_at: Instant::now(),
                    },
                );
                (row.id, row.user_id)
            }
        };

        let user = match self.auth.get_user_with_permissions(user_id).await {
            Ok(u) => u,
            Err(AppError::UserNotFound) => return Ok(DavAuth::Stale),
            Err(e) => return Err(e),
        };
        let username = username.trim();
        let name_matches = user.handle.eq_ignore_ascii_case(username)
            || user
                .email
                .as_deref()
                .is_some_and(|e| e.eq_ignore_ascii_case(username));
        if !user.is_active
            || !name_matches
            || !user.permissions.iter().any(|p| p == PERMISSION_CALDAV)
        {
            return Ok(DavAuth::Stale);
        }

        self.touch_last_used(app_password_id, ip).await;
        Ok(DavAuth::Granted(DavPrincipal {
            user_id,
            display_name: user.display_name(),
            email: user.email,
            permissions: user.permissions,
            app_password_id,
        }))
    }

    /// `last_used_at` / `last_used_ip`, written at most every five minutes per password.
    async fn touch_last_used(&self, id: Uuid, ip: Option<&str>) {
        {
            let mut last_used = lock(&self.memory.last_used);
            if last_used
                .get(&id)
                .is_some_and(|at| at.elapsed() < LAST_USED_INTERVAL)
            {
                return;
            }
            if last_used.len() >= MAX_TRACKED_ENTRIES {
                last_used.retain(|_, at| at.elapsed() < LAST_USED_INTERVAL);
            }
            last_used.insert(id, Instant::now());
        }
        let ip = ip
            .and_then(|s| s.parse::<IpAddr>().ok())
            .map(|ip| ip.to_string());
        if let Err(e) = sqlx::query(
            "UPDATE caldav_app_passwords SET last_used_at = NOW(), last_used_ip = $2::inet WHERE id = $1",
        )
        .bind(id)
        .bind(ip)
        .execute(&self.pool)
        .await
        {
            tracing::warn!(app_password_id = %id, "could not record CalDAV password use: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_has_six_groups_of_four_base32_chars() {
        for _ in 0..50 {
            let pw = generate_password();
            let groups: Vec<&str> = pw.split('-').collect();
            assert_eq!(groups.len(), 6, "{pw}");
            assert!(groups
                .iter()
                .all(|g| g.len() == 4 && g.bytes().all(|b| BASE32_ALPHABET.contains(&b))));
            assert_eq!(canonical_password(&pw).unwrap(), pw.replace('-', ""));
        }
    }

    #[test]
    fn base32_matches_rfc4648() {
        assert_eq!(base32(b"foobar"), "mzxw6ytboi");
        assert_eq!(base32(&[0u8; 15]).len(), PASSWORD_CHARS);
    }

    #[test]
    fn canonical_password_ignores_case_and_separators_but_not_garbage() {
        assert_eq!(
            canonical_password("ABCD-efgh ijkl-mnop-qrst-uvwx").as_deref(),
            Some("abcdefghijklmnopqrstuvwx")
        );
        assert!(canonical_password("abcd-efgh").is_none());
        assert!(canonical_password("abcd-efgh-ijkl-mnop-qrst-uvw1").is_none());
        assert!(canonical_password("").is_none());
    }

    #[test]
    fn tickets_are_64_hex_chars() {
        let t = generate_ticket();
        assert!(is_ticket_shaped(&t));
        assert!(!is_ticket_shaped("../../etc"));
        assert!(!is_ticket_shaped(&t[..63]));
    }

    #[test]
    fn device_names_are_trimmed_and_bounded() {
        assert_eq!(normalize_device_name("  iPhone ").unwrap(), "iPhone");
        assert!(normalize_device_name("   ").is_err());
        assert!(normalize_device_name(&"ä".repeat(100)).is_ok());
        assert!(normalize_device_name(&"ä".repeat(101)).is_err());
        assert!(normalize_device_name("a\u{0}b").is_err());
    }

    #[test]
    fn plist_values_are_escaped() {
        assert_eq!(
            plist_escape("<a & 'b'> \"c\"\u{1}"),
            "&lt;a &amp; &apos;b&apos;&gt; &quot;c&quot;"
        );
        let profile = build_mobileconfig(&MobileConfig {
            public_url: "https://api.oscar.example",
            principal_url: "https://api.oscar.example/dav/principals/x/",
            username: "MUMA01",
            password: "abcd-efgh-ijkl-mnop-qrst-uvwx",
            device_name: "Bens <iPhone> & Co",
            app_password_id: Uuid::nil(),
        });
        assert!(profile.contains("Oscar-Kalender (Bens &lt;iPhone&gt; &amp; Co)"));
        assert!(!profile.contains("<iPhone>"));
        assert!(profile.contains("<string>com.apple.caldav.account</string>"));
    }

    #[test]
    fn use_ssl_and_port_follow_the_public_url() {
        assert!(uses_ssl("https://api.oscar.example"));
        assert!(!uses_ssl("http://127.0.0.1:8081"));
        assert_eq!(
            host_and_port("https://api.oscar.example"),
            ("api.oscar.example".to_string(), 443)
        );
        assert_eq!(
            host_and_port("http://127.0.0.1:8081"),
            ("127.0.0.1".to_string(), 8081)
        );
        assert_eq!(
            host_and_port("http://oscar.local"),
            ("oscar.local".to_string(), 80)
        );
        let dev = build_mobileconfig(&MobileConfig {
            public_url: "http://127.0.0.1:8081",
            principal_url: "http://127.0.0.1:8081/dav/principals/x/",
            username: "MUMA01",
            password: "p",
            device_name: "Sim",
            app_password_id: Uuid::nil(),
        });
        assert!(dev.contains("<key>CalDAVUseSSL</key>\n\t\t\t<false/>"));
        assert!(dev.contains("<integer>8081</integer>"));
    }
}
