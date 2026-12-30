use std::env;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Config {
    pub database_url: String,
    /// True when ENVIRONMENT=production.
    pub is_production: bool,
    /// When true, CORS allows all origins (development). When false, only FRONTEND_URL.
    pub cors_allow_all: bool,
    pub jwt_secret: String,
    pub jwt_expiry_hours: i64,
    pub refresh_token_expiry_days: i64,
    pub host: String,
    pub port: u16,
    pub smtp: SmtpConfig,
    /// When true, allows plaintext SMTP on non-587/465 ports in production (Mailhog etc.).
    pub smtp_allow_insecure: bool,
    pub imap: ImapConfig,
    pub roster_export: RosterExportConfig,
    pub alarm_mail: AlarmMailConfig,
    pub mail_auth: MailAuthConfig,
    pub retention: RetentionConfig,
    pub notifications: NotificationConfig,
    pub geocoding: GeocodingConfig,
    pub caldav: CalDavConfig,
    pub activities: ActivitiesConfig,
    pub alarms: AlarmsConfig,
    pub frontend_url: String,
    /// INSTANCE_NAME, default "Oscar". Prefixes push titles and names this backend in the
    /// mobile apps' account list (`GET /api/public/instance`).
    pub instance_name: String,
    /// PRIVACY_POLICY_URL, else `FRONTEND_URL/datenschutz`.
    pub privacy_policy_url: String,
    /// IMPRINT_URL, else `FRONTEND_URL/impressum`.
    pub imprint_url: String,
}

/// Backup-group alarm responses (`services/alarm_responses.rs`).
#[derive(Clone, Debug)]
pub struct AlarmsConfig {
    /// Backup members can answer until this many minutes after a response round started
    /// (ALARM_RESPONSE_WINDOW_MINUTES, integer > 0, default 10).
    pub response_window_minutes: i64,
}

/// Activity attendance surveys (`services/activities.rs`).
#[derive(Clone, Debug)]
pub struct ActivitiesConfig {
    /// A survey closes this many hours before the activity starts
    /// (ACTIVITY_SURVEY_CLOSE_HOURS_BEFORE_START, integer >= 0, default 1).
    pub survey_close_hours_before_start: i64,
}

/// CalDAV server holding Oscar calendars (Radicale in docker-compose). The backend is
/// the only client and uses one service account; group read/write access is enforced
/// in Postgres — see `services/caldav.rs` and `services/calendars.rs`.
#[derive(Clone, Debug)]
pub struct CalDavConfig {
    pub enabled: bool,
    /// Server origin, no trailing slash (e.g. `http://127.0.0.1:5232`).
    pub url: String,
    pub username: String,
    pub password: String,
    pub timeout_secs: u64,
    /// Public origin of the API host as phones reach it (DAV_PUBLIC_URL, no trailing slash, e.g.
    /// `https://api.oscar.example`). CalDAV accounts and `.mobileconfig` profiles point there.
    pub public_url: String,
    /// CALDAV_PROFILE_SIGNING_CERT / _KEY: PEM certificate (leaf first, then intermediates) and
    /// private key that sign the `.mobileconfig` profiles. `None` sends them unsigned.
    pub profile_signing: Option<ProfileSigningPaths>,
}

#[derive(Clone, Debug)]
pub struct ProfileSigningPaths {
    pub cert_path: std::path::PathBuf,
    pub key_path: std::path::PathBuf,
}

/// Server-side geocoding of intervention addresses. Clients call the backend,
/// which is the only thing that talks to the upstream provider — see
/// `services/geocoding.rs`.
#[derive(Clone, Debug)]
pub struct GeocodingConfig {
    pub enabled: bool,
    /// Nominatim-compatible search endpoint.
    pub nominatim_url: String,
    /// Sent as User-Agent. Nominatim's usage policy requires an identifying
    /// value with a contact address; requests without one get blocked.
    pub user_agent: String,
    /// Minimum spacing between upstream requests (policy: max 1 req/s).
    pub min_interval_ms: u64,
    pub timeout_secs: u64,
    /// How long before retrying a lookup that produced no result.
    pub retry_after_hours: i64,
    /// Comma-separated ISO country codes to restrict results to ("" = no limit).
    pub country_codes: String,
}

#[derive(Clone, Debug)]
pub struct RosterExportConfig {
    /// Subject must contain this value (e.g. "CISExport")
    pub subject: String,
    /// Sender email must match (exact, case-insensitive)
    pub sender: String,
    /// Base path for duty export files (pending, archive, failures)
    pub tmp_base_path: std::path::PathBuf,
}

#[derive(Clone, Debug)]
pub struct AlarmMailConfig {
    /// Subject must contain this value (e.g. "secur. AlarmMail")
    pub subject: String,
    /// Sender email must match (exact, case-insensitive) when set.
    /// Required when ENVIRONMENT=production (enforced at startup).
    pub sender: Option<String>,
    /// Max raw RFC822 size before MIME parsing (CGDIS mails often include large PDFs).
    pub max_raw_bytes: usize,
    /// Hours an alarm keeps patient, address and free-text details after the last mail about it.
    pub detail_retention_hours: i32,
}

