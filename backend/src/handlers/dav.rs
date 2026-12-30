//! CalDAV for native calendar apps (iOS/macOS Calendar, DAVx5). Oscar is an authenticated proxy
//! in front of Radicale: the phone signs in with an app password (`dav_basic_auth_middleware`),
//! Oscar answers discovery and collection properties from Postgres, and forwards object and
//! REPORT traffic to the one calendar the request addresses, rewriting hrefs both ways.
//!
//! Layout seen by clients (`U` = the signed-in user, `C` = an internal calendar they can access):
//!
//! ```text
//! /dav/                          root (current-user-principal)
//! /dav/principals/U/             principal (calendar-home-set)
//! /dav/calendars/U/              calendar home: one child per accessible internal calendar
//! /dav/calendars/U/C/            calendar collection  → Radicale /<svc>/C/
//! /dav/calendars/U/C/<object>    event object         → Radicale /<svc>/C/<object>
//! ```
//!
//! Another `U`, a hidden or external calendar, or a malformed object name is 404. Read-only
//! calendars refuse PUT and DELETE with 403 whatever the client thinks its privileges are.
//! Calendar administration (MKCALENDAR, PROPPATCH, collection DELETE, …) stays in Oscar.

use axum::{
    body::{to_bytes, Body},
    extract::{Request, State},
    http::{header, HeaderMap, HeaderName, HeaderValue, Method, StatusCode},
    response::{IntoResponse, Response},
};
use icalendar::parser::unfold;
use serde_json::json;
use std::sync::Arc;
use uuid::Uuid;

use crate::{
    error::AppError,
    handlers::AppState,
    models::CreateAuditLog,
    services::{
        caldav::{CalDavClient, CollectionTags},
        caldav_access::DavPrincipal,
        calendars::{AccessibleCalendar, CalendarKind, PERMISSION_MANAGE},
        dav_xml::{
            self, HrefMapper, PropName, PropValue, PropfindRequest, ResourceProps, NS_APPLE_ICAL,
            NS_CALDAV, NS_CALSERVER,
        },
    },
};

pub const MAX_REQUEST_BODY_BYTES: usize = 1024 * 1024;
const DAV_CAPABILITIES: &str = "1, 3, calendar-access";
const ALLOW: &str = "OPTIONS, GET, HEAD, PUT, DELETE, PROPFIND, PROPPATCH, REPORT";
const XML_CONTENT_TYPE: &str = "application/xml; charset=utf-8";
const DEPTH: HeaderName = HeaderName::from_static("depth");
const IF_MATCH: HeaderName = HeaderName::from_static("if-match");
const IF_NONE_MATCH: HeaderName = HeaderName::from_static("if-none-match");

// ---- Paths ----

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DavPath {
    Root,
    Principal(Uuid),
    Home(Uuid),
    Collection(Uuid, Uuid),
    /// Raw (still percent-encoded) object name; validated with `decode_object_name`.
    Object(Uuid, Uuid, String),
}

impl DavPath {
    fn owner(&self) -> Option<Uuid> {
        match self {
            DavPath::Root => None,
            DavPath::Principal(u)
            | DavPath::Home(u)
            | DavPath::Collection(u, _)
            | DavPath::Object(u, _, _) => Some(*u),
        }
    }
}

/// Parse the request path (as sent, percent-encoded). `None` → 404.
pub fn parse_dav_path(path: &str) -> Option<DavPath> {
    let rest = path.strip_prefix("/dav")?;
    if rest.is_empty() || rest == "/" {
        return Some(DavPath::Root);
    }
    let rest = rest.strip_prefix('/')?;
    let trailing_slash = rest.ends_with('/');
    let segments: Vec<&str> = rest.strip_suffix('/').unwrap_or(rest).split('/').collect();
    if segments.iter().any(|s| s.is_empty()) {
        return None;
    }
    let id = |s: &str| Uuid::parse_str(s).ok();
    match segments.as_slice() {
        ["principals", u] => Some(DavPath::Principal(id(u)?)),
        ["calendars", u] => Some(DavPath::Home(id(u)?)),
        ["calendars", u, c] => Some(DavPath::Collection(id(u)?, id(c)?)),
        ["calendars", u, c, object] if !trailing_slash => {
            dav_xml::decode_object_name(object)?;
            Some(DavPath::Object(id(u)?, id(c)?, (*object).to_string()))
        }
        _ => None,
    }
}

fn principal_href(user_id: Uuid) -> String {
    format!("/dav/principals/{user_id}/")
}

fn home_href(user_id: Uuid) -> String {
    format!("/dav/calendars/{user_id}/")
}

fn collection_href(user_id: Uuid, calendar_id: Uuid) -> String {
    format!("/dav/calendars/{user_id}/{calendar_id}/")
}

// ---- Responses ----

fn with_dav_headers(mut res: Response) -> Response {
    res.headers_mut()
        .insert("dav", HeaderValue::from_static(DAV_CAPABILITIES));
    res
}

fn status(code: StatusCode) -> Response {
    with_dav_headers(code.into_response())
}

