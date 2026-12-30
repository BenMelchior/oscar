//! Push notifications to the native Oscar apps through APNs (iOS) and FCM (Android).
//!
//! Replaces the Expo push relay. Device tokens live in `user_push_tokens`
//! (platform constrained to `ios`/`android`); each row is sent
//! through its platform's provider. `Unregistered` answers delete the row and
//! are audit-logged, transient failures are logged and not retried in this pass.

pub mod apns;
pub mod fcm;
pub mod message;

use std::collections::BTreeMap;
use std::sync::Arc;

use futures_util::stream::{self, StreamExt};
use serde::Serialize;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use crate::config::NotificationConfig;
use crate::error::{AppError, AppResult};
use crate::models::CreateAuditLog;
use crate::services::AuthService;

pub use apns::ApnsClient;
pub use fcm::FcmClient;
pub use message::PushMessage;

/// Concurrent provider requests per dispatch.
const SEND_CONCURRENCY: usize = 8;
/// FCM registration tokens are opaque; this is a generous ceiling against junk.
const MAX_ANDROID_TOKEN_LEN: usize = 4096;
/// APNs device tokens are 32 bytes today (64 hex chars); Apple reserves the right
/// to grow them, so allow some headroom but not a megabyte.
const MIN_IOS_TOKEN_LEN: usize = 64;
const MAX_IOS_TOKEN_LEN: usize = 200;
/// Devices per account kept after a registration; a phone re-registers on every
/// launch, so anything beyond a handful is junk or an old install.
const MAX_TOKENS_PER_USER: i64 = 10;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TestPushNotificationResult {
    pub device_count: u32,
    pub sent_count: u32,
}

#[derive(Debug, Clone)]
pub struct RegisterPushTokenRequest {
    pub user_id: Uuid,
    pub push_token: String,
    pub platform: String,
    pub app_version: String,
    pub device_name: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenPlatform {
    Ios,
    Android,
}

impl TokenPlatform {
    fn parse(platform: &str) -> Option<Self> {
        match platform {
            "ios" => Some(Self::Ios),
            "android" => Some(Self::Android),
            _ => None,
        }
    }
}

/// Outcome of one provider call for one device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PushSendError {
    /// The provider says the token is dead; delete it.
    Unregistered,
    /// Worth retrying later (rate limit, 5xx, network).
    Transient(String),
    /// Will not succeed as sent (bad payload, auth, …).
    Permanent(String),
    /// No client configured for the device's platform.
    NoProvider,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct DispatchReport {
    pub device_count: u32,
    pub sent: u32,
    pub pruned: u32,
    pub failures: u32,
    pub no_provider: u32,
}

#[derive(Debug, Clone, sqlx::FromRow)]
struct DeviceRow {
    user_id: Uuid,
    push_token: String,
    platform: String,
}

#[derive(Clone)]
pub struct PushNotificationService {
    pool: PgPool,
    enabled: bool,
    apns: Option<Arc<ApnsClient>>,
    fcm: Option<Arc<FcmClient>>,
    auth: Arc<AuthService>,
    /// Stamped onto every message (`PushMessage::stamped`) so the apps can tell this
    /// backend apart from others the same phone is signed in to.
    instance_id: Uuid,
    instance_name: String,
}

impl PushNotificationService {
    /// Builds the configured providers, reading their key files now so a wrong
    /// path fails at startup rather than on the first alarm.
    pub fn new(
        pool: PgPool,
        auth: Arc<AuthService>,
        cfg: &NotificationConfig,
        instance_id: Uuid,
        instance_name: String,
    ) -> anyhow::Result<Self> {
        let (apns, fcm) = if cfg.push_enabled {
            let apns = cfg
                .apns
                .as_ref()
                .map(ApnsClient::new)
                .transpose()?
                .map(Arc::new);
            let fcm = cfg
                .fcm
                .as_ref()
                .map(FcmClient::new)
                .transpose()?
                .map(Arc::new);
            tracing::info!(
                apns = apns.is_some(),
                fcm = fcm.is_some(),
                "Push notifications enabled"
            );
            (apns, fcm)
        } else {
            tracing::info!("Push notifications disabled (NOTIFICATIONS_PUSH_ENABLED=false)");
            (None, None)
        };
        Ok(Self {
            pool,
            enabled: cfg.push_enabled,
            apns,
            fcm,
            auth,
            instance_id,
            instance_name,
        })
    }

