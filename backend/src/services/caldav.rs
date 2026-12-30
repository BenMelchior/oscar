//! Thin CalDAV client for the Oscar calendar server (Radicale in docker-compose).
//!
//! The backend is the only CalDAV client: it authenticates with a single service account and
//! keeps every calendar below `/<username>/<calendar id>/`. Who may read or write a calendar is
//! decided in Postgres (`services/calendars.rs`), never here. Only the handful of operations Oscar
//! needs are implemented: MKCALENDAR / PROPPATCH / DELETE for collections, PUT / GET / DELETE for
//! single `.ics` objects, and GET on a collection (Radicale serialises the whole collection as one
//! `VCALENDAR`, which `kiosk_ical::parse_ics_events_between` already understands).
//!
//! The CalDAV proxy (`handlers/dav.rs`) additionally uses `forward` to relay a phone's request to
//! one collection, `propfind_collections` for change tags, and `locate_object` finds events whose
//! file name is not `<uid>.ics` (created by a phone).

use std::time::Duration;

use std::collections::HashMap;

use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use reqwest::{Method, StatusCode};
use uuid::Uuid;

use crate::config::CalDavConfig;
use crate::error::{AppError, AppResult};
use crate::services::dav_xml::{self, PropName, NS_CALDAV, NS_CALSERVER};
use crate::services::ics;

#[derive(Clone)]
pub struct CalDavClient {
    client: reqwest::Client,
    /// Server origin without trailing slash.
    base_url: String,
    username: String,
    password: String,
}

/// Maximum collection body we are willing to read and parse.
const MAX_BODY_BYTES: usize = 8 * 1024 * 1024;
/// Maximum upstream body the CalDAV proxy reads (multistatus answers get rewritten in memory).
pub const MAX_FORWARD_BODY_BYTES: usize = 16 * 1024 * 1024;

/// Upstream answer to a forwarded request, body fully read.
#[derive(Debug)]
pub struct Forwarded {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Vec<u8>,
}

/// Change tags of one collection (`CS:getctag`, `D:sync-token`).
#[derive(Debug, Clone, Default)]
pub struct CollectionTags {
    pub ctag: Option<String>,
    pub sync_token: Option<String>,
}

/// An event object found by UID, wherever it is stored in the collection.
#[derive(Debug, Clone)]
pub struct LocatedObject {
    /// Upstream path of the object (`/<svc>/<calendar>/<name>`), percent-encoded.
    pub href: String,
    pub etag: Option<String>,
    pub ics: String,
}

/// Precondition for `put_object`.
#[derive(Debug, Clone, Copy)]
pub enum PutPrecondition<'a> {
    /// `If-None-Match: *` — create only; a UID collision is a 409.
    IfNoneMatch,
    /// `If-Match: <etag>` — update only if unchanged; `None` etag falls back to an unconditional
    /// overwrite (server did not return one).
    IfMatch(Option<&'a str>),
}

/// A single calendar object as stored on the server.
#[derive(Debug, Clone)]
pub struct CalDavObject {
    pub ics: String,
    pub etag: Option<String>,
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Object names are built from UIDs that end up in the request path; keep them to a safe set so a
/// UID can never escape the calendar collection.
pub fn is_safe_uid(uid: &str) -> bool {
    !uid.is_empty()
        && uid.len() <= 255
        && uid
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '@'))
        && !uid.starts_with('.')
}

impl CalDavClient {
    /// `None` when `CALDAV_ENABLED=false` — callers surface that as 503.
    pub fn new(config: &CalDavConfig) -> Option<Self> {
        if !config.enabled {
            tracing::info!("CalDAV disabled (CALDAV_ENABLED=false); calendar endpoints return 503");
            return None;
        }
        let client = match reqwest::Client::builder()
            .user_agent(format!("Oscar/{}", env!("CARGO_PKG_VERSION")))
            .timeout(Duration::from_secs(config.timeout_secs))
            .redirect(reqwest::redirect::Policy::none())
            .build()
        {
            Ok(c) => c,
            Err(e) => {
                tracing::error!("Failed to build CalDAV HTTP client: {e}. Calendars disabled.");
                return None;
            }
        };
        Some(Self {
            client,
            base_url: config.url.trim_end_matches('/').to_string(),
            username: config.username.clone(),
            password: config.password.clone(),
        })
    }