fn xml(code: StatusCode, body: impl Into<Body>) -> Response {
    with_dav_headers(
        (
            code,
            [(
                header::CONTENT_TYPE,
                HeaderValue::from_static(XML_CONTENT_TYPE),
            )],
            body.into(),
        )
            .into_response(),
    )
}

fn multistatus(resources: &[ResourceProps]) -> Response {
    xml(
        StatusCode::MULTI_STATUS,
        dav_xml::render_multistatus(resources),
    )
}

fn method_not_allowed() -> Response {
    let mut res = status(StatusCode::METHOD_NOT_ALLOWED);
    res.headers_mut()
        .insert(header::ALLOW, HeaderValue::from_static(ALLOW));
    res
}

/// DAV clients get bare status codes, not Oscar's JSON errors.
fn error_response(e: AppError) -> Response {
    let code = match &e {
        AppError::Validation(_) => StatusCode::BAD_REQUEST,
        AppError::Forbidden(_) => StatusCode::FORBIDDEN,
        AppError::NotFound(_) => StatusCode::NOT_FOUND,
        AppError::Conflict(_) => StatusCode::CONFLICT,
        AppError::ServiceUnavailable(_) => StatusCode::SERVICE_UNAVAILABLE,
        AppError::CalDav(msg) => {
            tracing::error!("CalDAV proxy upstream error: {msg}");
            StatusCode::BAD_GATEWAY
        }
        other => {
            tracing::error!("CalDAV proxy error: {other}");
            StatusCode::INTERNAL_SERVER_ERROR
        }
    };
    status(code)
}

/// Errors are finished responses (boxed: `Response` is large).
type DavResult<T = Response> = Result<T, Box<Response>>;

fn fail(e: AppError) -> Box<Response> {
    Box::new(error_response(e))
}

fn not_found() -> Box<Response> {
    Box::new(status(StatusCode::NOT_FOUND))
}

fn forbidden() -> Box<Response> {
    Box::new(status(StatusCode::FORBIDDEN))
}

// ---- Properties ----

fn privilege_set(can_write: bool) -> String {
    let mut privileges = vec!["read"];
    if can_write {
        privileges.extend(["write-content", "bind", "unbind"]);
    }
    privileges
        .iter()
        .map(|p| format!("<D:privilege><D:{p}/></D:privilege>"))
        .collect()
}

fn supported_reports() -> String {
    [
        "C:calendar-query",
        "C:calendar-multiget",
        "D:sync-collection",
    ]
    .iter()
    .map(|r| format!("<D:supported-report><D:report><{r}/></D:report></D:supported-report>"))
    .collect()
}

/// Root and principal: discovery only.
fn principal_props(principal: &DavPrincipal, is_principal: bool) -> Vec<(PropName, PropValue)> {
    let me = principal_href(principal.user_id);
    let resourcetype = if is_principal {
        "<D:principal/><D:collection/>"
    } else {
        "<D:collection/>"
    };
    vec![
        (
            PropName::dav("resourcetype"),
            PropValue::Xml(resourcetype.into()),
        ),
        (
            PropName::dav("displayname"),
            PropValue::Text(if is_principal {
                principal.display_name.clone()
            } else {
                "Oscar".into()
            }),
        ),
        (
            PropName::dav("current-user-principal"),
            PropValue::Hrefs(vec![me.clone()]),
        ),
        (PropName::dav("principal-URL"), PropValue::Hrefs(vec![me])),
        (
            PropName::caldav("calendar-home-set"),
            PropValue::Hrefs(vec![home_href(principal.user_id)]),
        ),
        (
            PropName::caldav("calendar-user-address-set"),
            PropValue::Hrefs(
                principal
                    .email
                    .iter()
                    .map(|e| format!("mailto:{e}"))
                    .collect(),
            ),
        ),
        (
            PropName::dav("supported-report-set"),
            PropValue::Xml(supported_reports()),
        ),
    ]
}

fn home_props(principal: &DavPrincipal) -> Vec<(PropName, PropValue)> {
    let me = principal_href(principal.user_id);
    vec![
        (
            PropName::dav("resourcetype"),
            PropValue::Xml("<D:collection/>".into()),
        ),
        (
            PropName::dav("displayname"),
            PropValue::Text("Oscar".into()),
        ),
        (
            PropName::dav("current-user-principal"),
            PropValue::Hrefs(vec![me.clone()]),
        ),
        (PropName::dav("owner"), PropValue::Hrefs(vec![me])),
        (
            PropName::dav("current-user-privilege-set"),
            PropValue::Xml(privilege_set(false)),
        ),
    ]
}