    /// Expo-era tokens can never be delivered through APNs/FCM; drop them once at startup.
    pub async fn prune_legacy_tokens(&self) -> AppResult<u64> {
        let count = sqlx::query(
            r#"
            DELETE FROM user_push_tokens
            WHERE push_token LIKE 'ExponentPushToken[%' OR push_token LIKE 'ExpoPushToken[%'
            "#,
        )
        .execute(&self.pool)
        .await?
        .rows_affected();

        if count > 0 {
            self.auth
                .create_audit_log(
                    CreateAuditLog::new("push_tokens_pruned")
                        .with_details(json!({ "reason": "expo_legacy", "count": count })),
                )
                .await?;
        }
        Ok(count)
    }

    /// Validates the token for its platform, then upserts it for the caller.
    pub async fn register_push_token(&self, req: RegisterPushTokenRequest) -> AppResult<()> {
        let platform = Self::classify_token(&req.platform, &req.push_token)?;
        let push_token = Self::normalize_token(platform, &req.push_token);

        // B11: never take a push token away from an account that is still signed in.
        // A token whose owner has no live session left (signed out, revoked, expired)
        // is orphaned: the phone has moved on, so the account signing in on it now
        // claims it. Otherwise a shared phone would stay bound to the previous user,
        // showing their alarms on the lock screen and refusing the new one.
        let owner: Option<Uuid> = sqlx::query_scalar(
            r#"
            INSERT INTO user_push_tokens (user_id, push_token, platform, app_version, device_name)
            VALUES ($1, $2, $3, $4, $5)
            ON CONFLICT (push_token) DO UPDATE SET
                user_id = EXCLUDED.user_id,
                platform = EXCLUDED.platform,
                app_version = EXCLUDED.app_version,
                device_name = EXCLUDED.device_name,
                updated_at = NOW()
            WHERE user_push_tokens.user_id = EXCLUDED.user_id
               OR NOT EXISTS (
                   SELECT 1 FROM refresh_tokens r
                   WHERE r.user_id = user_push_tokens.user_id
                     AND r.revoked_at IS NULL
                     AND r.used_at IS NULL
                     AND r.expires_at > NOW()
               )
            RETURNING user_id
            "#,
        )
        .bind(req.user_id)
        .bind(&push_token)
        .bind(&req.platform)
        .bind(&req.app_version)
        .bind(&req.device_name)
        .fetch_optional(&self.pool)
        .await?;

        match owner {
            Some(id) if id == req.user_id => {
                self.cap_tokens_for(req.user_id).await?;
                Ok(())
            }
            Some(_) => Err(AppError::Forbidden(
                "This push token is registered to another account.".to_string(),
            )),
            None => {
                let existing: Option<Uuid> = sqlx::query_scalar(
                    "SELECT user_id FROM user_push_tokens WHERE push_token = $1",
                )
                .bind(&push_token)
                .fetch_optional(&self.pool)
                .await?;

                if let Some(id) = existing {
                    if id != req.user_id {
                        return Err(AppError::Forbidden(
                            "This push token is registered to another account.".to_string(),
                        ));
                    }
                }
                Ok(())
            }
        }
    }

    /// Every device of `user_id`. Called wherever all of the user's sessions end (logout,
    /// email change): a phone without a session must not keep showing their alarms.
    pub async fn remove_all_for_user(&self, user_id: Uuid) -> AppResult<u64> {
        let removed = sqlx::query("DELETE FROM user_push_tokens WHERE user_id = $1")
            .bind(user_id)
            .execute(&self.pool)
            .await?
            .rows_affected();
        Ok(removed)
    }

