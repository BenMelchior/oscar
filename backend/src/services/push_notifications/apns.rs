//! Apple Push Notification service over HTTP/2 with token-based (`.p8`) auth.
//!
//! One provider JWT (ES256, `kid` = key id, `iss` = team id) is minted and
//! reused for 50 minutes — Apple rejects tokens older than an hour and rate
//! limits refreshes under 20 minutes. Nothing here talks to Apple during unit
//! tests; `classify_response` and the JWT shape are pure and tested as such.

use std::time::Duration;

use anyhow::Context as _;
use jsonwebtoken::{encode, Algorithm, EncodingKey, Header};
use serde::Serialize;
use serde_json::{json, Value};
use tokio::sync::Mutex;
use tokio::time::Instant;

use super::{PushMessage, PushSendError};
use crate::config::ApnsConfig;

const SANDBOX_URL: &str = "https://api.sandbox.push.apple.com";
const PRODUCTION_URL: &str = "https://api.push.apple.com";
/// Apple accepts provider tokens for 60 min; refresh well before that.
const PROVIDER_TOKEN_TTL: Duration = Duration::from_secs(50 * 60);

pub struct ApnsClient {
    http: reqwest::Client,
    base_url: &'static str,
    topic: String,
    key_id: String,
    team_id: String,
    encoding_key: EncodingKey,
    provider_token: Mutex<Option<(String, Instant)>>,
}

#[derive(Serialize)]
struct ProviderClaims<'a> {
    iss: &'a str,
    iat: i64,
}

impl ApnsClient {
    /// Reads the `.p8` key at startup so a bad path fails fast, not on the first alarm.
    pub fn new(cfg: &ApnsConfig) -> anyhow::Result<Self> {
        let pem = std::fs::read(&cfg.key_path)
            .with_context(|| format!("reading APNS_KEY_PATH {}", cfg.key_path.display()))?;
        Self::from_parts(&pem, &cfg.key_id, &cfg.team_id, &cfg.topic, cfg.use_sandbox)
    }

    fn from_parts(
        pem: &[u8],
        key_id: &str,
        team_id: &str,
        topic: &str,
        use_sandbox: bool,
    ) -> anyhow::Result<Self> {
        let encoding_key = EncodingKey::from_ec_pem(pem)
            .context("APNS_KEY_PATH is not a PEM-encoded EC (P-256) key")?;
        let http = reqwest::Client::builder()
            .http2_prior_knowledge()
            .http2_keep_alive_interval(Duration::from_secs(60))
            .timeout(Duration::from_secs(10))
            .build()
            .context("building APNs HTTP client")?;
        Ok(Self {
            http,
            base_url: if use_sandbox {
                SANDBOX_URL
            } else {
                PRODUCTION_URL
            },
            topic: topic.to_string(),
            key_id: key_id.to_string(),
            team_id: team_id.to_string(),
            encoding_key,
            provider_token: Mutex::new(None),
        })
    }

    pub fn base_url(&self) -> &str {
        self.base_url
    }

    /// Sends one alert to one device. `Err(Unregistered)` means the caller must
    /// drop the token; other errors are reported, never retried here except for
    /// a single retry after a rejected provider token.
    pub async fn send(&self, device_token: &str, msg: &PushMessage) -> Result<(), PushSendError> {
        let body = Self::request_body(msg);
        let url = format!("{}/3/device/{}", self.base_url, device_token);
        let mut retried = false;
        loop {
            let token = self.provider_token().await?;
            let response = self
                .http
                .post(&url)
                .header("apns-topic", &self.topic)
                .header("apns-push-type", "alert")
                .header("apns-priority", "10")
                .header("authorization", format!("bearer {token}"))
                .json(&body)
                .send()
                .await
                .map_err(|e| {
                    PushSendError::Transient(format!("APNs request failed: {}", e.without_url()))
                })?;
            let status = response.status().as_u16();
            let text = response.text().await.unwrap_or_default();
            let json: Option<Value> = serde_json::from_str(&text).ok();

            if !retried && Self::is_provider_token_error(status, json.as_ref()) {
                retried = true;
                self.invalidate_provider_token(&token).await;
                continue;
            }
            return Self::classify_response(status, json.as_ref());
        }
    }

    /// `{"aps":{"alert":{title,body},"sound":"default","thread-id":instanceId}, ...data}` —
    /// the custom keys sit at the top level, where `UNNotification.request.content.userInfo`
    /// exposes them to the app. `thread-id` (present once the message is stamped) groups
    /// banners per Oscar server in Notification Center.
    pub fn request_body(msg: &PushMessage) -> Value {
        let mut body = json!({
            "aps": {
                "alert": { "title": msg.title, "body": msg.body },
                "sound": "default",
            }
        });
        if let Some(thread_id) = msg.data.get("instanceId") {
            body["aps"]["thread-id"] = Value::String(thread_id.clone());
        }
        if let Some(object) = body.as_object_mut() {
            for (key, value) in &msg.data {
                object.insert(key.clone(), Value::String(value.clone()));
            }
        }
        body
    }