/// Verification of the Authentication-Results header stamped by the receiving MTA
/// (SPF/DKIM/DMARC). Applies to inbound alarm and roster export emails.
#[derive(Clone, Debug)]
pub struct MailAuthConfig {
    /// When true, inbound alarm/roster emails are rejected unless a trusted
    /// Authentication-Results header reports spf/dkim/dmarc pass.
    pub require_auth_results: bool,
    /// Trusted authserv-id (the identifier your MTA writes at the start of its
    /// Authentication-Results header, usually its hostname). When set, only
    /// headers with this id are considered; otherwise only the topmost header
    /// is trusted (the receiving MTA prepends its own above any forged copies).
    pub authserv_id: Option<String>,
}

#[derive(Clone, Debug)]
pub struct NotificationConfig {
    pub stream_buffer: usize,
    pub push_enabled: bool,
    /// Apple Push Notification service (iOS devices). `None` = not configured.
    pub apns: Option<ApnsConfig>,
    /// Firebase Cloud Messaging HTTP v1 (Android devices). `None` = not configured.
    pub fcm: Option<FcmConfig>,
}

/// APNs token-based authentication (`.p8` key from App Store Connect → Keys).
#[derive(Clone, Debug)]
pub struct ApnsConfig {
    /// Path to the `.p8` private key file (APNS_KEY_PATH).
    pub key_path: PathBuf,
    /// Key ID shown next to the key in App Store Connect (APNS_KEY_ID).
    pub key_id: String,
    /// Apple Developer Team ID (APNS_TEAM_ID).
    pub team_id: String,
    /// `apns-topic`, the app's bundle identifier (APNS_TOPIC).
    pub topic: String,
    /// Send to the sandbox gateway. Must match the build that registered the
    /// device token: debug builds hold sandbox tokens, store builds production ones.
    pub use_sandbox: bool,
}

/// FCM HTTP v1 with a Firebase service-account JSON (Project settings → Service accounts).
#[derive(Clone, Debug)]
pub struct FcmConfig {
    /// Path to the service-account JSON file (FCM_SERVICE_ACCOUNT_PATH).
    pub service_account_path: PathBuf,
    /// Firebase project id (FCM_PROJECT_ID); falls back to `project_id` in the JSON.
    pub project_id: Option<String>,
}

#[derive(Clone, Debug)]
pub struct SmtpConfig {
    pub host: String,
    pub port: u16,
    pub username: Option<String>,
    pub password: Option<String>,
    pub from: String,
}

/// Retention of technical data, in days (see `services/retention.rs`).
#[derive(Debug, Clone)]
pub struct RetentionConfig {
    /// Login codes, magic links, refresh tokens and revoked CalDAV passwords, after expiry.
    pub expired_token_days: i32,
    /// Push tokens of devices that have not registered since.
    pub stale_push_token_days: i32,
    /// Audit log entries lose their IP address after this long ...
    pub audit_log_ip_days: i32,
    /// ... and are deleted after this long.
    pub audit_log_days: i32,
    /// Never-activated, never-used accounts from the roster import.
    pub unused_account_days: i32,
}

fn retention_days(name: &'static str, default: i32) -> Result<i32, ConfigError> {
    match env::var(name).ok().filter(|s| !s.trim().is_empty()) {
        None => Ok(default),
        Some(value) => value
            .trim()
            .parse::<i32>()
            .ok()
            .filter(|days| *days >= 1)
            .ok_or(ConfigError::Invalid(
                name,
                "must be a number of days, at least 1",
            )),
    }
}

#[derive(Clone, Debug)]
pub struct ImapConfig {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    pub use_tls: bool,
    /// IMAP mailbox for alarm and roster mails that could not be processed (kept for
    /// debugging). Processed mails are deleted, not archived.
    pub failed_folder: String,
    /// Days a mail stays in `failed_folder` before it is deleted.
    pub failed_retention_days: u64,
    /// Archive mailboxes of earlier versions; whatever is still in them is deleted.
    pub legacy_archive_folders: Vec<String>,
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        dotenvy::dotenv().ok();

        let is_production = env::var("ENVIRONMENT")
            .map(|e| e.to_lowercase() == "production")
            .unwrap_or(false);

        let alarm_mail_sender = env::var("ALARM_MAIL_SENDER")
            .ok()
            .filter(|s| !s.trim().is_empty());
        // Without a sender filter, any email whose subject matches would create a real
        // alarm (push notifications, kiosk display). Never allow that in production.
        if is_production && alarm_mail_sender.is_none() {
            return Err(ConfigError::Missing(
                "ALARM_MAIL_SENDER (required in production: alarms must be restricted to a known sender)",
            ));
        }