/// What a client sees about one calendar. Name, colour and the privilege set come from Postgres
/// (`calendar_group_access` / `calendars:manage`); only the change tags come from Radicale.
pub fn calendar_props(
    cal: &AccessibleCalendar,
    user_id: Uuid,
    tags: &CollectionTags,
) -> Vec<(PropName, PropValue)> {
    let me = principal_href(user_id);
    let mut props = vec![
        (
            PropName::dav("resourcetype"),
            PropValue::Xml("<D:collection/><C:calendar/>".into()),
        ),
        (
            PropName::dav("displayname"),
            PropValue::Text(cal.item.name.clone()),
        ),
        (
            PropName::new(NS_APPLE_ICAL, "calendar-color"),
            PropValue::Text(cal.item.color.clone()),
        ),
        (
            PropName::caldav("calendar-description"),
            PropValue::Text(cal.item.description.clone().unwrap_or_default()),
        ),
        (
            PropName::caldav("supported-calendar-component-set"),
            PropValue::Xml("<C:comp name=\"VEVENT\"/>".into()),
        ),
        (
            PropName::caldav("max-resource-size"),
            PropValue::Text(MAX_REQUEST_BODY_BYTES.to_string()),
        ),
        (
            PropName::dav("current-user-privilege-set"),
            PropValue::Xml(privilege_set(cal.item.can_write)),
        ),
        (
            PropName::dav("current-user-principal"),
            PropValue::Hrefs(vec![me.clone()]),
        ),
        (PropName::dav("owner"), PropValue::Hrefs(vec![me])),
        (
            PropName::dav("supported-report-set"),
            PropValue::Xml(supported_reports()),
        ),
    ];
    if let Some(ctag) = &tags.ctag {
        props.push((
            PropName::new(NS_CALSERVER, "getctag"),
            PropValue::Text(ctag.clone()),
        ));
    }
    if let Some(token) = &tags.sync_token {
        props.push((PropName::dav("sync-token"), PropValue::Text(token.clone())));
    }
    props
}

fn wants_tags(request: &PropfindRequest) -> bool {
    match request {
        PropfindRequest::Props(names) => names
            .iter()
            .any(|n| n.is(NS_CALSERVER, "getctag") || n.is(dav_xml::NS_DAV, "sync-token")),
        _ => true,
    }
}

// ---- PUT validation ----

/// Name of a content line, upper-cased.
fn line_name(line: &str) -> String {
    line.split([';', ':'])
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_uppercase()
}

fn line_value(line: &str) -> &str {
    line.split_once(':').map_or("", |(_, v)| v).trim()
}

/// A PUT body must be one VCALENDAR of VEVENTs (plus VTIMEZONEs) that all share one non-empty
/// UID. Tasks, journals and free-busy are refused. Returns the UID.
pub fn validate_put_body(body: &str) -> Result<String, &'static str> {
    let unfolded = unfold(body);
    let mut stack: Vec<String> = Vec::new();
    let mut saw_calendar = false;
    let mut events = 0usize;
    let mut event_has_uid = false;
    let mut uid: Option<String> = None;
    for line in unfolded.lines() {
        let line = line.trim_end_matches('\r');
        if line.trim().is_empty() {
            continue;
        }
        let name = line_name(line);
        match name.as_str() {
            "BEGIN" => {
                let component = line_value(line).to_ascii_uppercase();
                match (stack.len(), component.as_str()) {
                    (0, "VCALENDAR") if !saw_calendar => saw_calendar = true,
                    (0, _) => return Err("body must be a single VCALENDAR"),
                    (1, "VEVENT") => {
                        events += 1;
                        event_has_uid = false;
                    }
                    (1, "VTIMEZONE") => {}
                    (1, "VTODO" | "VJOURNAL") => return Err("only events are supported"),
                    (1, _) => return Err("unsupported calendar component"),
                    // Nothing else nests: a VEVENT hidden inside another would slip past
                    // the single-UID rule.
                    (2, "VALARM") if stack[1] == "VEVENT" => {}
                    (2, "STANDARD" | "DAYLIGHT") if stack[1] == "VTIMEZONE" => {}
                    _ => return Err("unsupported nested component"),
                }
                stack.push(component);
            }
            "END" => {
                let component = line_value(line).to_ascii_uppercase();
                if stack.pop().as_deref() != Some(component.as_str()) {
                    return Err("malformed calendar data");
                }
                if stack.len() == 1 && component == "VEVENT" && !event_has_uid {
                    return Err("every VEVENT needs a UID");
                }
            }
            "UID" if stack.len() == 2 && stack[1] == "VEVENT" => {
                let value = line_value(line);
                if value.is_empty() {
                    return Err("UID must not be empty");
                }
                match &uid {
                    Some(existing) if existing != value => {
                        return Err("all VEVENTs must share one UID")
                    }
                    Some(_) => {}
                    None => uid = Some(value.to_string()),
                }
                event_has_uid = true;
            }
            _ if stack.is_empty() => return Err("data outside VCALENDAR"),
            _ => {}
        }
    }
    if !stack.is_empty() || !saw_calendar {
        return Err("malformed calendar data");
    }
    if events == 0 {
        return Err("no VEVENT in calendar data");
    }
    uid.ok_or("every VEVENT needs a UID")
}

// ---- Handler ----

struct Ctx<'a> {
    state: &'a AppState,
    caldav: &'a CalDavClient,
    principal: &'a DavPrincipal,
}