    /// Maps an APNs response to the generic outcome. Pure, so the matrix is unit-tested.
    pub fn classify_response(status: u16, body: Option<&Value>) -> Result<(), PushSendError> {
        let reason = Self::reason(body);
        match status {
            200 => Ok(()),
            410 => Err(PushSendError::Unregistered),
            // DeviceTokenNotForTopic is deliberately *not* here: it means APNS_TOPIC
            // is wrong on the server, and pruning every token for a config error
            // would be the wrong reaction.
            400 if matches!(reason, "BadDeviceToken" | "Unregistered") => {
                Err(PushSendError::Unregistered)
            }
            429 | 500..=599 => Err(PushSendError::Transient(Self::describe(status, reason))),
            _ => Err(PushSendError::Permanent(Self::describe(status, reason))),
        }
    }

    fn is_provider_token_error(status: u16, body: Option<&Value>) -> bool {
        status == 403
            && matches!(
                Self::reason(body),
                "ExpiredProviderToken" | "InvalidProviderToken"
            )
    }

    fn reason(body: Option<&Value>) -> &str {
        body.and_then(|b| b.get("reason"))
            .and_then(Value::as_str)
            .unwrap_or("")
    }

    fn describe(status: u16, reason: &str) -> String {
        if reason.is_empty() {
            format!("APNs HTTP {status}")
        } else {
            format!("APNs HTTP {status} {reason}")
        }
    }

    async fn provider_token(&self) -> Result<String, PushSendError> {
        let mut cached = self.provider_token.lock().await;
        if let Some((token, issued)) = cached.as_ref() {
            if issued.elapsed() < PROVIDER_TOKEN_TTL {
                return Ok(token.clone());
            }
        }
        let token = self.sign_provider_token(chrono::Utc::now().timestamp())?;
        *cached = Some((token.clone(), Instant::now()));
        Ok(token)
    }

    /// Compare-and-clear: with several sends in flight, only the first 403 for a
    /// given token mints a replacement; the others reuse it instead of each
    /// minting their own (Apple answers that with TooManyProviderTokenUpdates).
    async fn invalidate_provider_token(&self, rejected: &str) {
        let mut cached = self.provider_token.lock().await;
        if cached.as_ref().is_some_and(|(token, _)| token == rejected) {
            *cached = None;
        }
    }

