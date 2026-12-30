//! Firebase Cloud Messaging HTTP v1 with a service-account JSON.
//!
//! Auth is the two-step Google flow: sign an RS256 assertion with the
//! service account's private key, exchange it at `token_uri` for a bearer
//! access token (cached until a minute before it expires), then POST to
//! `/v1/projects/{project}/messages:send`. The provider is never contacted
//! from unit tests; the assertion and the response classification are pure.

use std::time::Duration;

use anyhow::Context as _;
use jsonwebtoken::{encode, Algorithm, EncodingKey, Header};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::sync::Mutex;
use tokio::time::Instant;

use super::{PushMessage, PushSendError};
use crate::config::FcmConfig;

const DEFAULT_TOKEN_URI: &str = "https://oauth2.googleapis.com/token";
const MESSAGING_SCOPE: &str = "https://www.googleapis.com/auth/firebase.messaging";
const ASSERTION_LIFETIME_SECS: i64 = 3600;
/// Refresh the access token this long before Google's `expires_in` runs out.
const ACCESS_TOKEN_MARGIN: Duration = Duration::from_secs(60);
/// Android notification channel the apps create at startup.
const ANDROID_CHANNEL_ID: &str = "default";

#[derive(Deserialize)]
struct ServiceAccount {
    client_email: String,
    private_key: String,
    token_uri: Option<String>,
    project_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssertionClaims {
    pub iss: String,
    pub scope: String,
    pub aud: String,
    pub iat: i64,
    pub exp: i64,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    expires_in: u64,
}

pub struct FcmClient {
    http: reqwest::Client,
    project_id: String,
    client_email: String,
    token_uri: String,
    encoding_key: EncodingKey,
    access_token: Mutex<Option<(String, Instant)>>,
}

impl FcmClient {
    /// Reads and parses the service-account file at startup so a bad path or
    /// malformed key fails fast.
    pub fn new(cfg: &FcmConfig) -> anyhow::Result<Self> {
        let raw = std::fs::read_to_string(&cfg.service_account_path).with_context(|| {
            format!(
                "reading FCM_SERVICE_ACCOUNT_PATH {}",
                cfg.service_account_path.display()
            )
        })?;
        Self::from_service_account_json(&raw, cfg.project_id.clone())
    }

    fn from_service_account_json(
        raw: &str,
        project_override: Option<String>,
    ) -> anyhow::Result<Self> {
        let account: ServiceAccount =
            serde_json::from_str(raw).context("FCM service account file is not valid JSON")?;
        let project_id = project_override
            .or(account.project_id)
            .context("FCM project id missing: set FCM_PROJECT_ID or use a service account JSON with project_id")?;
        let encoding_key = EncodingKey::from_rsa_pem(account.private_key.as_bytes())
            .context("FCM service account private_key is not a PEM-encoded RSA key")?;
        let token_uri = account
            .token_uri
            .unwrap_or_else(|| DEFAULT_TOKEN_URI.to_string());
        Self::check_token_uri(&token_uri)?;
        // No redirects: the signed assertion must only ever reach Google.
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .context("building FCM HTTP client")?;
        Ok(Self {
            http,
            project_id,
            client_email: account.client_email,
            token_uri,
            encoding_key,
            access_token: Mutex::new(None),
        })
    }

    pub fn project_id(&self) -> &str {
        &self.project_id
    }

    /// The service-account file is operator-controlled, but a tampered
    /// `token_uri` would hand our signed assertion to an arbitrary host.
    fn check_token_uri(uri: &str) -> anyhow::Result<()> {
        let parsed = reqwest::Url::parse(uri).context("FCM token_uri is not a valid URL")?;
        let host = parsed.host_str().unwrap_or("");
        let is_google = host == "googleapis.com" || host.ends_with(".googleapis.com");
        anyhow::ensure!(
            parsed.scheme() == "https" && is_google,
            "FCM token_uri must be an https://*.googleapis.com endpoint, got {uri}"
        );
        Ok(())
    }