impl Ctx<'_> {
    fn can_manage(&self) -> bool {
        self.principal.has_permission(PERMISSION_MANAGE)
    }

    /// An internal calendar the user may at least read; 404 otherwise.
    async fn calendar(&self, calendar_id: Uuid) -> DavResult<(AccessibleCalendar, String)> {
        let cal = self
            .state
            .calendar_service
            .get_accessible(calendar_id, self.principal.user_id, self.can_manage())
            .await
            .map_err(fail)?
            .ok_or_else(not_found)?;
        match (&cal.kind, cal.caldav_path.clone()) {
            (CalendarKind::Internal, Some(path)) => Ok((cal, path)),
            _ => Err(not_found()),
        }
    }

    async fn calendars(&self) -> DavResult<Vec<AccessibleCalendar>> {
        Ok(self
            .state
            .calendar_service
            .list_accessible(self.principal.user_id, self.can_manage())
            .await
            .map_err(fail)?
            .into_iter()
            .filter(|c| c.kind == CalendarKind::Internal && c.caldav_path.is_some())
            .collect())
    }

    fn mapper(&self, calendar_id: Uuid, upstream_path: &str) -> HrefMapper {
        HrefMapper {
            public_prefix: collection_href(self.principal.user_id, calendar_id),
            upstream_prefix: upstream_path.to_string(),
            upstream_principal: self.caldav.principal_path(),
            principal_href: principal_href(self.principal.user_id),
        }
    }

    async fn audit(&self, action: &str, cal_id: Uuid, uid: Option<&str>, object: &str) {
        let object_name = dav_xml::decode_object_name(object).unwrap_or_default();
        let result = self
            .state
            .auth_service
            .create_audit_log(
                CreateAuditLog::new(action)
                    .with_user(self.principal.user_id)
                    .with_resource("calendar", cal_id)
                    // Never summary/description/location: audit readers may lack access.
                    .with_details(json!({
                        "uid": uid,
                        "objectName": object_name,
                        "calendarId": cal_id,
                        "appPasswordId": self.principal.app_password_id,
                        "source": "caldav",
                    })),
            )
            .await;
        // The write already happened upstream; failing the response would only make the
        // phone retry it.
        if let Err(e) = result {
            tracing::error!(action, calendar_id = %cal_id, "could not audit CalDAV change: {e}");
        }
    }
}

async fn read_body(body: Body) -> DavResult<Vec<u8>> {
    to_bytes(body, MAX_REQUEST_BODY_BYTES)
        .await
        .map(|b| b.to_vec())
        .map_err(|_| Box::new(status(StatusCode::BAD_REQUEST)))
}

fn header_pairs(headers: &HeaderMap, names: &[HeaderName]) -> Vec<(HeaderName, HeaderValue)> {
    names
        .iter()
        .filter_map(|n| headers.get(n).map(|v| (n.clone(), v.clone())))
        .collect()
}

/// `/.well-known/caldav` (RFC 6764).
pub async fn well_known_caldav() -> Response {
    let mut res = status(StatusCode::MOVED_PERMANENTLY);
    res.headers_mut()
        .insert(header::LOCATION, HeaderValue::from_static("/dav/"));
    res
}

/// Every method on `/dav` and below.
pub async fn dav(State(state): State<Arc<AppState>>, req: Request) -> Response {
    match handle(&state, req).await {
        Ok(res) => res,
        Err(res) => *res,
    }
}

async fn handle(state: &AppState, req: Request) -> DavResult {
    let method = req.method().as_str().to_ascii_uppercase();
    if method == "OPTIONS" {
        let mut res = status(StatusCode::OK);
        res.headers_mut()
            .insert(header::ALLOW, HeaderValue::from_static(ALLOW));
        return Ok(res);
    }
    if matches!(
        method.as_str(),
        "MKCALENDAR" | "MKCOL" | "MOVE" | "COPY" | "LOCK" | "UNLOCK" | "ACL" | "POST"
    ) {
        return Err(forbidden());
    }
    let principal = req
        .extensions()
        .get::<DavPrincipal>()
        .cloned()
        .ok_or_else(|| Box::new(status(StatusCode::UNAUTHORIZED)))?;
    let caldav = state
        .calendar_service
        .caldav_client()
        .ok_or_else(|| Box::new(status(StatusCode::SERVICE_UNAVAILABLE)))?;
    let path = parse_dav_path(req.uri().path()).ok_or_else(not_found)?;
    if path.owner().is_some_and(|u| u != principal.user_id) {
        return Err(not_found());
    }
    let ctx = Ctx {
        state,
        caldav,
        principal: &principal,
    };
    let headers = req.headers().clone();
    let body = req.into_body();

    match method.as_str() {
        "PROPFIND" => propfind(&ctx, &path, &headers, read_body(body).await?).await,
        "REPORT" => report(&ctx, &path, &headers, read_body(body).await?).await,
        "GET" | "HEAD" => get(&ctx, &path, method == "HEAD").await,
        "PUT" => put(&ctx, &path, &headers, body).await,
        "DELETE" => delete(&ctx, &path, &headers).await,
        "PROPPATCH" => proppatch(&ctx, &path, read_body(body).await?).await,
        _ => Err(Box::new(method_not_allowed())),
    }
}