    /// Deletes `token` only if it belongs to `user_id`; returns the number of rows removed.
    /// iOS tokens are stored lowercase, so the lowercase spelling is matched too.
    pub async fn unregister_push_token(&self, user_id: Uuid, token: &str) -> AppResult<u64> {
        if token.is_empty() || token.len() > MAX_ANDROID_TOKEN_LEN {
            return Ok(0);
        }
        let removed = sqlx::query(
            "DELETE FROM user_push_tokens WHERE user_id = $1 AND push_token IN ($2, lower($2))",
        )
        .bind(user_id)
        .bind(token)
        .execute(&self.pool)
        .await?
        .rows_affected();
        Ok(removed)
    }

    /// Keeps the newest `MAX_TOKENS_PER_USER` rows so one account cannot grow an
    /// unbounded fan-out (each row is one provider request per alarm).
    async fn cap_tokens_for(&self, user_id: Uuid) -> AppResult<()> {
        sqlx::query(
            r#"
            DELETE FROM user_push_tokens WHERE user_id = $1 AND id NOT IN (
                SELECT id FROM user_push_tokens
                WHERE user_id = $1
                ORDER BY updated_at DESC
                LIMIT $2
            )
            "#,
        )
        .bind(user_id)
        .bind(MAX_TOKENS_PER_USER)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Hex is case-insensitive to Apple but not to `UNIQUE (push_token)`; store
    /// one spelling so the B11 guard cannot be sidestepped with a case variant.
    pub fn normalize_token(platform: TokenPlatform, token: &str) -> String {
        match platform {
            TokenPlatform::Ios => token.trim().to_ascii_lowercase(),
            TokenPlatform::Android => token.trim().to_string(),
        }
    }

    /// Pure validation of a (platform, token) pair as the apps send it.
    pub fn classify_token(platform: &str, token: &str) -> Result<TokenPlatform, AppError> {
        let token = token.trim();
        if token.starts_with("ExponentPushToken[") || token.starts_with("ExpoPushToken[") {
            return Err(AppError::Validation(
                "Expo-Push-Tokens werden nicht mehr unterstützt. Bitte die native Oscar-App installieren."
                    .to_string(),
            ));
        }
        let platform = TokenPlatform::parse(platform).ok_or_else(|| {
            AppError::Validation(
                "Ungültige Plattform. Erlaubt sind \"ios\" und \"android\".".to_string(),
            )
        })?;
        let valid = match platform {
            TokenPlatform::Ios => {
                (MIN_IOS_TOKEN_LEN..=MAX_IOS_TOKEN_LEN).contains(&token.len())
                    && token.len().is_multiple_of(2)
                    && token.bytes().all(|b| b.is_ascii_hexdigit())
            }
            // FCM registration tokens are URL-safe base64-ish plus ':'.
            TokenPlatform::Android => {
                !token.is_empty()
                    && token.len() <= MAX_ANDROID_TOKEN_LEN
                    && token
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b':'))
            }
        };
        if !valid {
            return Err(AppError::Validation(match platform {
                TokenPlatform::Ios => "Ungültiges APNs-Geräte-Token.".to_string(),
                TokenPlatform::Android => "Ungültiges FCM-Geräte-Token.".to_string(),
            }));
        }
        Ok(platform)
    }

    pub async fn send_test_notification(
        &self,
        user_id: Uuid,
    ) -> AppResult<TestPushNotificationResult> {
        if !self.enabled {
            return Err(AppError::Validation(
                "Push-Benachrichtigungen sind auf dem Server deaktiviert.".to_string(),
            ));
        }

        let devices = self.devices_for(&[user_id]).await?;
        if devices.is_empty() {
            return Err(AppError::Validation(
                "Kein Mobilgerät für dieses Konto registriert. Bitte in der Oscar Mobile App anmelden und Benachrichtigungen erlauben.".to_string(),
            ));
        }

        let report = self
            .dispatch_to_devices(devices, &PushMessage::test())
            .await;
        if report.no_provider == report.device_count {
            return Err(AppError::ServiceUnavailable(
                "Für die registrierten Geräte ist auf dem Server kein Push-Dienst (APNs/FCM) konfiguriert."
                    .to_string(),
            ));
        }
        let attempted = report.device_count.saturating_sub(report.no_provider);
        if report.sent == 0 && attempted > 0 {
            return Err(AppError::Internal(format!(
                "Test push failed on every device (failures={}, pruned={})",
                report.failures, report.pruned
            )));
        }

        Ok(TestPushNotificationResult {
            device_count: report.device_count,
            sent_count: report.sent,
        })
    }