        let imap_use_tls: bool = env::var("IMAP_USE_TLS")
            .unwrap_or_else(|_| "true".to_string())
            .parse()
            .map_err(|_| ConfigError::Invalid("IMAP_USE_TLS", "must be true/false"))?;
        if is_production && !imap_use_tls {
            return Err(ConfigError::Invalid(
                "IMAP_USE_TLS",
                "must be true in production",
            ));
        }

        let jwt_secret = env::var("JWT_SECRET").map_err(|_| ConfigError::Missing("JWT_SECRET"))?;
        validate_jwt_secret(&jwt_secret, is_production)?;

        let push_enabled: bool = env::var("NOTIFICATIONS_PUSH_ENABLED")
            .unwrap_or_else(|_| "false".to_string())
            .parse()
            .map_err(|_| {
                ConfigError::Invalid("NOTIFICATIONS_PUSH_ENABLED", "must be true/false")
            })?;
        let apns = apns_config_from_env(is_production)?;
        let fcm = fcm_config_from_env()?;
        if push_enabled && apns.is_none() && fcm.is_none() {
            return Err(ConfigError::Invalid(
                "NOTIFICATIONS_PUSH_ENABLED",
                "requires APNS_KEY_PATH and/or FCM_SERVICE_ACCOUNT_PATH to be configured",
            ));
        }

        // Production: restrictive unless CORS_ALLOW_ALL=true. Dev: permissive local origins
        // by default so Vite (:5173) can call the API (:8080) with session cookies.
        let cors_allow_all = env::var("CORS_ALLOW_ALL")
            .map(|v| {
                let v = v.trim().to_ascii_lowercase();
                v == "true" || v == "1" || v == "yes"
            })
            .unwrap_or(!is_production);

        // Bound early: the default geocoding User-Agent embeds it as a contact URL.
        let frontend_url =
            env::var("FRONTEND_URL").unwrap_or_else(|_| "http://localhost:5173".to_string());
        let instance_name = non_empty_env("INSTANCE_NAME").unwrap_or_else(|| "Oscar".to_string());
        let (privacy_policy_url, imprint_url) = legal_urls(
            &frontend_url,
            non_empty_env("PRIVACY_POLICY_URL"),
            non_empty_env("IMPRINT_URL"),
        );

        let caldav_enabled: bool = env::var("CALDAV_ENABLED")
            .unwrap_or_else(|_| "false".to_string())
            .parse()
            .map_err(|_| ConfigError::Invalid("CALDAV_ENABLED", "must be true/false"))?;
        let caldav = if caldav_enabled {
            let url = env::var("CALDAV_URL").map_err(|_| ConfigError::Missing("CALDAV_URL"))?;
            let allow_insecure: bool = env::var("CALDAV_ALLOW_INSECURE")
                .unwrap_or_else(|_| "false".to_string())
                .parse()
                .map_err(|_| ConfigError::Invalid("CALDAV_ALLOW_INSECURE", "must be true/false"))?;
            let url = validate_caldav_url(&url, is_production, allow_insecure)?;
            let public_url = env::var("DAV_PUBLIC_URL").map_err(|_| {
                ConfigError::Missing("DAV_PUBLIC_URL (required when CALDAV_ENABLED=true)")
            })?;
            // Its own flag: CALDAV_ALLOW_INSECURE is set in docker-compose.prod.yml for the
            // internal Radicale hop and must not also allow app passwords over public http.
            let public_allow_insecure: bool = env::var("DAV_PUBLIC_ALLOW_INSECURE")
                .unwrap_or_else(|_| "false".to_string())
                .parse()
                .map_err(|_| {
                    ConfigError::Invalid("DAV_PUBLIC_ALLOW_INSECURE", "must be true/false")
                })?;
            let public_url =
                validate_dav_public_url(&public_url, is_production, public_allow_insecure)?;
            let username = env::var("CALDAV_USERNAME")
                .ok()
                .filter(|s| !s.trim().is_empty() && !s.contains('/'))
                .ok_or(ConfigError::Missing("CALDAV_USERNAME (non-empty, no '/')"))?;
            let password = env::var("CALDAV_PASSWORD")
                .ok()
                .filter(|s| !s.is_empty())
                .ok_or(ConfigError::Missing("CALDAV_PASSWORD"))?;
            // The dev password is committed in docker/radicale/users; never let it reach prod.
            if is_production && password == "oscar-dev-password" {
                return Err(ConfigError::Invalid(
                    "CALDAV_PASSWORD",
                    "the development password from docker/radicale/users is not allowed in production",
                ));
            }
            CalDavConfig {
                enabled: true,
                url,
                username,
                password,
                timeout_secs: env::var("CALDAV_TIMEOUT_SECS")
                    .unwrap_or_else(|_| "10".to_string())
                    .parse()
                    .map_err(|_| ConfigError::Invalid("CALDAV_TIMEOUT_SECS", "must be a number"))?,
                public_url,
                profile_signing: parse_profile_signing(
                    env::var("CALDAV_PROFILE_SIGNING_CERT").ok(),
                    env::var("CALDAV_PROFILE_SIGNING_KEY").ok(),
                )?,
            }
        } else {
            CalDavConfig {
                enabled: false,
                url: String::new(),
                username: String::new(),
                password: String::new(),
                timeout_secs: 10,
                public_url: String::new(),
                profile_signing: None,
            }
        };