async fn propfind(ctx: &Ctx<'_>, path: &DavPath, headers: &HeaderMap, body: Vec<u8>) -> DavResult {
    let request =
        dav_xml::parse_propfind(&body).map_err(|_| Box::new(status(StatusCode::BAD_REQUEST)))?;
    // RFC 4918: a missing Depth means infinity.
    let depth = headers
        .get(&DEPTH)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("infinity")
        .trim()
        .to_ascii_lowercase();
    let user_id = ctx.principal.user_id;

    match path {
        DavPath::Root => Ok(multistatus(&[ResourceProps::select(
            "/dav/".into(),
            principal_props(ctx.principal, false),
            &request,
        )])),
        DavPath::Principal(_) => Ok(multistatus(&[ResourceProps::select(
            principal_href(user_id),
            principal_props(ctx.principal, true),
            &request,
        )])),
        DavPath::Home(_) => {
            let mut out = vec![ResourceProps::select(
                home_href(user_id),
                home_props(ctx.principal),
                &request,
            )];
            match depth.as_str() {
                "0" => {}
                "1" => {
                    let calendars = ctx.calendars().await?;
                    let tags = if wants_tags(&request) && !calendars.is_empty() {
                        ctx.caldav.propfind_collections().await.map_err(fail)?
                    } else {
                        Default::default()
                    };
                    for cal in &calendars {
                        let cal_tags = cal
                            .caldav_path
                            .as_deref()
                            .and_then(|p| tags.get(p))
                            .cloned()
                            .unwrap_or_default();
                        out.push(ResourceProps::select(
                            collection_href(user_id, cal.item.id),
                            calendar_props(cal, user_id, &cal_tags),
                            &request,
                        ));
                    }
                }
                _ => return Err(forbidden()),
            }
            Ok(multistatus(&out))
        }
        DavPath::Collection(_, cal_id) => {
            let (cal, upstream) = ctx.calendar(*cal_id).await?;
            match depth.as_str() {
                "0" => {
                    let tags = if wants_tags(&request) {
                        ctx.caldav
                            .propfind_collections()
                            .await
                            .map_err(fail)?
                            .remove(&upstream)
                            .unwrap_or_default()
                    } else {
                        CollectionTags::default()
                    };
                    Ok(multistatus(&[ResourceProps::select(
                        collection_href(user_id, *cal_id),
                        calendar_props(&cal, user_id, &tags),
                        &request,
                    )]))
                }
                "1" => {
                    let res = forward_xml(ctx, "PROPFIND", &upstream, "1", body).await?;
                    if res.status != StatusCode::MULTI_STATUS {
                        return Ok(status(res.status));
                    }
                    // Change tags of the collection itself, as Radicale reported them.
                    let parsed = dav_xml::parse_multistatus(&res.body)
                        .map_err(|e| fail(AppError::CalDav(format!("PROPFIND {upstream}: {e}"))))?;
                    let tags = parsed
                        .iter()
                        .find(|r| dav_xml::href_path(&r.href) == upstream)
                        .map(|r| CollectionTags {
                            ctag: r
                                .props
                                .get(&PropName::new(NS_CALSERVER, "getctag"))
                                .cloned(),
                            sync_token: r.props.get(&PropName::dav("sync-token")).cloned(),
                        })
                        .unwrap_or_default();
                    let own = ResourceProps::select(
                        collection_href(user_id, *cal_id),
                        calendar_props(&cal, user_id, &tags),
                        &request,
                    );
                    let mapper = ctx.mapper(*cal_id, &upstream);
                    let rewritten = dav_xml::rewrite_multistatus(&res.body, &mapper, Some(&own))
                        .map_err(|e| fail(AppError::CalDav(format!("PROPFIND {upstream}: {e}"))))?;
                    Ok(xml(StatusCode::MULTI_STATUS, rewritten))
                }
                _ => Err(forbidden()),
            }
        }
        DavPath::Object(_, cal_id, object) => {
            let (_, upstream) = ctx.calendar(*cal_id).await?;
            let target = format!("{upstream}{object}");
            let res = forward_xml(ctx, "PROPFIND", &target, "0", body).await?;
            relay_multistatus(ctx, *cal_id, &upstream, res)
        }
    }
}

async fn forward_xml(
    ctx: &Ctx<'_>,
    method: &str,
    path: &str,
    depth: &str,
    body: Vec<u8>,
) -> DavResult<crate::services::caldav::Forwarded> {
    let method = Method::from_bytes(method.as_bytes())
        .map_err(|_| Box::new(status(StatusCode::INTERNAL_SERVER_ERROR)))?;
    let depth =
        HeaderValue::from_str(depth).map_err(|_| Box::new(status(StatusCode::BAD_REQUEST)))?;
    ctx.caldav
        .forward(
            method,
            path,
            &[
                (
                    header::CONTENT_TYPE,
                    HeaderValue::from_static(XML_CONTENT_TYPE),
                ),
                (DEPTH, depth),
            ],
            Some(body),
        )
        .await
        .map_err(fail)
}