    pub async fn send(&self, device_token: &str, msg: &PushMessage) -> Result<(), PushSendError> {
        let body = Self::request_body(device_token, msg);
        let url = format!(
            "https://fcm.googleapis.com/v1/projects/{}/messages:send",
            self.project_id
        );
        let mut retried = false;
        loop {
            let token = self.access_token().await?;
            let response = self
                .http
                .post(&url)
                .bearer_auth(&token)
                .json(&body)
                .send()
                .await
                .map_err(|e| {
                    PushSendError::Transient(format!("FCM request failed: {}", e.without_url()))
                })?;
            let status = response.status().as_u16();
            let text = response.text().await.unwrap_or_default();
            let json: Option<Value> = serde_json::from_str(&text).ok();

            if status == 401 && !retried {
                retried = true;
                self.invalidate_access_token(&token).await;
                continue;
            }
            return Self::classify_response(status, json.as_ref());
        }
    }

    /// HTTP v1 message: `notification` for the system tray, `data` (all strings)
    /// for in-app routing, high priority and the fixed channel on Android.
    pub fn request_body(device_token: &str, msg: &PushMessage) -> Value {
        json!({
            "message": {
                "token": device_token,
                "notification": { "title": msg.title, "body": msg.body },
                "data": msg.data,
                "android": {
                    "priority": "HIGH",
                    "notification": { "channel_id": ANDROID_CHANNEL_ID },
                },
            }
        })
    }