    pub async fn send_intervention_created(
        &self,
        incident_number: &str,
        keyword: Option<&str>,
        resource_called: Option<&str>,
        alarm_id: Uuid,
        recipients: &[Uuid],
    ) {
        if recipients.is_empty() {
            return;
        }
        let msg =
            PushMessage::intervention_created(incident_number, keyword, resource_called, alarm_id);
        self.notify(recipients, &msg, "intervention_created").await;
    }

    /// Backup-group fan-out for an alarm whose shift status requests reinforcement.
    pub async fn send_alarm_backup_requested(
        &self,
        incident_number: &str,
        keyword: Option<&str>,
        unit_name: &str,
        alarm_id: Uuid,
        recipients: &[Uuid],
    ) {
        if recipients.is_empty() {
            return;
        }
        let msg =
            PushMessage::alarm_backup_requested(incident_number, keyword, unit_name, alarm_id);
        self.notify(recipients, &msg, "alarm_backup_requested")
            .await;
    }

    pub async fn send_internship_request_created(
        &self,
        internship_name: &str,
        request_id: Uuid,
        preceptor_user_id: Uuid,
    ) {
        let msg = PushMessage::internship_request_created(internship_name, request_id);
        self.notify(&[preceptor_user_id], &msg, "internship_request_created")
            .await;
    }

    pub async fn send_internship_request_completed(
        &self,
        internship_name: &str,
        request_id: Uuid,
        trainee_user_id: Uuid,
    ) {
        let msg = PushMessage::internship_request_completed(internship_name, request_id);
        self.notify(&[trainee_user_id], &msg, "internship_request_completed")
            .await;
    }

    pub async fn send_internship_request_rejected(
        &self,
        internship_name: &str,
        request_id: Uuid,
        trainee_user_id: Uuid,
    ) {
        let msg = PushMessage::internship_request_rejected(internship_name, request_id);
        self.notify(&[trainee_user_id], &msg, "internship_request_rejected")
            .await;
    }

    pub async fn send_member_internship_assigned(
        &self,
        internship_name: &str,
        member_internship_id: Uuid,
        member_user_id: Uuid,
    ) {
        let msg = PushMessage::member_internship_assigned(internship_name, member_internship_id);
        self.notify(&[member_user_id], &msg, "member_internship_assigned")
            .await;
    }

    pub async fn send_activity_survey_opened(
        &self,
        label: &str,
        group_name: &str,
        activity_id: Uuid,
        user_ids: &[Uuid],
    ) {
        if user_ids.is_empty() {
            return;
        }
        let msg = PushMessage::activity_survey_opened(label, group_name, activity_id);
        self.notify(user_ids, &msg, "activity_survey_opened").await;
    }

    /// Fire-and-forget wrapper used by the domain `send_*` methods: never fails the caller.
    async fn notify(&self, user_ids: &[Uuid], msg: &PushMessage, kind: &str) {
        if !self.enabled {
            return;
        }
        let report = self.dispatch(user_ids, msg).await;
        if report.device_count > 0 {
            tracing::info!(
                kind,
                devices = report.device_count,
                sent = report.sent,
                pruned = report.pruned,
                failures = report.failures,
                no_provider = report.no_provider,
                "Push dispatch finished"
            );
        }
    }