/// A forwarded multistatus with hrefs mapped back; other answers keep only their status (error
/// bodies could name upstream paths).
fn relay_multistatus(
    ctx: &Ctx<'_>,
    cal_id: Uuid,
    upstream: &str,
    res: crate::services::caldav::Forwarded,
) -> DavResult {
    if res.status != StatusCode::MULTI_STATUS {
        return Ok(status(res.status));
    }
    let mapper = ctx.mapper(cal_id, upstream);
    let rewritten = dav_xml::rewrite_multistatus(&res.body, &mapper, None)
        .map_err(|e| fail(AppError::CalDav(format!("multistatus {upstream}: {e}"))))?;
    Ok(xml(StatusCode::MULTI_STATUS, rewritten))
}

async fn report(ctx: &Ctx<'_>, path: &DavPath, headers: &HeaderMap, body: Vec<u8>) -> DavResult {
    let unsupported = || {
        xml(
            StatusCode::FORBIDDEN,
            dav_xml::render_error(&PropName::dav("supported-report")),
        )
    };
    let DavPath::Collection(_, cal_id) = path else {
        return Err(Box::new(unsupported()));
    };
    let name =
        dav_xml::report_name(&body).map_err(|_| Box::new(status(StatusCode::BAD_REQUEST)))?;
    let is_multiget = name.is(NS_CALDAV, "calendar-multiget");
    if !(is_multiget
        || name.is(NS_CALDAV, "calendar-query")
        || name.is(dav_xml::NS_DAV, "sync-collection"))
    {
        return Err(Box::new(unsupported()));
    }
    let (_, upstream) = ctx.calendar(*cal_id).await?;
    let mapper = ctx.mapper(*cal_id, &upstream);
    let (body, kept) = dav_xml::rewrite_request_hrefs(&body, &mapper)
        .map_err(|_| Box::new(status(StatusCode::BAD_REQUEST)))?;
    if is_multiget && kept == 0 {
        return Ok(multistatus(&[]));
    }
    let depth = headers
        .get(&DEPTH)
        .and_then(|v| v.to_str().ok())
        .filter(|d| matches!(*d, "0" | "1"))
        .unwrap_or(if is_multiget { "0" } else { "1" })
        .to_string();
    let res = forward_xml(ctx, "REPORT", &upstream, &depth, body).await?;
    relay_multistatus(ctx, *cal_id, &upstream, res)
}

/// Copy the headers a client needs from an upstream object answer.
fn relay_object(res: crate::services::caldav::Forwarded, head: bool) -> Response {
    let mut out = status(res.status);
    for name in [header::ETAG, header::CONTENT_TYPE, header::LAST_MODIFIED] {
        if let Some(v) = res.headers.get(&name) {
            out.headers_mut().insert(name, v.clone());
        }
    }
    if res.status.is_success() && !head {
        *out.body_mut() = Body::from(res.body);
    }
    out
}

async fn get(ctx: &Ctx<'_>, path: &DavPath, head: bool) -> DavResult {
    let (cal_id, object) = match path {
        DavPath::Collection(_, c) => (*c, None),
        DavPath::Object(_, c, o) => (*c, Some(o.as_str())),
        _ => return Err(Box::new(method_not_allowed())),
    };
    let (_, upstream) = ctx.calendar(cal_id).await?;
    let target = format!("{upstream}{}", object.unwrap_or(""));
    let method = if head { Method::HEAD } else { Method::GET };
    let res = ctx
        .caldav
        .forward(method, &target, &[], None)
        .await
        .map_err(fail)?;
    Ok(relay_object(res, head))
}

async fn put(ctx: &Ctx<'_>, path: &DavPath, headers: &HeaderMap, body: Body) -> DavResult {
    let DavPath::Object(_, cal_id, object) = path else {
        return Err(Box::new(method_not_allowed()));
    };
    let (cal, upstream) = ctx.calendar(*cal_id).await?;
    if !cal.item.can_write {
        return Err(forbidden());
    }
    let is_calendar = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|ct| ct.trim().to_ascii_lowercase().starts_with("text/calendar"));
    if !is_calendar {
        return Err(Box::new(status(StatusCode::UNSUPPORTED_MEDIA_TYPE)));
    }
    let body = read_body(body).await?;
    let text = String::from_utf8(body).map_err(|_| Box::new(status(StatusCode::BAD_REQUEST)))?;
    let uid = validate_put_body(&text).map_err(|reason| {
        tracing::debug!(calendar_id = %cal_id, "refused CalDAV PUT: {reason}");
        Box::new(status(StatusCode::BAD_REQUEST))
    })?;

    let mut forwarded = header_pairs(headers, &[IF_MATCH, IF_NONE_MATCH]);
    forwarded.push((
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/calendar; charset=utf-8"),
    ));
    let target = format!("{upstream}{object}");
    let res = ctx
        .caldav
        .forward(Method::PUT, &target, &forwarded, Some(text.into_bytes()))
        .await
        .map_err(fail)?;
    if res.status.is_success() {
        let action = if res.status == StatusCode::CREATED {
            "caldav_event_created"
        } else {
            "caldav_event_updated"
        };
        ctx.audit(action, *cal_id, Some(&uid), object).await;
    }
    Ok(relay_object(res, true))
}