        let survey_close_hours_before_start: i64 =
            env::var("ACTIVITY_SURVEY_CLOSE_HOURS_BEFORE_START")
                .unwrap_or_else(|_| "1".to_string())
                .trim()
                .parse()
                .map_err(|_| {
                    ConfigError::Invalid(
                        "ACTIVITY_SURVEY_CLOSE_HOURS_BEFORE_START",
                        "must be an integer >= 0",
                    )
                })?;
        if survey_close_hours_before_start < 0 {
            return Err(ConfigError::Invalid(
                "ACTIVITY_SURVEY_CLOSE_HOURS_BEFORE_START",
                "must be an integer >= 0",
            ));
        }

        let response_window_minutes = parse_alarm_response_window_minutes(
            env::var("ALARM_RESPONSE_WINDOW_MINUTES").ok().as_deref(),
        )?;

        let config = Config {
            database_url: env::var("DATABASE_URL")
                .map_err(|_| ConfigError::Missing("DATABASE_URL"))?,
            is_production,
            cors_allow_all,
            jwt_secret,
            jwt_expiry_hours: env::var("JWT_EXPIRY_HOURS")
                .unwrap_or_else(|_| "24".to_string())
                .parse()
                .map_err(|_| ConfigError::Invalid("JWT_EXPIRY_HOURS", "must be a number"))?,
            refresh_token_expiry_days: env::var("REFRESH_TOKEN_EXPIRY_DAYS")
                .unwrap_or_else(|_| "30".to_string())
                .parse()
                .map_err(|_| {
                    ConfigError::Invalid("REFRESH_TOKEN_EXPIRY_DAYS", "must be a number")
                })?,
            host: env::var("HOST").unwrap_or_else(|_| "127.0.0.1".to_string()),
            port: env::var("PORT")
                .unwrap_or_else(|_| "8080".to_string())
                .parse()
                .map_err(|_| ConfigError::Invalid("PORT", "must be a number"))?,
            smtp: SmtpConfig {
                host: env::var("SMTP_HOST").unwrap_or_else(|_| "localhost".to_string()),
                port: env::var("SMTP_PORT")
                    .unwrap_or_else(|_| "1025".to_string())
                    .parse()
                    .map_err(|_| ConfigError::Invalid("SMTP_PORT", "must be a number"))?,
                username: env::var("SMTP_USERNAME").ok().filter(|s| !s.is_empty()),
                password: env::var("SMTP_PASSWORD").ok().filter(|s| !s.is_empty()),
                from: env::var("SMTP_FROM").unwrap_or_else(|_| "noreply@oscar.local".to_string()),
            },
            smtp_allow_insecure: env::var("SMTP_ALLOW_INSECURE")
                .unwrap_or_else(|_| "false".to_string())
                .parse()
                .map_err(|_| ConfigError::Invalid("SMTP_ALLOW_INSECURE", "must be true/false"))?,
            imap: ImapConfig {
                host: env::var("IMAP_HOST").unwrap_or_else(|_| "localhost".to_string()),
                port: env::var("IMAP_PORT")
                    .unwrap_or_else(|_| "993".to_string())
                    .parse()
                    .map_err(|_| ConfigError::Invalid("IMAP_PORT", "must be a number"))?,
                username: env::var("IMAP_USERNAME")
                    .map_err(|_| ConfigError::Missing("IMAP_USERNAME"))?,
                password: env::var("IMAP_PASSWORD")
                    .map_err(|_| ConfigError::Missing("IMAP_PASSWORD"))?,
                use_tls: imap_use_tls,
                failed_folder: env::var("IMAP_FAILED_FOLDER")
                    .ok()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| "Failed".to_string()),
                failed_retention_days: env::var("IMAP_FAILED_RETENTION_DAYS")
                    .unwrap_or_else(|_| "3".to_string())
                    .parse()
                    .map_err(|_| {
                        ConfigError::Invalid("IMAP_FAILED_RETENTION_DAYS", "must be a number")
                    })?,
                // Still read so an installation that renamed its archive folders gets
                // those emptied too.
                legacy_archive_folders: vec![
                    env::var("IMAP_ARCHIVE_FOLDER_ROSTER")
                        .unwrap_or_else(|_| "Archive/Roster".to_string()),
                    env::var("IMAP_ARCHIVE_FOLDER_ALARM")
                        .unwrap_or_else(|_| "Archive/Alarm".to_string()),
                ],
            },
            roster_export: RosterExportConfig {
                subject: env::var("ROSTER_EXPORT_SUBJECT")
                    .map_err(|_| ConfigError::Missing("ROSTER_EXPORT_SUBJECT"))?,
                sender: env::var("ROSTER_EXPORT_SENDER")
                    .map_err(|_| ConfigError::Missing("ROSTER_EXPORT_SENDER"))?,
                tmp_base_path: env::var("ROSTER_EXPORT_TMP_PATH")
                    .unwrap_or_else(|_| "tmp".to_string())
                    .into(),
            },
            alarm_mail: AlarmMailConfig {
                subject: env::var("ALARM_MAIL_SUBJECT")
                    .unwrap_or_else(|_| "secur. AlarmMail".to_string()),
                sender: alarm_mail_sender,
                max_raw_bytes: env::var("ALARM_MAIL_MAX_BYTES")
                    .ok()
                    .filter(|s| !s.trim().is_empty())
                    .map(|s| s.parse())
                    .transpose()
                    .map_err(|_| {
                        ConfigError::Invalid("ALARM_MAIL_MAX_BYTES", "must be a positive integer")
                    })?
                    .unwrap_or(5 * 1024 * 1024),
                detail_retention_hours: match env::var("ALARM_DETAIL_RETENTION_HOURS")
                    .ok()
                    .filter(|s| !s.trim().is_empty())
                {
                    None => 3,
                    Some(value) => value
                        .trim()
                        .parse::<i32>()
                        .ok()
                        .filter(|hours| (1..=168).contains(hours))
                        .ok_or(ConfigError::Invalid(
                            "ALARM_DETAIL_RETENTION_HOURS",
                            "must be a number of hours between 1 and 168",
                        ))?,
                },
            },
            mail_auth: MailAuthConfig {
                // On by default in production: without it the forgeable From header is all
                // that separates a stranger from a real alarm.
                require_auth_results: env::var("MAIL_REQUIRE_AUTH_RESULTS")
                    .unwrap_or_else(|_| is_production.to_string())
                    .parse()
                    .map_err(|_| {
                        ConfigError::Invalid("MAIL_REQUIRE_AUTH_RESULTS", "must be true/false")
                    })?,
                authserv_id: env::var("MAIL_AUTHSERV_ID")
                    .ok()
                    .filter(|s| !s.trim().is_empty()),
            },
            retention: RetentionConfig {
                expired_token_days: retention_days("RETENTION_EXPIRED_TOKEN_DAYS", 30)?,
                stale_push_token_days: retention_days("RETENTION_STALE_PUSH_TOKEN_DAYS", 365)?,
                audit_log_ip_days: retention_days("RETENTION_AUDIT_LOG_IP_DAYS", 90)?,
                audit_log_days: retention_days("RETENTION_AUDIT_LOG_DAYS", 365)?,
                unused_account_days: retention_days("RETENTION_UNUSED_ACCOUNT_DAYS", 365)?,
            },
            notifications: NotificationConfig {
                stream_buffer: env::var("NOTIFICATIONS_STREAM_BUFFER")
                    .unwrap_or_else(|_| "256".to_string())
                    .parse()
                    .map_err(|_| {
                        ConfigError::Invalid("NOTIFICATIONS_STREAM_BUFFER", "must be a number")
                    })?,
                push_enabled,
                apns,
                fcm,
            },
            geocoding: GeocodingConfig {
                enabled: env::var("GEOCODING_ENABLED")
                    .unwrap_or_else(|_| "true".to_string())
                    .parse()
                    .map_err(|_| ConfigError::Invalid("GEOCODING_ENABLED", "must be true/false"))?,
                nominatim_url: env::var("GEOCODING_NOMINATIM_URL")
                    .unwrap_or_else(|_| "https://nominatim.openstreetmap.org/search".to_string()),
                user_agent: env::var("GEOCODING_USER_AGENT").unwrap_or_else(|_| {
                    format!("Oscar/{} (+{})", env!("CARGO_PKG_VERSION"), frontend_url)
                }),
                min_interval_ms: env::var("GEOCODING_MIN_INTERVAL_MS")
                    .unwrap_or_else(|_| "1100".to_string())
                    .parse()
                    .map_err(|_| {
                        ConfigError::Invalid("GEOCODING_MIN_INTERVAL_MS", "must be a number")
                    })?,
                timeout_secs: env::var("GEOCODING_TIMEOUT_SECS")
                    .unwrap_or_else(|_| "8".to_string())
                    .parse()
                    .map_err(|_| {
                        ConfigError::Invalid("GEOCODING_TIMEOUT_SECS", "must be a number")
                    })?,
                retry_after_hours: env::var("GEOCODING_RETRY_AFTER_HOURS")
                    .unwrap_or_else(|_| "24".to_string())
                    .parse()
                    .map_err(|_| {
                        ConfigError::Invalid("GEOCODING_RETRY_AFTER_HOURS", "must be a number")
                    })?,
                country_codes: env::var("GEOCODING_COUNTRY_CODES")
                    .unwrap_or_else(|_| "lu".to_string()),
            },
            caldav,
            activities: ActivitiesConfig {
                survey_close_hours_before_start,
            },
            alarms: AlarmsConfig {
                response_window_minutes,
            },
            frontend_url,
            instance_name,
            privacy_policy_url,
            imprint_url,
        };
        Ok(config)
    }

    pub fn server_addr(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

/// `Some` iff APNS_KEY_PATH is set; key id and team id are then required.
/// `APNS_TOPIC` defaults to `lu.osc.oscar`, the shared store bundle id.
fn apns_config_from_env(is_production: bool) -> Result<Option<ApnsConfig>, ConfigError> {
    let Some(key_path) = non_empty_env("APNS_KEY_PATH") else {
        return Ok(None);
    };
    let key_id = non_empty_env("APNS_KEY_ID").ok_or(ConfigError::Missing("APNS_KEY_ID"))?;
    let team_id = non_empty_env("APNS_TEAM_ID").ok_or(ConfigError::Missing("APNS_TEAM_ID"))?;
    let topic = non_empty_env("APNS_TOPIC").unwrap_or_else(|| "lu.osc.oscar".to_string());
    let use_sandbox = match non_empty_env("APNS_USE_SANDBOX") {
        Some(raw) => raw
            .parse()
            .map_err(|_| ConfigError::Invalid("APNS_USE_SANDBOX", "must be true/false"))?,
        None => !is_production,
    };
    Ok(Some(ApnsConfig {
        key_path: PathBuf::from(key_path),
        key_id,
        team_id,
        topic,
        use_sandbox,
    }))
}

/// `Some` iff FCM_SERVICE_ACCOUNT_PATH is set.
fn fcm_config_from_env() -> Result<Option<FcmConfig>, ConfigError> {
    let Some(path) = non_empty_env("FCM_SERVICE_ACCOUNT_PATH") else {
        return Ok(None);
    };
    Ok(Some(FcmConfig {
        service_account_path: PathBuf::from(path),
        project_id: non_empty_env("FCM_PROJECT_ID"),
    }))
}

/// Privacy-policy and imprint URLs for `GET /api/public/instance`: explicit overrides win,
/// otherwise `/datenschutz` and `/impressum` under the (trimmed, slash-stripped) frontend URL.
fn legal_urls(
    frontend_url: &str,
    privacy: Option<String>,
    imprint: Option<String>,
) -> (String, String) {
    let base = frontend_url.trim().trim_end_matches('/');
    (
        privacy.unwrap_or_else(|| format!("{base}/datenschutz")),
        imprint.unwrap_or_else(|| format!("{base}/impressum")),
    )
}

fn non_empty_env(name: &str) -> Option<String> {
    env::var(name)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

/// Reject placeholder / short JWT secrets so a copy-pasted `.env.example` cannot
/// sign tokens in production (B19).
fn validate_jwt_secret(secret: &str, is_production: bool) -> Result<(), ConfigError> {
    const PLACEHOLDERS: &[&str] = &[
        "your-super-secret-jwt-key-change-in-production",
        "change-me",
        "changeme",
        "secret",
        "jwt-secret",
    ];

    let trimmed = secret.trim();
    if trimmed.is_empty() {
        return Err(ConfigError::Invalid("JWT_SECRET", "must not be empty"));
    }

    if is_production && trimmed.len() < 32 {
        return Err(ConfigError::Invalid(
            "JWT_SECRET",
            "must be at least 32 characters in production",
        ));
    }
    if trimmed.len() < 16 {
        return Err(ConfigError::Invalid(
            "JWT_SECRET",
            "must be at least 16 characters",
        ));
    }

    let lower = trimmed.to_ascii_lowercase();
    if PLACEHOLDERS.iter().any(|p| lower == *p) {
        return Err(ConfigError::Invalid(
            "JWT_SECRET",
            "placeholder value is not allowed — generate a random secret",
        ));
    }

    Ok(())
}

/// CALDAV_URL: an absolute http(s) URL without embedded credentials, trailing `/` trimmed.
/// Basic-auth credentials travel on every request, so production only accepts cleartext to the
/// loopback interface — or anywhere when `allow_insecure` (CALDAV_ALLOW_INSECURE) is set, for a
/// CalDAV server on a private Docker network (the `radicale` service in docker-compose.prod.yml).
fn validate_caldav_url(
    raw: &str,
    is_production: bool,
    allow_insecure: bool,
) -> Result<String, ConfigError> {
    let url = raw.trim().trim_end_matches('/').to_string();
    let parsed = reqwest::Url::parse(&url)
        .map_err(|_| ConfigError::Invalid("CALDAV_URL", "must be an absolute http(s) URL"))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(ConfigError::Invalid(
            "CALDAV_URL",
            "must start with http:// or https://",
        ));
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(ConfigError::Invalid(
            "CALDAV_URL",
            "must not embed credentials; use CALDAV_USERNAME / CALDAV_PASSWORD",
        ));
    }
    // Compare the parsed host, not a string prefix.
    let host_is_loopback = matches!(
        parsed.host_str(),
        Some("127.0.0.1") | Some("localhost") | Some("[::1]") | Some("::1")
    );
    if is_production && parsed.scheme() == "http" && !host_is_loopback && !allow_insecure {
        return Err(ConfigError::Invalid(
            "CALDAV_URL",
            "must use https:// in production unless the server is on localhost \
             (or CALDAV_ALLOW_INSECURE=true for a private network)",
        ));
    }
    Ok(url)
}

/// CALDAV_PROFILE_SIGNING_CERT and _KEY come as a pair; blank counts as unset. The files are not
/// read here: the exporter may not have written them yet, and a missing file only means unsigned.
fn parse_profile_signing(
    cert: Option<String>,
    key: Option<String>,
) -> Result<Option<ProfileSigningPaths>, ConfigError> {
    let cert = cert.filter(|s| !s.trim().is_empty());
    let key = key.filter(|s| !s.trim().is_empty());
    match (cert, key) {
        (None, None) => Ok(None),
        (Some(cert), Some(key)) => Ok(Some(ProfileSigningPaths {
            cert_path: cert.trim().into(),
            key_path: key.trim().into(),
        })),
        _ => Err(ConfigError::Invalid(
            "CALDAV_PROFILE_SIGNING_CERT",
            "set together with CALDAV_PROFILE_SIGNING_KEY, or neither",
        )),
    }
}

/// DAV_PUBLIC_URL: the public origin (scheme, host, optional port; no path, credentials, query)
/// phones use for CalDAV. App passwords travel in every request's Basic auth, so production only
/// accepts `http://` to the loopback interface unless `allow_insecure` (DAV_PUBLIC_ALLOW_INSECURE,
/// deliberately separate from CALDAV_ALLOW_INSECURE).
fn validate_dav_public_url(
    raw: &str,
    is_production: bool,
    allow_insecure: bool,
) -> Result<String, ConfigError> {
    const KEY: &str = "DAV_PUBLIC_URL";
    let url = raw.trim().trim_end_matches('/').to_string();
    let parsed = reqwest::Url::parse(&url)
        .map_err(|_| ConfigError::Invalid(KEY, "must be an absolute http(s) URL"))?;
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
        return Err(ConfigError::Invalid(
            KEY,
            "must start with http:// or https://",
        ));
    }
    if !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.path() != "/"
        || parsed.query().is_some()
        || parsed.fragment().is_some()
    {
        return Err(ConfigError::Invalid(
            KEY,
            "must be an origin only (scheme, host, port), e.g. https://api.oscar.example",
        ));
    }
    let host_is_loopback = matches!(
        parsed.host_str(),
        Some("127.0.0.1") | Some("localhost") | Some("[::1]") | Some("::1")
    );
    if is_production && parsed.scheme() == "http" && !host_is_loopback && !allow_insecure {
        return Err(ConfigError::Invalid(
            KEY,
            "must use https:// in production unless the host is localhost \
             (or DAV_PUBLIC_ALLOW_INSECURE=true)",
        ));
    }
    Ok(url)
}