    fn sign_provider_token(&self, iat: i64) -> Result<String, PushSendError> {
        let mut header = Header::new(Algorithm::ES256);
        header.kid = Some(self.key_id.clone());
        let claims = ProviderClaims {
            iss: &self.team_id,
            iat,
        };
        encode(&header, &claims, &self.encoding_key)
            .map_err(|e| PushSendError::Permanent(format!("signing APNs provider token: {e}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jsonwebtoken::{decode, decode_header, DecodingKey, Validation};
    use serde::Deserialize;

    // Throwaway P-256 key pair generated for these tests. Not used anywhere else.
    const TEST_P256_PRIVATE_PEM: &str = "-----BEGIN PRIVATE KEY-----
MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQg8ru+IjnZG1OfroXw
Fe1NL1TRPLWhqp0teHqyw0QHLLuhRANCAAQf8egkkjFBEujzG/QDfPtJHLT3hzaz
ZKA9vfQwnypC3cPnYt/sZ/+iQcjOQSCWbIb0TXty6aopQOrwZ3NJFAAD
-----END PRIVATE KEY-----
";
    const TEST_P256_PUBLIC_PEM: &str = "-----BEGIN PUBLIC KEY-----
MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEH/HoJJIxQRLo8xv0A3z7SRy094c2
s2SgPb30MJ8qQt3D52Lf7Gf/okHIzkEglmyG9E17cumqKUDq8GdzSRQAAw==
-----END PUBLIC KEY-----
";

    fn client() -> ApnsClient {
        ApnsClient::from_parts(
            TEST_P256_PRIVATE_PEM.as_bytes(),
            "ABC123DEFG",
            "TEAM567890",
            "lu.osc.oscar",
            true,
        )
        .expect("test client")
    }

    fn reason(reason: &str) -> Value {
        json!({ "reason": reason })
    }

    #[test]
    fn ok_and_unregistered_classification() {
        assert_eq!(ApnsClient::classify_response(200, None), Ok(()));
        assert_eq!(
            ApnsClient::classify_response(410, Some(&reason("Unregistered"))),
            Err(PushSendError::Unregistered)
        );
        assert_eq!(
            ApnsClient::classify_response(410, None),
            Err(PushSendError::Unregistered)
        );
        for r in ["BadDeviceToken", "Unregistered"] {
            assert_eq!(
                ApnsClient::classify_response(400, Some(&reason(r))),
                Err(PushSendError::Unregistered),
                "{r}"
            );
        }
    }

    #[test]
    fn wrong_topic_is_a_server_error_not_a_dead_token() {
        assert!(matches!(
            ApnsClient::classify_response(400, Some(&reason("DeviceTokenNotForTopic"))),
            Err(PushSendError::Permanent(_))
        ));
    }

    #[test]
    fn bad_request_with_other_reason_is_permanent() {
        match ApnsClient::classify_response(400, Some(&reason("PayloadEmpty"))) {
            Err(PushSendError::Permanent(msg)) => assert!(msg.contains("PayloadEmpty"), "{msg}"),
            other => panic!("unexpected {other:?}"),
        }
        match ApnsClient::classify_response(404, None) {
            Err(PushSendError::Permanent(msg)) => assert_eq!(msg, "APNs HTTP 404"),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn rate_limit_and_server_errors_are_transient() {
        for status in [429, 500, 503] {
            assert!(
                matches!(
                    ApnsClient::classify_response(status, Some(&reason("x"))),
                    Err(PushSendError::Transient(_))
                ),
                "{status}"
            );
        }
    }

    /// 403 token errors trigger the one-shot retry in `send`; after that they are permanent.
    #[test]
    fn provider_token_errors_are_detected_and_otherwise_permanent() {
        let expired = reason("ExpiredProviderToken");
        let invalid = reason("InvalidProviderToken");
        assert!(ApnsClient::is_provider_token_error(403, Some(&expired)));
        assert!(ApnsClient::is_provider_token_error(403, Some(&invalid)));
        assert!(!ApnsClient::is_provider_token_error(
            403,
            Some(&reason("Forbidden"))
        ));
        assert!(!ApnsClient::is_provider_token_error(400, Some(&expired)));
        assert!(matches!(
            ApnsClient::classify_response(403, Some(&expired)),
            Err(PushSendError::Permanent(_))
        ));
    }

    #[test]
    fn sandbox_flag_picks_gateway() {
        assert_eq!(client().base_url(), SANDBOX_URL);
        let production =
            ApnsClient::from_parts(TEST_P256_PRIVATE_PEM.as_bytes(), "k", "t", "topic", false)
                .expect("client");
        assert_eq!(production.base_url(), PRODUCTION_URL);
    }

    #[test]
    fn provider_token_has_es256_header_kid_and_team_claims() {
        #[derive(Deserialize)]
        struct Claims {
            iss: String,
            iat: i64,
        }
        let token = client().sign_provider_token(1_700_000_000).expect("sign");

        let header = decode_header(&token).expect("header");
        assert_eq!(header.alg, Algorithm::ES256);
        assert_eq!(header.kid.as_deref(), Some("ABC123DEFG"));

        let mut validation = Validation::new(Algorithm::ES256);
        validation.validate_exp = false;
        validation.set_required_spec_claims::<&str>(&[]);
        let key = DecodingKey::from_ec_pem(TEST_P256_PUBLIC_PEM.as_bytes()).expect("public key");
        let data = decode::<Claims>(&token, &key, &validation).expect("verified token");
        assert_eq!(data.claims.iss, "TEAM567890");
        assert_eq!(data.claims.iat, 1_700_000_000);
    }

    #[test]
    fn request_body_places_data_keys_beside_aps() {
        let instance = uuid::Uuid::new_v4();
        let msg = PushMessage::intervention_created("42", Some("Brand"), None, uuid::Uuid::nil())
            .stamped(instance, "Oscar");
        let body = ApnsClient::request_body(&msg);
        assert_eq!(body["aps"]["alert"]["title"], "Oscar: Neuer Einsatz");
        assert_eq!(body["aps"]["alert"]["body"], "Brand · 42");
        assert_eq!(body["aps"]["sound"], "default");
        assert_eq!(body["aps"]["thread-id"], instance.to_string());
        assert_eq!(body["type"], "intervention_created");
        assert_eq!(body["targetScreen"], "InterventionDetail");
        assert_eq!(body["alarmId"], uuid::Uuid::nil().to_string());
        assert_eq!(body["incidentNumber"], "42");
        assert_eq!(body["instanceId"], instance.to_string());
        assert_eq!(body["instanceName"], "Oscar");
    }

    #[test]
    fn request_body_omits_thread_id_for_unstamped_messages() {
        let body = ApnsClient::request_body(&PushMessage::test());
        assert!(body["aps"].get("thread-id").is_none());
        assert_eq!(body["aps"]["alert"]["title"], "Testbenachrichtigung");
    }
}