async fn delete(ctx: &Ctx<'_>, path: &DavPath, headers: &HeaderMap) -> DavResult {
    let DavPath::Object(_, cal_id, object) = path else {
        // Collections (and everything above) are managed in Oscar.
        return Err(forbidden());
    };
    let (cal, upstream) = ctx.calendar(*cal_id).await?;
    if !cal.item.can_write {
        return Err(forbidden());
    }
    let target = format!("{upstream}{object}");
    // The UID is only for the audit log; a missing object is the client's 404.
    let existing = ctx
        .caldav
        .forward(Method::GET, &target, &[], None)
        .await
        .map_err(fail)?;
    if existing.status == StatusCode::NOT_FOUND {
        return Err(not_found());
    }
    let uid = String::from_utf8(existing.body)
        .ok()
        .and_then(|ics| validate_put_body(&ics).ok());
    let res = ctx
        .caldav
        .forward(
            Method::DELETE,
            &target,
            &header_pairs(headers, &[IF_MATCH]),
            None,
        )
        .await
        .map_err(fail)?;
    if res.status.is_success() {
        ctx.audit("caldav_event_deleted", *cal_id, uid.as_deref(), object)
            .await;
    }
    Ok(relay_object(res, true))
}

async fn proppatch(ctx: &Ctx<'_>, path: &DavPath, body: Vec<u8>) -> DavResult {
    let DavPath::Collection(_, cal_id) = path else {
        return Err(forbidden());
    };
    ctx.calendar(*cal_id).await?;
    let names =
        dav_xml::parse_proppatch(&body).map_err(|_| Box::new(status(StatusCode::BAD_REQUEST)))?;
    Ok(xml(
        StatusCode::MULTI_STATUS,
        dav_xml::render_proppatch_forbidden(
            &collection_href(ctx.principal.user_id, *cal_id),
            &names,
        ),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::calendars::{CalendarAccess, CalendarListItem};
    use chrono::Utc;

    const U: &str = "11111111-1111-4111-8111-111111111111";
    const C: &str = "22222222-2222-4222-8222-222222222222";

    fn uid(s: &str) -> Uuid {
        Uuid::parse_str(s).unwrap()
    }

    #[test]
    fn parses_dav_paths() {
        assert_eq!(parse_dav_path("/dav"), Some(DavPath::Root));
        assert_eq!(parse_dav_path("/dav/"), Some(DavPath::Root));
        assert_eq!(
            parse_dav_path(&format!("/dav/principals/{U}/")),
            Some(DavPath::Principal(uid(U)))
        );
        assert_eq!(
            parse_dav_path(&format!("/dav/calendars/{U}")),
            Some(DavPath::Home(uid(U)))
        );
        assert_eq!(
            parse_dav_path(&format!("/dav/calendars/{U}/{C}/")),
            Some(DavPath::Collection(uid(U), uid(C)))
        );
        assert_eq!(
            parse_dav_path(&format!("/dav/calendars/{U}/{C}/abc%40phone.ics")),
            Some(DavPath::Object(uid(U), uid(C), "abc%40phone.ics".into()))
        );
    }

    #[test]
    fn rejects_traversal_and_malformed_dav_paths() {
        for bad in [
            "/davx".to_string(),
            "/dav/principals/".to_string(),
            "/dav/principals/not-a-uuid/".to_string(),
            format!("/dav/calendars/{U}/{C}/.."),
            format!("/dav/calendars/{U}/{C}/%2e%2e"),
            format!("/dav/calendars/{U}/{C}/a%2Fb.ics"),
            format!("/dav/calendars/{U}/{C}/.hidden"),
            format!("/dav/calendars/{U}/{C}/x%01.ics"),
            format!("/dav/calendars/{U}/{C}/{}", "a".repeat(256)),
            format!("/dav/calendars/{U}/{C}/a.ics/"),
            format!("/dav/calendars/{U}/{C}/sub/a.ics"),
            format!("/dav/calendars/{U}//{C}/"),
            format!("/dav/calendars/{U}/..%2F{C}/"),
        ] {
            assert_eq!(parse_dav_path(&bad), None, "{bad} accepted");
        }
    }

    fn cal(can_write: bool) -> AccessibleCalendar {
        AccessibleCalendar {
            item: CalendarListItem {
                id: uid(C),
                name: "Wache <B>".into(),
                description: None,
                color: "#3b82f6".into(),
                icon: "calendar".into(),
                kind: CalendarKind::Internal,
                access: if can_write {
                    CalendarAccess::Write
                } else {
                    CalendarAccess::Read
                },
                can_write,
                created_at: Utc::now(),
                updated_at: Utc::now(),
            },
            kind: CalendarKind::Internal,
            caldav_path: Some(format!("/oscar/{C}/")),
        }
    }

    fn render(can_write: bool) -> String {
        let tags = CollectionTags {
            ctag: Some("\"42\"".into()),
            sync_token: None,
        };
        let request = PropfindRequest::Props(vec![
            PropName::dav("displayname"),
            PropName::dav("current-user-privilege-set"),
            PropName::new(NS_CALSERVER, "getctag"),
            PropName::dav("sync-token"),
            PropName::new("urn:example", "unknown"),
        ]);
        dav_xml::render_multistatus(&[ResourceProps::select(
            collection_href(uid(U), uid(C)),
            calendar_props(&cal(can_write), uid(U), &tags),
            &request,
        )])
    }

    #[test]
    fn propfind_privileges_follow_calendar_access() {
        let read = render(false);
        assert!(read.contains("<D:privilege><D:read/></D:privilege>"));
        assert!(!read.contains("write-content"));
        assert!(!read.contains("<D:bind/>"));
        assert!(read.contains("<D:displayname>Wache &lt;B&gt;</D:displayname>"));
        assert!(read.contains("<CS:getctag>&quot;42&quot;</CS:getctag>"));
        // Unknown properties (and a sync-token Radicale did not report) are 404s.
        assert!(read.contains("<X:unknown xmlns:X=\"urn:example\"/>"));
        assert!(read.contains("<D:sync-token/>"));
        assert!(read.contains("404 Not Found"));

        let write = render(true);
        for p in ["read", "write-content", "bind", "unbind"] {
            assert!(
                write.contains(&format!("<D:privilege><D:{p}/></D:privilege>")),
                "{p}"
            );
        }
        assert!(!write.contains("write-properties"));
    }

    const EVENT: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTIMEZONE\r\nTZID:Europe/Luxembourg\r\nBEGIN:STANDARD\r\nDTSTART:19701025T030000\r\nEND:STANDARD\r\nEND:VTIMEZONE\r\nBEGIN:VEVENT\r\nUID:abc@phone\r\nDTSTART:20261101T100000Z\r\nSUMMARY:Test\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-PT10M\r\nEND:VALARM\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

    #[test]
    fn put_accepts_events_with_one_uid() {
        assert_eq!(validate_put_body(EVENT).unwrap(), "abc@phone");
        let with_override = EVENT.replace(
            "END:VCALENDAR",
            "BEGIN:VEVENT\r\nUID:abc@phone\r\nRECURRENCE-ID:20261108T100000Z\r\nDTSTART:20261108T110000Z\r\nEND:VEVENT\r\nEND:VCALENDAR",
        );
        assert_eq!(validate_put_body(&with_override).unwrap(), "abc@phone");
    }

    #[test]
    fn put_rejects_tasks_mixed_uids_and_garbage() {
        let todo = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:t1\r\nSUMMARY:Task\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";
        assert!(validate_put_body(todo).is_err());
        let mixed = EVENT.replace(
            "END:VCALENDAR",
            "BEGIN:VEVENT\r\nUID:other\r\nDTSTART:20261108T110000Z\r\nEND:VEVENT\r\nEND:VCALENDAR",
        );
        assert!(validate_put_body(&mixed).is_err());
        let no_uid = EVENT.replace("UID:abc@phone\r\n", "");
        assert!(validate_put_body(&no_uid).is_err());
        let empty_uid = EVENT.replace("UID:abc@phone", "UID:");
        assert!(validate_put_body(&empty_uid).is_err());
        assert!(validate_put_body("hello world").is_err());
        assert!(validate_put_body("BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n").is_err());
        assert!(validate_put_body(&EVENT.replace("END:VCALENDAR\r\n", "")).is_err());
        let two_calendars = format!("{EVENT}{EVENT}");
        assert!(validate_put_body(&two_calendars).is_err());
        let nested = EVENT.replace(
            "BEGIN:VALARM",
            "BEGIN:VEVENT\r\nUID:hidden\r\nEND:VEVENT\r\nBEGIN:VALARM",
        );
        assert!(validate_put_body(&nested).is_err());
        let nested_todo = EVENT.replace("BEGIN:VALARM", "BEGIN:VTODO\r\nEND:VTODO\r\nBEGIN:VALARM");
        assert!(validate_put_body(&nested_todo).is_err());
    }

    #[tokio::test]
    async fn oversized_bodies_are_refused() {
        let big = vec![b'x'; MAX_REQUEST_BODY_BYTES + 1];
        let res = read_body(Body::from(big)).await.unwrap_err();
        assert_eq!(res.status(), StatusCode::BAD_REQUEST);
        let ok = read_body(Body::from(vec![b'x'; 10])).await.unwrap();
        assert_eq!(ok.len(), 10);
    }
}