/// ALARM_RESPONSE_WINDOW_MINUTES: missing or blank → 10; otherwise an integer > 0.
pub(crate) fn parse_alarm_response_window_minutes(raw: Option<&str>) -> Result<i64, ConfigError> {
    const KEY: &str = "ALARM_RESPONSE_WINDOW_MINUTES";
    const MSG: &str = "must be an integer > 0";
    let minutes: i64 = raw
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("10")
        .parse()
        .map_err(|_| ConfigError::Invalid(KEY, MSG))?;
    if minutes <= 0 {
        return Err(ConfigError::Invalid(KEY, MSG));
    }
    Ok(minutes)
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("Missing required environment variable: {0}")]
    Missing(&'static str),
    #[error("Invalid environment variable {0}: {1}")]
    Invalid(&'static str, &'static str),
}

#[cfg(test)]
mod tests {
    use super::{
        legal_urls, parse_alarm_response_window_minutes, parse_profile_signing,
        validate_caldav_url, validate_dav_public_url, validate_jwt_secret, ConfigError,
    };

    #[test]
    fn legal_urls_default_to_frontend_paths() {
        assert_eq!(
            legal_urls("https://oscar.example", None, None),
            (
                "https://oscar.example/datenschutz".to_string(),
                "https://oscar.example/impressum".to_string()
            )
        );
    }

