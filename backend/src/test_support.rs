//! Helpers for tests that need Postgres. They connect to `DATABASE_URL` (a migrated database,
//! as in CI) and are skipped with a note when it is unset, so `cargo test` still runs offline.
//! Tests create uniquely named rows and remove them again; they never truncate.

use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use uuid::Uuid;

/// Pool for `DATABASE_URL`, or `None` (with a note on stderr) when it is unset.
pub async fn pool() -> Option<PgPool> {
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("DATABASE_URL unset; skipping database test");
        return None;
    };
    Some(
        PgPoolOptions::new()
            .max_connections(2)
            .connect(&url)
            .await
            .expect("connect to DATABASE_URL"),
    )
}

/// A name no other test run uses: `{prefix}-{8 hex chars}`.
pub fn unique_name(prefix: &str) -> String {
    format!("{prefix}-{}", &Uuid::new_v4().simple().to_string()[..8])
}

/// An active user with a throwaway handle, e.g. as the actor of audited writes.
pub async fn user(pool: &PgPool) -> Uuid {
    // Handles are 4 letters + 2 digits; ZZ-prefixed ones never come from the roster export.
    let bytes = Uuid::new_v4().into_bytes();
    let handle = format!(
        "ZZ{}{}{:02}",
        (b'A' + bytes[0] % 26) as char,
        (b'A' + bytes[1] % 26) as char,
        bytes[2] % 100
    );
    sqlx::query_scalar(
        "INSERT INTO users (handle, firstname, name, is_active) VALUES ($1, 'Test', 'Member', true) RETURNING id",
    )
    .bind(&handle)
    .fetch_one(pool)
    .await
    .expect("insert user")
}

pub async fn delete_user(pool: &PgPool, user_id: Uuid) {
    let _ = sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(user_id)
        .execute(pool)
        .await;
}

/// A non-system group with one active member. Returns `(group_id, user_id)`.
pub async fn group_with_member(pool: &PgPool) -> (Uuid, Uuid) {
    let group_id: Uuid = sqlx::query_scalar("INSERT INTO groups (name) VALUES ($1) RETURNING id")
        .bind(unique_name("test-group"))
        .fetch_one(pool)
        .await
        .expect("insert group");
    let user_id = user(pool).await;
    sqlx::query("INSERT INTO user_groups (user_id, group_id) VALUES ($1, $2)")
        .bind(user_id)
        .bind(group_id)
        .execute(pool)
        .await
        .expect("insert membership");
    (group_id, user_id)
}

pub async fn delete_group_with_member(pool: &PgPool, group_id: Uuid, user_id: Uuid) {
    delete_user(pool, user_id).await;
    let _ = sqlx::query("DELETE FROM groups WHERE id = $1")
        .bind(group_id)
        .execute(pool)
        .await;
}

pub async fn delete_unit(pool: &PgPool, unit_id: Uuid) {
    let _ =
        sqlx::query("DELETE FROM audit_logs WHERE resource_type = 'vehicle' AND resource_id = $1")
            .bind(unit_id)
            .execute(pool)
            .await;
    let _ = sqlx::query("DELETE FROM units WHERE id = $1")
        .bind(unit_id)
        .execute(pool)
        .await;
}

/// A complete development `Config` for services under test: every outbound subsystem off and
/// `DATABASE_URL` as given by the environment (or empty). Override fields as needed.
pub fn config() -> crate::config::Config {
    use crate::config::*;
    Config {
        database_url: std::env::var("DATABASE_URL").unwrap_or_default(),
        is_production: false,
        cors_allow_all: true,
        jwt_secret: "test-secret-test-secret-test-secret-0123456789".to_string(),
        jwt_expiry_hours: 1,
        refresh_token_expiry_days: 1,
        host: "127.0.0.1".to_string(),
        port: 0,
        smtp: SmtpConfig {
            host: "127.0.0.1".to_string(),
            port: 1,
            username: None,
            password: None,
            from: "test@oscar.invalid".to_string(),
        },
        smtp_allow_insecure: true,
        imap: ImapConfig {
            host: "127.0.0.1".to_string(),
            port: 1,
            username: String::new(),
            password: String::new(),
            use_tls: false,
            failed_folder: "Failed".to_string(),
            failed_retention_days: 1,
            legacy_archive_folders: vec![],
        },
        roster_export: RosterExportConfig {
            subject: String::new(),
            sender: String::new(),
            tmp_base_path: std::env::temp_dir(),
        },
        alarm_mail: AlarmMailConfig {
            subject: String::new(),
            sender: None,
            max_raw_bytes: 1024,
            detail_retention_hours: 3,
        },
        mail_auth: MailAuthConfig {
            require_auth_results: false,
            authserv_id: None,
        },
        retention: crate::config::RetentionConfig {
            expired_token_days: 30,
            stale_push_token_days: 365,
            audit_log_ip_days: 90,
            audit_log_days: 365,
            unused_account_days: 365,
        },
        notifications: NotificationConfig {
            stream_buffer: 16,
            push_enabled: false,
            apns: None,
            fcm: None,
        },
        geocoding: GeocodingConfig {
            enabled: false,
            nominatim_url: String::new(),
            user_agent: String::new(),
            min_interval_ms: 0,
            timeout_secs: 1,
            retry_after_hours: 1,
            country_codes: String::new(),
        },
        caldav: CalDavConfig {
            enabled: false,
            url: String::new(),
            username: String::new(),
            password: String::new(),
            timeout_secs: 1,
            public_url: String::new(),
            profile_signing: None,
        },
        activities: ActivitiesConfig {
            survey_close_hours_before_start: 1,
        },
        alarms: AlarmsConfig {
            response_window_minutes: 10,
        },
        frontend_url: "http://localhost:5173".to_string(),
        instance_name: "Oscar".to_string(),
        privacy_policy_url: "http://localhost:5173/datenschutz".to_string(),
        imprint_url: "http://localhost:5173/impressum".to_string(),
    }
}