    /// The service account's principal (`/oscar/`); parent of every collection.
    pub fn principal_path(&self) -> String {
        format!("/{}/", self.username)
    }

    /// Collection path for a calendar, relative to the server origin (`/oscar/<id>/`).
    pub fn collection_path(&self, calendar_id: Uuid) -> String {
        format!("/{}/{}/", self.username, calendar_id)
    }

    fn object_path(collection_path: &str, uid: &str) -> String {
        format!("{collection_path}{uid}.ics")
    }

    fn request(&self, method: Method, path: &str) -> reqwest::RequestBuilder {
        self.client
            .request(method, format!("{}{}", self.base_url, path))
            .basic_auth(&self.username, Some(&self.password))
    }

    async fn send(&self, req: reqwest::RequestBuilder, what: &str) -> AppResult<reqwest::Response> {
        req.send()
            .await
            .map_err(|e| AppError::CalDav(format!("{what}: {e}")))
    }

    async fn fail(what: &str, res: reqwest::Response) -> AppError {
        let status = res.status();
        let body = res.text().await.unwrap_or_default();
        let snippet: String = body.chars().take(300).collect();
        AppError::CalDav(format!("{what}: HTTP {status}: {snippet}"))
    }

    fn calendar_props_xml(display_name: &str, description: Option<&str>, color: &str) -> String {
        let mut props = format!(
            "<D:displayname>{}</D:displayname><I:calendar-color>{}</I:calendar-color>",
            xml_escape(display_name),
            xml_escape(color)
        );
        props.push_str(&format!(
            "<C:calendar-description>{}</C:calendar-description>",
            xml_escape(description.unwrap_or(""))
        ));
        props
    }