    #[test]
    fn legal_urls_strip_whitespace_and_trailing_slash() {
        assert_eq!(
            legal_urls(" https://oscar.example// ", None, None),
            (
                "https://oscar.example/datenschutz".to_string(),
                "https://oscar.example/impressum".to_string()
            )
        );
    }

    #[test]
    fn legal_urls_prefer_overrides() {
        assert_eq!(
            legal_urls(
                "https://oscar.example",
                Some("https://legal.example/privacy".into()),
                None
            ),
            (
                "https://legal.example/privacy".to_string(),
                "https://oscar.example/impressum".to_string()
            )
        );
        assert_eq!(
            legal_urls(
                "https://oscar.example",
                None,
                Some("https://legal.example/imprint".into())
            ),
            (
                "https://oscar.example/datenschutz".to_string(),
                "https://legal.example/imprint".to_string()
            )
        );
    }

    #[test]
    fn dav_public_url_accepts_origins_and_rejects_paths_and_credentials() {
        assert_eq!(
            validate_dav_public_url("http://127.0.0.1:8081/", false, false).unwrap(),
            "http://127.0.0.1:8081"
        );
        assert!(validate_dav_public_url("https://api.oscar.example", true, false).is_ok());
        for raw in [
            "api.oscar.example",
            "ftp://api.oscar.example",
            "https://api.oscar.example/api",
            "https://u:p@api.oscar.example",
            "https://api.oscar.example/?x=1",
        ] {
            assert!(
                matches!(
                    validate_dav_public_url(raw, false, false),
                    Err(ConfigError::Invalid("DAV_PUBLIC_URL", _))
                ),
                "{raw} accepted"
            );
        }
    }