    /// Maps an FCM v1 response to the generic outcome. Pure, so the matrix is unit-tested.
    pub fn classify_response(status: u16, body: Option<&Value>) -> Result<(), PushSendError> {
        if status == 200 {
            return Ok(());
        }
        let error = body.and_then(|b| b.get("error"));
        let error_status = error
            .and_then(|e| e.get("status"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let error_code = error
            .and_then(|e| e.get("details"))
            .and_then(Value::as_array)
            .and_then(|details| {
                details
                    .iter()
                    .find_map(|d| d.get("errorCode").and_then(Value::as_str))
            })
            .unwrap_or("");
        let detail = if error_status.is_empty() && error_code.is_empty() {
            format!("FCM HTTP {status}")
        } else {
            format!("FCM HTTP {status} {error_status} {error_code}")
                .trim_end()
                .to_string()
        };

        // Only the explicit UNREGISTERED code proves the token is dead. A bare 404
        // also happens for a wrong project id, and that must not wipe every token.
        if error_code == "UNREGISTERED" {
            return Err(PushSendError::Unregistered);
        }
        let transient_code =
            |code: &str| matches!(code, "UNAVAILABLE" | "INTERNAL" | "QUOTA_EXCEEDED");
        if status == 429
            || status >= 500
            || transient_code(error_status)
            || transient_code(error_code)
        {
            return Err(PushSendError::Transient(detail));
        }
        Err(PushSendError::Permanent(detail))
    }

    pub fn assertion_claims(&self, now: i64) -> AssertionClaims {
        AssertionClaims {
            iss: self.client_email.clone(),
            scope: MESSAGING_SCOPE.to_string(),
            aud: self.token_uri.clone(),
            iat: now,
            exp: now + ASSERTION_LIFETIME_SECS,
        }
    }

    fn sign_assertion(&self, now: i64) -> Result<String, PushSendError> {
        encode(
            &Header::new(Algorithm::RS256),
            &self.assertion_claims(now),
            &self.encoding_key,
        )
        .map_err(|e| PushSendError::Permanent(format!("signing FCM assertion: {e}")))
    }

    /// Hand-built form body: the JWT alphabet is URL-safe, only the grant type needs escaping.
    fn token_request_body(assertion: &str) -> String {
        format!("grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Ajwt-bearer&assertion={assertion}")
    }

    async fn access_token(&self) -> Result<String, PushSendError> {
        let mut cached = self.access_token.lock().await;
        if let Some((token, expires_at)) = cached.as_ref() {
            if Instant::now() < *expires_at {
                return Ok(token.clone());
            }
        }
        let assertion = self.sign_assertion(chrono::Utc::now().timestamp())?;
        let response = self
            .http
            .post(&self.token_uri)
            .header("content-type", "application/x-www-form-urlencoded")
            .body(Self::token_request_body(&assertion))
            .send()
            .await
            .map_err(|e| {
                PushSendError::Transient(format!("FCM token request failed: {}", e.without_url()))
            })?;
        let status = response.status();
        let text = response.text().await.unwrap_or_default();
        if !status.is_success() {
            let error = if status.is_server_error() || status.as_u16() == 429 {
                PushSendError::Transient
            } else {
                PushSendError::Permanent
            };
            return Err(error(format!("FCM token endpoint returned HTTP {status}")));
        }
        let parsed: TokenResponse = serde_json::from_str(&text)
            .map_err(|e| PushSendError::Permanent(format!("FCM token response unreadable: {e}")))?;
        let lifetime = Duration::from_secs(parsed.expires_in).saturating_sub(ACCESS_TOKEN_MARGIN);
        *cached = Some((parsed.access_token.clone(), Instant::now() + lifetime));
        Ok(parsed.access_token)
    }

    /// Compare-and-clear, so concurrent 401s trigger one token refresh, not eight.
    async fn invalidate_access_token(&self, rejected: &str) {
        let mut cached = self.access_token.lock().await;
        if cached.as_ref().is_some_and(|(token, _)| token == rejected) {
            *cached = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jsonwebtoken::{decode, decode_header, DecodingKey, Validation};

    // Throwaway 2048-bit RSA key pair generated for these tests. Not used anywhere else.
    const TEST_RSA_PRIVATE_PEM: &str = "-----BEGIN PRIVATE KEY-----
MIIEvwIBADANBgkqhkiG9w0BAQEFAASCBKkwggSlAgEAAoIBAQDVJs1ejkUZ2pz5
VrZHqZEsnDcQH++rgHpUj+Z8Aq/pQ16BwO3CapPQcduixBQRWbxve1asIYF4FBkm
OQ6eMNo6Ee5h+GnzYVlFEPRKGpMDVAi5l6q3slyMSEj1JVG2nIkTVnaCMUR5rdXl
rZZSBgdlPcMt3d425tu+VDDE/Nbm2s4YWhFucJv5v0As+jOyLLCyrPmgikIiAAF3
gjNzdwBC8hZMrYsFbZKrCB1X+KixnyudLlNdOXKIZEbTdAi/GhCYH9Piuelopgx/
pINmbDJTXXYU2dhdXOExa4oDIelbrlFoJpDBE6Zn0rGCYTBVVkmZ8bWjGkEZutk8
452VPh1/AgMBAAECggEACXdQLo9V7UiCqSYbMUKMEnWbkmlArRanGCNN4psB8fOO
eme1h2lRSDQOQ4O+umiIUFEjb8CLLeiCl2p4Rjk4L9UFB6/PEMJ1gvY2SyYz+jVc
r9VW/RJ8PrSlHNH794arJcM0vyJt/pNkSO91Gg5vfKUKCnrsd/a3spOtmMn7x0PC
iDGPkmJ+HlUTkaVQb9p+dvefNV2eEHEdl4wFCEmVUhDL8qK/Kqs95hFOt+M+ZRYa
yLlbAm4eptKT8nxzqS+/nu0n8FC+JCdMdhulVuFgbnfriIZhiOK2w9a9VZgxH4iJ
6/TAJVjPkwIbsRYpeSTI+aVxjEFJ/Fa1SmsWlv96hQKBgQD/GhFUueDCWr8cVr62
avRmMqFcOIfNAVWjREhOiphSdsGe3JGf+XSQs0CUX5+NmHOXsTQfeaqBwwNeqf5W
Wtqw+aDe9ymUn4SubR3e1oVm1Tlb5gBxtQnjWTzZgnnUBjD/35CkeE6LXfqmvDWw
d7kdO7VE+J12iuqaDYY8xZjnAwKBgQDV5uxbx/Nq5evJWmYNsILOklU4QaGqpPtJ
KfsV6zwJQp0Xvwig/nqx5kH9lZ6F+0PHCkQyw6mVm7Xk26BX3wtGlHHGZKpITgoM
dMPSYrdnA9ltIbUGfyNktLwymyxlZjstsPyl9Cii55GG0iUeB7kLnCpNxf0OUVux
H2lAb2n41QKBgQD8oU4kf+fr0X6NjAJWGNlsFBvkfj9OcFHk3AxXa72pfN4Gexzk
NmCPpFUCGyihSya+RMj/mreWxg+iQesUjekhdjUwWckd3FPDgWAhfISj7+lb7wzl
jon6UjeGmEYaCP+hhj9yAYqXTjyZvq3U0tvJ7YV4hlU6PhxS763OpUjlDQKBgQCJ
nqIRRusIqtbx3FRumFMAfsuPf0J5XN5Dq1vdNVSSDKavoXv2wOPF04Q/l+S/BPMN
e0B3fMV9+QmlLdzSzDEf/t/YqemYzYTPkMxwbozbHXHlMdubS29FGrc+w/FjZ8vJ
UOasCxOeA+jwWgIBeSyIGLhrA2gVryiUI8Z+62+95QKBgQCHURgnaJB7HOa3la2n
kxKgetlUG4QerJ9/uODjm1odtQXm/N3Bii8/ZdKinrDKiETBuXDBzJd1OG9314rq
7hKGi552BFpjSkAo/TCbpgP3kb6v7LbC8B8HZWh4ea6283ZWdvPrnqcBXkdAWXAT
ILL54V6lr12iIDz9kMSKV2Z39w==
-----END PRIVATE KEY-----
";
    const TEST_RSA_PUBLIC_PEM: &str = "-----BEGIN PUBLIC KEY-----
MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEA1SbNXo5FGdqc+Va2R6mR
LJw3EB/vq4B6VI/mfAKv6UNegcDtwmqT0HHbosQUEVm8b3tWrCGBeBQZJjkOnjDa
OhHuYfhp82FZRRD0ShqTA1QIuZeqt7JcjEhI9SVRtpyJE1Z2gjFEea3V5a2WUgYH
ZT3DLd3eNubbvlQwxPzW5trOGFoRbnCb+b9ALPozsiywsqz5oIpCIgABd4Izc3cA
QvIWTK2LBW2SqwgdV/iosZ8rnS5TXTlyiGRG03QIvxoQmB/T4rnpaKYMf6SDZmwy
U112FNnYXVzhMWuKAyHpW65RaCaQwROmZ9KxgmEwVVZJmfG1oxpBGbrZPOOdlT4d
fwIDAQAB
-----END PUBLIC KEY-----
";

    fn service_account_json(with_project: bool, with_token_uri: bool) -> String {
        let mut account = json!({
            "type": "service_account",
            "client_email": "oscar@example-project.iam.gserviceaccount.com",
            "private_key": TEST_RSA_PRIVATE_PEM,
        });
        if with_project {
            account["project_id"] = json!("example-project");
        }
        if with_token_uri {
            account["token_uri"] = json!("https://oauth2.googleapis.com/token?x=1");
        }
        account.to_string()
    }

    fn client() -> FcmClient {
        FcmClient::from_service_account_json(&service_account_json(true, false), None)
            .expect("client")
    }

    fn fcm_error(status: &str, code: Option<&str>) -> Value {
        let mut error = json!({ "error": { "status": status, "message": "x" } });
        if let Some(code) = code {
            error["error"]["details"] = json!([
                { "@type": "type.googleapis.com/google.rpc.ErrorInfo", "reason": "r" },
                { "@type": "type.googleapis.com/google.firebase.fcm.v1.FcmError", "errorCode": code }
            ]);
        }
        error
    }

    #[test]
    fn project_id_comes_from_override_then_json() {
        assert_eq!(client().project_id(), "example-project");
        let overridden = FcmClient::from_service_account_json(
            &service_account_json(true, false),
            Some("other".into()),
        )
        .expect("client");
        assert_eq!(overridden.project_id(), "other");
        assert!(
            FcmClient::from_service_account_json(&service_account_json(false, false), None)
                .is_err()
        );
    }

    #[test]
    fn token_uri_must_be_a_google_https_endpoint() {
        for bad in [
            "http://oauth2.googleapis.com/token",
            "https://oauth2.example.test/token",
            "https://evil.com/googleapis.com",
            "not a url",
        ] {
            let mut account: Value =
                serde_json::from_str(&service_account_json(true, false)).expect("json");
            account["token_uri"] = json!(bad);
            assert!(
                FcmClient::from_service_account_json(&account.to_string(), None).is_err(),
                "{bad} should be rejected"
            );
        }
        assert!(FcmClient::check_token_uri("https://oauth2.googleapis.com/token").is_ok());
        assert!(FcmClient::check_token_uri("https://googleapis.com/token").is_ok());
    }

    #[test]
    fn classification_matrix() {
        assert_eq!(FcmClient::classify_response(200, None), Ok(()));
        // A bare 404 (wrong project id, wrong URL) must not prune tokens.
        assert!(matches!(
            FcmClient::classify_response(404, None),
            Err(PushSendError::Permanent(_))
        ));
        assert_eq!(
            FcmClient::classify_response(404, Some(&fcm_error("NOT_FOUND", Some("UNREGISTERED")))),
            Err(PushSendError::Unregistered)
        );
        assert_eq!(
            FcmClient::classify_response(
                400,
                Some(&fcm_error("INVALID_ARGUMENT", Some("UNREGISTERED")))
            ),
            Err(PushSendError::Unregistered)
        );
        assert!(matches!(
            FcmClient::classify_response(404, Some(&fcm_error("NOT_FOUND", None))),
            Err(PushSendError::Permanent(_))
        ));
        for status in [429, 500, 503] {
            assert!(
                matches!(
                    FcmClient::classify_response(status, None),
                    Err(PushSendError::Transient(_))
                ),
                "{status}"
            );
        }
        for code in ["UNAVAILABLE", "INTERNAL", "QUOTA_EXCEEDED"] {
            assert!(
                matches!(
                    FcmClient::classify_response(400, Some(&fcm_error("X", Some(code)))),
                    Err(PushSendError::Transient(_))
                ),
                "{code}"
            );
            assert!(
                matches!(
                    FcmClient::classify_response(400, Some(&fcm_error(code, None))),
                    Err(PushSendError::Transient(_))
                ),
                "{code}"
            );
        }
        match FcmClient::classify_response(
            400,
            Some(&fcm_error("INVALID_ARGUMENT", Some("INVALID_ARGUMENT"))),
        ) {
            Err(PushSendError::Permanent(msg)) => {
                assert!(msg.contains("INVALID_ARGUMENT"), "{msg}")
            }
            other => panic!("unexpected {other:?}"),
        }
        assert!(matches!(
            FcmClient::classify_response(403, None),
            Err(PushSendError::Permanent(_))
        ));
    }

    #[test]
    fn assertion_claims_target_messaging_scope_for_one_hour() {
        let claims = client().assertion_claims(1_700_000_000);
        assert_eq!(claims.iss, "oscar@example-project.iam.gserviceaccount.com");
        assert_eq!(claims.scope, MESSAGING_SCOPE);
        assert_eq!(claims.aud, DEFAULT_TOKEN_URI);
        assert_eq!(claims.exp - claims.iat, 3600);

        let custom = FcmClient::from_service_account_json(&service_account_json(true, true), None)
            .expect("client");
        assert_eq!(
            custom.assertion_claims(0).aud,
            "https://oauth2.googleapis.com/token?x=1"
        );
    }

    #[test]
    fn assertion_is_a_verifiable_rs256_token() {
        let token = client().sign_assertion(1_700_000_000).expect("sign");
        assert_eq!(decode_header(&token).expect("header").alg, Algorithm::RS256);

        let mut validation = Validation::new(Algorithm::RS256);
        validation.validate_exp = false;
        validation.validate_aud = false;
        validation.set_required_spec_claims::<&str>(&[]);
        let key = DecodingKey::from_rsa_pem(TEST_RSA_PUBLIC_PEM.as_bytes()).expect("public key");
        let data = decode::<AssertionClaims>(&token, &key, &validation).expect("verified token");
        assert_eq!(data.claims, client().assertion_claims(1_700_000_000));
    }

    #[test]
    fn token_request_body_is_form_encoded() {
        let body = FcmClient::token_request_body("a.b.c");
        assert_eq!(
            body,
            "grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Ajwt-bearer&assertion=a.b.c"
        );
    }

    #[test]
    fn request_body_uses_default_channel_and_string_data() {
        let msg = PushMessage::test().stamped(uuid::Uuid::nil(), "Oscar");
        let body = FcmClient::request_body("device-token", &msg);
        let message = &body["message"];
        assert_eq!(message["token"], "device-token");
        assert_eq!(
            message["notification"]["title"],
            "Oscar: Testbenachrichtigung"
        );
        assert_eq!(message["android"]["priority"], "HIGH");
        assert_eq!(message["android"]["notification"]["channel_id"], "default");
        let data = message["data"].as_object().expect("data object");
        assert_eq!(data["type"], "test_notification");
        assert!(data.values().all(Value::is_string));
    }
}