    async fn devices_for(&self, user_ids: &[Uuid]) -> AppResult<Vec<DeviceRow>> {
        Ok(sqlx::query_as::<_, DeviceRow>(
            r#"
            SELECT user_id, push_token, platform
            FROM user_push_tokens
            WHERE user_id = ANY($1)
            "#,
        )
        .bind(user_ids)
        .fetch_all(&self.pool)
        .await?)
    }

    async fn dispatch(&self, user_ids: &[Uuid], msg: &PushMessage) -> DispatchReport {
        let devices = match self.devices_for(user_ids).await {
            Ok(rows) => rows,
            Err(error) => {
                tracing::error!("Failed to resolve push tokens: {error}");
                return DispatchReport::default();
            }
        };
        self.dispatch_to_devices(devices, msg).await
    }

    async fn dispatch_to_devices(
        &self,
        devices: Vec<DeviceRow>,
        msg: &PushMessage,
    ) -> DispatchReport {
        let mut report = DispatchReport {
            device_count: devices.len() as u32,
            ..DispatchReport::default()
        };
        if devices.is_empty() {
            return report;
        }

        // Stamp once per dispatch, not per device: title prefix + instanceId/instanceName.
        let msg = &msg.stamped(self.instance_id, &self.instance_name);
        let outcomes: Vec<(DeviceRow, Result<(), PushSendError>)> = stream::iter(devices)
            .map(|device| async move {
                let outcome = self.send_one(&device, msg).await;
                (device, outcome)
            })
            .buffer_unordered(SEND_CONCURRENCY)
            .collect()
            .await;

        let mut dead = Vec::new();
        for (device, outcome) in outcomes {
            match outcome {
                Ok(()) => report.sent += 1,
                Err(PushSendError::Unregistered) => dead.push(device),
                Err(PushSendError::NoProvider) => report.no_provider += 1,
                Err(PushSendError::Transient(detail)) | Err(PushSendError::Permanent(detail)) => {
                    report.failures += 1;
                    tracing::warn!(
                        platform = %device.platform,
                        token_suffix = %token_suffix(&device.push_token),
                        "Push delivery failed: {detail}"
                    );
                }
            }
        }

        if !dead.is_empty() {
            report.pruned = dead.len() as u32;
            self.prune_tokens(dead).await;
        }
        report
    }

    async fn send_one(&self, device: &DeviceRow, msg: &PushMessage) -> Result<(), PushSendError> {
        // Rows written before validation existed (or by hand) may not be well
        // formed; the token ends up in a URL path, so never send one unchecked.
        if Self::classify_token(&device.platform, &device.push_token).is_err() {
            return Err(PushSendError::Unregistered);
        }
        match TokenPlatform::parse(&device.platform) {
            Some(TokenPlatform::Ios) => match &self.apns {
                Some(apns) => apns.send(&device.push_token, msg).await,
                None => Err(PushSendError::NoProvider),
            },
            Some(TokenPlatform::Android) => match &self.fcm {
                Some(fcm) => fcm.send(&device.push_token, msg).await,
                None => Err(PushSendError::NoProvider),
            },
            None => Err(PushSendError::Permanent(format!(
                "unknown platform {}",
                device.platform
            ))),
        }
    }

    /// Deletes tokens the providers reported as unregistered, one audit entry per owner.
    async fn prune_tokens(&self, devices: Vec<DeviceRow>) {
        let tokens: Vec<String> = devices.iter().map(|d| d.push_token.clone()).collect();
        if let Err(error) = sqlx::query("DELETE FROM user_push_tokens WHERE push_token = ANY($1)")
            .bind(&tokens)
            .execute(&self.pool)
            .await
        {
            tracing::error!("Failed to prune unregistered push tokens: {error}");
            return;
        }

        let mut per_owner: BTreeMap<Uuid, u32> = BTreeMap::new();
        for device in &devices {
            *per_owner.entry(device.user_id).or_default() += 1;
        }
        for (user_id, count) in per_owner {
            let audit = CreateAuditLog::new("push_tokens_pruned")
                .with_user(user_id)
                .with_resource("user", user_id)
                .with_details(json!({ "reason": "unregistered", "count": count }));
            if let Err(error) = self.auth.create_audit_log(audit).await {
                tracing::error!("Failed to audit pruned push tokens for {user_id}: {error}");
            }
        }
    }
}