    #[test]
    fn profile_signing_paths_come_as_a_pair() {
        assert!(parse_profile_signing(None, None).unwrap().is_none());
        assert!(parse_profile_signing(Some(" ".into()), Some("".into()))
            .unwrap()
            .is_none());
        let paths = parse_profile_signing(Some("/c.pem".into()), Some("/k.pem".into()))
            .unwrap()
            .unwrap();
        assert_eq!(paths.cert_path, std::path::PathBuf::from("/c.pem"));
        assert_eq!(paths.key_path, std::path::PathBuf::from("/k.pem"));
        assert!(parse_profile_signing(Some("/c.pem".into()), None).is_err());
        assert!(parse_profile_signing(None, Some("/k.pem".into())).is_err());
    }

    #[test]
    fn dav_public_url_rejects_remote_http_in_production_unless_allowed() {
        assert!(validate_dav_public_url("http://localhost:8081", true, false).is_ok());
        assert!(validate_dav_public_url("http://api.oscar.example", true, false).is_err());
        assert!(validate_dav_public_url("http://api.oscar.example", true, true).is_ok());
        assert!(validate_dav_public_url("http://10.0.2.2:8081", false, false).is_ok());
    }

    #[test]
    fn caldav_url_trims_trailing_slash_and_accepts_loopback_http_in_production() {
        assert_eq!(
            validate_caldav_url(" http://127.0.0.1:5232/ ", true, false).unwrap(),
            "http://127.0.0.1:5232"
        );
        assert!(validate_caldav_url("http://localhost:5232", true, false).is_ok());
        assert!(validate_caldav_url("https://dav.example.com", true, false).is_ok());
    }