    /// Create the collection. Fails if it already exists.
    pub async fn create_calendar(
        &self,
        collection_path: &str,
        display_name: &str,
        description: Option<&str>,
        color: &str,
    ) -> AppResult<()> {
        let body = format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\" ?>\
             <C:mkcalendar xmlns:D=\"DAV:\" xmlns:C=\"urn:ietf:params:xml:ns:caldav\" \
             xmlns:I=\"http://apple.com/ns/ical/\"><D:set><D:prop>{}\
             <C:supported-calendar-component-set><C:comp name=\"VEVENT\"/>\
             </C:supported-calendar-component-set></D:prop></D:set></C:mkcalendar>",
            Self::calendar_props_xml(display_name, description, color)
        );
        let method = Method::from_bytes(b"MKCALENDAR")
            .map_err(|e| AppError::Internal(format!("MKCALENDAR method: {e}")))?;
        let what = format!("MKCALENDAR {collection_path}");
        let res = self
            .send(
                self.request(method, collection_path)
                    .header("Content-Type", "application/xml; charset=utf-8")
                    .body(body),
                &what,
            )
            .await?;
        if res.status().is_success() {
            Ok(())
        } else {
            Err(Self::fail(&what, res).await)
        }
    }

    /// Update display name / description / colour on an existing collection.
    pub async fn update_calendar(
        &self,
        collection_path: &str,
        display_name: &str,
        description: Option<&str>,
        color: &str,
    ) -> AppResult<()> {
        let body = format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\" ?>\
             <D:propertyupdate xmlns:D=\"DAV:\" xmlns:C=\"urn:ietf:params:xml:ns:caldav\" \
             xmlns:I=\"http://apple.com/ns/ical/\"><D:set><D:prop>{}</D:prop></D:set>\
             </D:propertyupdate>",
            Self::calendar_props_xml(display_name, description, color)
        );
        let method = Method::from_bytes(b"PROPPATCH")
            .map_err(|e| AppError::Internal(format!("PROPPATCH method: {e}")))?;
        let what = format!("PROPPATCH {collection_path}");
        let res = self
            .send(
                self.request(method, collection_path)
                    .header("Content-Type", "application/xml; charset=utf-8")
                    .body(body),
                &what,
            )
            .await?;
        // 207 Multi-Status is the normal answer; treat any 2xx as fine.
        if res.status().is_success() {
            Ok(())
        } else {
            Err(Self::fail(&what, res).await)
        }
    }

    /// Delete a collection and everything in it. A missing collection is not an error.
    pub async fn delete_calendar(&self, collection_path: &str) -> AppResult<()> {
        let what = format!("DELETE {collection_path}");
        let res = self
            .send(self.request(Method::DELETE, collection_path), &what)
            .await?;
        if res.status().is_success() || res.status() == StatusCode::NOT_FOUND {
            Ok(())
        } else {
            Err(Self::fail(&what, res).await)
        }
    }

    /// Whole collection serialised as one `VCALENDAR` (Radicale behaviour). Empty string for an
    /// empty collection.
    pub async fn fetch_calendar_ics(&self, collection_path: &str) -> AppResult<String> {
        let what = format!("GET {collection_path}");
        let res = self
            .send(self.request(Method::GET, collection_path), &what)
            .await?;
        if !res.status().is_success() {
            return Err(Self::fail(&what, res).await);
        }
        Self::read_bounded_text(res, &what).await
    }

    /// Read a response body as UTF-8 text, refusing anything above `MAX_BODY_BYTES`.
    async fn read_bounded_text(res: reqwest::Response, what: &str) -> AppResult<String> {
        if let Some(len) = res.content_length() {
            if len as usize > MAX_BODY_BYTES {
                return Err(AppError::CalDav(format!(
                    "{what}: body too large ({len} bytes)"
                )));
            }
        }
        let bytes = res
            .bytes()
            .await
            .map_err(|e| AppError::CalDav(format!("{what}: read body: {e}")))?;
        if bytes.len() > MAX_BODY_BYTES {
            return Err(AppError::CalDav(format!(
                "{what}: body too large ({} bytes)",
                bytes.len()
            )));
        }
        String::from_utf8(bytes.to_vec())
            .map_err(|e| AppError::CalDav(format!("{what}: body is not UTF-8: {e}")))
    }

    pub async fn fetch_object(
        &self,
        collection_path: &str,
        uid: &str,
    ) -> AppResult<Option<CalDavObject>> {
        let path = Self::object_path(collection_path, uid);
        let what = format!("GET {path}");
        let res = self.send(self.request(Method::GET, &path), &what).await?;
        if res.status() == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if !res.status().is_success() {
            return Err(Self::fail(&what, res).await);
        }
        let etag = res
            .headers()
            .get(reqwest::header::ETAG)
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string());
        let ics = Self::read_bounded_text(res, &what).await?;
        Ok(Some(CalDavObject { ics, etag }))
    }

    /// Store an object under the given precondition; a failed precondition is a 409.
    pub async fn put_object(
        &self,
        collection_path: &str,
        uid: &str,
        ics: &str,
        precondition: PutPrecondition<'_>,
    ) -> AppResult<Option<String>> {
        if !is_safe_uid(uid) {
            return Err(AppError::Validation("Invalid event id".into()));
        }
        self.put_object_at(&Self::object_path(collection_path, uid), ics, precondition)
            .await
    }

    /// `put_object` for an object path as returned by `locate_object`.
    pub async fn put_object_at(
        &self,
        path: &str,
        ics: &str,
        precondition: PutPrecondition<'_>,
    ) -> AppResult<Option<String>> {
        let what = format!("PUT {path}");
        let mut req = self
            .request(Method::PUT, path)
            .header("Content-Type", "text/calendar; charset=utf-8")
            .body(ics.to_string());
        match precondition {
            PutPrecondition::IfNoneMatch => req = req.header("If-None-Match", "*"),
            PutPrecondition::IfMatch(Some(etag)) => req = req.header("If-Match", etag),
            PutPrecondition::IfMatch(None) => {}
        }
        let res = self.send(req, &what).await?;
        if res.status() == StatusCode::PRECONDITION_FAILED {
            return Err(AppError::Conflict(
                "The event was changed or removed in the meantime. Reload and try again.".into(),
            ));
        }
        if !res.status().is_success() {
            return Err(Self::fail(&what, res).await);
        }
        Ok(res
            .headers()
            .get(reqwest::header::ETAG)
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string()))
    }

    /// `Ok(false)` when the object did not exist.
    pub async fn delete_object(&self, collection_path: &str, uid: &str) -> AppResult<bool> {
        if !is_safe_uid(uid) {
            return Err(AppError::Validation("Invalid event id".into()));
        }
        self.delete_object_at(&Self::object_path(collection_path, uid))
            .await
    }

    /// `delete_object` for an object path as returned by `locate_object`.
    pub async fn delete_object_at(&self, path: &str) -> AppResult<bool> {
        let what = format!("DELETE {path}");
        let res = self.send(self.request(Method::DELETE, path), &what).await?;
        if res.status() == StatusCode::NOT_FOUND {
            return Ok(false);
        }
        if !res.status().is_success() {
            return Err(Self::fail(&what, res).await);
        }
        Ok(true)
    }

    /// Relay a request to the CalDAV server with the service account. Only the given headers
    /// travel upstream (never the client's `Authorization`). The body is read up to
    /// `MAX_FORWARD_BODY_BYTES`. The service account being refused (401/403) is a server-side
    /// misconfiguration, reported as 502 rather than handed to the client as its own failure.
    pub async fn forward(
        &self,
        method: Method,
        path: &str,
        headers: &[(HeaderName, HeaderValue)],
        body: Option<Vec<u8>>,
    ) -> AppResult<Forwarded> {
        let what = format!("{method} {path}");
        let mut req = self.request(method, path);
        for (name, value) in headers {
            req = req.header(name, value);
        }
        if let Some(body) = body {
            req = req.body(body);
        }
        let mut res = self.send(req, &what).await?;
        let status = res.status();
        if matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) {
            return Err(Self::fail(&what, res).await);
        }
        if res
            .content_length()
            .is_some_and(|len| len as usize > MAX_FORWARD_BODY_BYTES)
        {
            return Err(AppError::CalDav(format!("{what}: upstream body too large")));
        }
        let headers = res.headers().clone();
        let mut body = Vec::new();
        while let Some(chunk) = res
            .chunk()
            .await
            .map_err(|e| AppError::CalDav(format!("{what}: read body: {e}")))?
        {
            if body.len() + chunk.len() > MAX_FORWARD_BODY_BYTES {
                return Err(AppError::CalDav(format!("{what}: upstream body too large")));
            }
            body.extend_from_slice(&chunk);
        }
        Ok(Forwarded {
            status,
            headers,
            body,
        })
    }

    async fn multistatus(
        &self,
        method: &[u8],
        path: &str,
        depth: &str,
        body: String,
    ) -> AppResult<Vec<dav_xml::ParsedResponse>> {
        let method = Method::from_bytes(method)
            .map_err(|e| AppError::Internal(format!("DAV method: {e}")))?;
        let what = format!("{method} {path}");
        let res = self
            .forward(
                method,
                path,
                &[
                    (
                        reqwest::header::CONTENT_TYPE,
                        HeaderValue::from_static("application/xml; charset=utf-8"),
                    ),
                    (
                        HeaderName::from_static("depth"),
                        HeaderValue::from_str(depth)
                            .map_err(|e| AppError::Internal(format!("Depth header: {e}")))?,
                    ),
                ],
                Some(body.into_bytes()),
            )
            .await?;
        if res.status != StatusCode::MULTI_STATUS {
            return Err(AppError::CalDav(format!("{what}: HTTP {}", res.status)));
        }
        dav_xml::parse_multistatus(&res.body).map_err(|e| AppError::CalDav(format!("{what}: {e}")))
    }

    /// `getctag` and `sync-token` of every collection of the service account, keyed by
    /// collection path (`/<svc>/<calendar>/`). One PROPFIND for all calendars.
    pub async fn propfind_collections(&self) -> AppResult<HashMap<String, CollectionTags>> {
        let body = format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\
             <D:propfind xmlns:D=\"DAV:\" xmlns:CS=\"{NS_CALSERVER}\"><D:prop>\
             <CS:getctag/><D:sync-token/></D:prop></D:propfind>"
        );
        let root = format!("/{}/", self.username);
        let responses = self.multistatus(b"PROPFIND", &root, "1", body).await?;
        Ok(responses
            .into_iter()
            .map(|r| {
                let tags = CollectionTags {
                    ctag: r
                        .props
                        .get(&PropName::new(NS_CALSERVER, "getctag"))
                        .cloned(),
                    sync_token: r.props.get(&PropName::dav("sync-token")).cloned(),
                };
                (dav_xml::href_path(&r.href).to_string(), tags)
            })
            .collect())
    }

    /// Find the object holding `uid`. Oscar names objects `<uid>.ics`; phones pick their own
    /// names, so a miss (or a UID that cannot be a file name) falls back to a calendar-query on
    /// the UID. `text-match` is a substring match, so the UID is compared exactly afterwards.
    pub async fn locate_object(
        &self,
        collection_path: &str,
        uid: &str,
    ) -> AppResult<Option<LocatedObject>> {
        if is_safe_uid(uid) {
            if let Some(obj) = self.fetch_object(collection_path, uid).await? {
                if object_has_uid(&obj.ics, uid) {
                    return Ok(Some(LocatedObject {
                        href: Self::object_path(collection_path, uid),
                        etag: obj.etag,
                        ics: obj.ics,
                    }));
                }
            }
        }
        let body = format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\
             <C:calendar-query xmlns:D=\"DAV:\" xmlns:C=\"{NS_CALDAV}\">\
             <D:prop><D:getetag/><C:calendar-data/></D:prop>\
             <C:filter><C:comp-filter name=\"VCALENDAR\"><C:comp-filter name=\"VEVENT\">\
             <C:prop-filter name=\"UID\"><C:text-match collation=\"i;octet\">{}</C:text-match>\
             </C:prop-filter></C:comp-filter></C:comp-filter></C:filter></C:calendar-query>",
            xml_escape(uid)
        );
        let responses = self
            .multistatus(b"REPORT", collection_path, "1", body)
            .await?;
        for r in responses {
            let path = dav_xml::href_path(&r.href).to_string();
            // Never act on anything outside this collection, whatever the server answers.
            let Some(name) = path.strip_prefix(collection_path) else {
                continue;
            };
            if dav_xml::decode_object_name(name).is_none() {
                continue;
            }
            let Some(ics) = r.props.get(&PropName::caldav("calendar-data")) else {
                continue;
            };
            if object_has_uid(ics, uid) {
                return Ok(Some(LocatedObject {
                    href: path,
                    etag: r.props.get(&PropName::dav("getetag")).cloned(),
                    ics: ics.clone(),
                }));
            }
        }
        Ok(None)
    }
}

/// The object's master component carries exactly this UID.
fn object_has_uid(ics_body: &str, uid: &str) -> bool {
    ics::parse_vevents(ics_body)
        .map(|events| events.iter().any(|e| e.uid == uid))
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_uid_rejects_path_tricks() {
        assert!(is_safe_uid("5f1c2d3e-0000-4000-8000-000000000000"));
        assert!(is_safe_uid("abc@example.com"));
        assert!(!is_safe_uid(""));
        assert!(!is_safe_uid("../etc"));
        assert!(!is_safe_uid("a/b"));
        assert!(!is_safe_uid(".hidden"));
        assert!(!is_safe_uid("with space"));
    }

    #[test]
    fn xml_escapes_markup() {
        assert_eq!(xml_escape("a<b>&\"c\""), "a&lt;b&gt;&amp;&quot;c&quot;");
    }
}