/// Last six characters, enough to correlate with a device without logging the token.
pub fn token_suffix(token: &str) -> String {
    let chars: Vec<char> = token.chars().collect();
    let start = chars.len().saturating_sub(6);
    chars[start..].iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn validation_message(result: Result<TokenPlatform, AppError>) -> String {
        match result {
            Err(AppError::Validation(msg)) => msg,
            other => panic!("expected validation error, got {other:?}"),
        }
    }

    #[test]
    fn expo_tokens_are_rejected_on_both_platforms() {
        for platform in ["ios", "android"] {
            let msg = validation_message(PushNotificationService::classify_token(
                platform,
                "ExponentPushToken[abcdef]",
            ));
            assert!(
                msg.starts_with("Expo-Push-Tokens werden nicht mehr unterstützt"),
                "{msg}"
            );
            validation_message(PushNotificationService::classify_token(
                platform,
                "ExpoPushToken[abcdef]",
            ));
        }
    }

    #[test]
    fn unknown_platform_is_rejected() {
        let msg = validation_message(PushNotificationService::classify_token("web", "abc"));
        assert!(msg.contains("Plattform"), "{msg}");
        validation_message(PushNotificationService::classify_token("", "abc"));
        validation_message(PushNotificationService::classify_token("IOS", "abc"));
    }

    #[test]
    fn ios_token_must_be_hex() {
        let hex = "a".repeat(64);
        validation_message(PushNotificationService::classify_token(
            "ios",
            &"a".repeat(62),
        ));
        validation_message(PushNotificationService::classify_token(
            "ios",
            &"a".repeat(65),
        ));
        validation_message(PushNotificationService::classify_token(
            "ios",
            &"a".repeat(202),
        ));
        assert!(PushNotificationService::classify_token("ios", &"a".repeat(200)).is_ok());
        assert_eq!(
            PushNotificationService::normalize_token(TokenPlatform::Ios, &" ABCDEF".repeat(8)),
            "abcdef abcdef abcdef abcdef abcdef abcdef abcdef abcdef"
        );
        assert!(matches!(
            PushNotificationService::classify_token("ios", &hex),
            Ok(TokenPlatform::Ios)
        ));
        assert!(matches!(
            PushNotificationService::classify_token("ios", &"ABCDEF0123456789".repeat(4)),
            Ok(TokenPlatform::Ios)
        ));
        validation_message(PushNotificationService::classify_token("ios", ""));
        validation_message(PushNotificationService::classify_token(
            "ios",
            "not-hex-token",
        ));
        validation_message(PushNotificationService::classify_token("ios", "abc def"));
    }

    #[test]
    fn android_token_is_bounded() {
        let token = "fcm:registration-token_ABC-123";
        assert!(matches!(
            PushNotificationService::classify_token("android", token),
            Ok(TokenPlatform::Android)
        ));
        assert!(matches!(
            PushNotificationService::classify_token("android", &"x".repeat(4096)),
            Ok(TokenPlatform::Android)
        ));
        validation_message(PushNotificationService::classify_token(
            "android",
            &"x".repeat(4097),
        ));
        validation_message(PushNotificationService::classify_token("android", ""));
        validation_message(PushNotificationService::classify_token("android", "   "));
        validation_message(PushNotificationService::classify_token(
            "android",
            "has space",
        ));
        validation_message(PushNotificationService::classify_token(
            "android",
            "slash/../x",
        ));
        validation_message(PushNotificationService::classify_token("android", "q?x=1"));
    }

    #[test]
    fn token_suffix_never_exposes_more_than_six_chars() {
        assert_eq!(token_suffix("abcdefghij"), "efghij");
        assert_eq!(token_suffix("abc"), "abc");
        assert_eq!(token_suffix(""), "");
    }
}