    #[test]
    fn caldav_url_rejects_remote_http_in_production_unless_allowed() {
        assert!(matches!(
            validate_caldav_url("http://radicale:5232", true, false),
            Err(ConfigError::Invalid("CALDAV_URL", _))
        ));
        assert!(validate_caldav_url("http://radicale:5232", true, true).is_ok());
        assert!(validate_caldav_url("http://radicale:5232", false, false).is_ok());
    }

    #[test]
    fn caldav_url_rejects_bad_scheme_and_embedded_credentials_even_when_insecure_allowed() {
        for raw in [
            "ftp://radicale:5232",
            "radicale:5232",
            "http://u:p@radicale:5232",
        ] {
            assert!(matches!(
                validate_caldav_url(raw, true, true),
                Err(ConfigError::Invalid("CALDAV_URL", _))
            ));
        }
    }

    #[test]
    fn alarm_response_window_defaults_to_ten_minutes() {
        assert_eq!(parse_alarm_response_window_minutes(None).unwrap(), 10);
        assert_eq!(parse_alarm_response_window_minutes(Some("")).unwrap(), 10);
        assert_eq!(
            parse_alarm_response_window_minutes(Some("   ")).unwrap(),
            10
        );
    }

    #[test]
    fn alarm_response_window_parses_trimmed_integer() {
        assert_eq!(parse_alarm_response_window_minutes(Some(" 3 ")).unwrap(), 3);
        assert_eq!(parse_alarm_response_window_minutes(Some("24")).unwrap(), 24);
    }

    #[test]
    fn alarm_response_window_rejects_zero_negative_and_garbage() {
        for raw in ["0", "-1", "abc", "1.5"] {
            assert!(matches!(
                parse_alarm_response_window_minutes(Some(raw)),
                Err(ConfigError::Invalid("ALARM_RESPONSE_WINDOW_MINUTES", _))
            ));
        }
    }

    #[test]
    fn rejects_placeholder_jwt_secret() {
        assert!(
            validate_jwt_secret("your-super-secret-jwt-key-change-in-production", false).is_err()
        );
    }

    #[test]
    fn accepts_strong_dev_secret() {
        assert!(validate_jwt_secret("dev-only-not-for-production-use-abc123xyz", false).is_ok());
    }

    #[test]
    fn production_requires_longer_secret() {
        assert!(validate_jwt_secret("sixteen-char-sec", true).is_err());
        assert!(
            validate_jwt_secret("production-grade-secret-with-enough-entropy-here", true).is_ok()
        );
    }
}
