//! WebDAV / CalDAV XML for the CalDAV proxy (`handlers/dav.rs`).
//!
//! - Parses the request bodies the proxy inspects (PROPFIND, PROPPATCH, the root of a REPORT).
//! - Renders the multistatus responses Oscar builds itself (principal, calendar home, the
//!   calendar collections — everything whose properties come from Postgres).
//! - Rewrites hrefs in bodies that are forwarded to Radicale and back. Public hrefs live below
//!   `/dav/calendars/<user>/<calendar>/`, upstream ones below the calendar's CalDAV path
//!   (`/<svc>/<calendar>/`). Anything that does not map into the one calendar of the request is
//!   dropped: a multiget href pointing at another calendar never reaches Radicale, and an upstream
//!   response for anything outside the calendar never reaches the client.
//!
//! Upstream bodies are copied event by event, so prefixes and namespace declarations stay
//! valid; only `DAV:href` text changes.

use std::borrow::Cow;
use std::collections::HashMap;

use percent_encoding::percent_decode_str;
use quick_xml::events::{BytesText, Event};
use quick_xml::name::{Namespace, ResolveResult};
use quick_xml::reader::NsReader;
use quick_xml::Writer;

pub const NS_DAV: &str = "DAV:";
pub const NS_CALDAV: &str = "urn:ietf:params:xml:ns:caldav";
pub const NS_CALSERVER: &str = "http://calendarserver.org/ns/";
pub const NS_APPLE_ICAL: &str = "http://apple.com/ns/ical/";

/// Prefixes Oscar's own responses declare on every `<D:response>`.
const KNOWN_PREFIXES: &[(&str, &str)] = &[
    (NS_DAV, "D"),
    (NS_CALDAV, "C"),
    (NS_CALSERVER, "CS"),
    (NS_APPLE_ICAL, "I"),
];

/// Longest object name accepted in a path or href (bytes, after decoding).
pub const MAX_OBJECT_NAME_BYTES: usize = 255;

pub type XmlResult<T> = Result<T, String>;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PropName {
    pub ns: String,
    pub local: String,
}

impl PropName {
    pub fn new(ns: &str, local: &str) -> Self {
        Self {
            ns: ns.to_string(),
            local: local.to_string(),
        }
    }

    pub fn dav(local: &str) -> Self {
        Self::new(NS_DAV, local)
    }

    pub fn caldav(local: &str) -> Self {
        Self::new(NS_CALDAV, local)
    }

    pub fn is(&self, ns: &str, local: &str) -> bool {
        self.ns == ns && self.local == local
    }
}

/// What a PROPFIND asks for. An empty body means `allprop` (RFC 4918 §9.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PropfindRequest {
    AllProp,
    PropName,
    Props(Vec<PropName>),
}

/// A property value in a response Oscar renders itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PropValue {
    /// Escaped as character data.
    Text(String),
    /// One `<D:href>` per entry.
    Hrefs(Vec<String>),
    /// Trusted inner XML using the `D:` / `C:` / `CS:` / `I:` prefixes.
    Xml(String),
}

/// One `<D:response>`: found properties in a 200 propstat, missing ones in a 404 propstat.
#[derive(Debug, Clone, Default)]
pub struct ResourceProps {
    pub href: String,
    pub found: Vec<(PropName, PropValue)>,
    pub missing: Vec<PropName>,
}

impl ResourceProps {
    /// Pick the requested properties out of everything the resource offers.
    pub fn select(
        href: String,
        available: Vec<(PropName, PropValue)>,
        request: &PropfindRequest,
    ) -> Self {
        match request {
            PropfindRequest::AllProp => Self {
                href,
                found: available,
                missing: Vec::new(),
            },
            PropfindRequest::PropName => Self {
                href,
                found: available
                    .into_iter()
                    .map(|(name, _)| (name, PropValue::Xml(String::new())))
                    .collect(),
                missing: Vec::new(),
            },
            PropfindRequest::Props(wanted) => {
                let mut found = Vec::new();
                let mut missing = Vec::new();
                for name in wanted {
                    match available.iter().find(|(n, _)| n == name) {
                        Some((n, v)) => found.push((n.clone(), v.clone())),
                        None => missing.push(name.clone()),
                    }
                }
                Self {
                    href,
                    found,
                    missing,
                }
            }
        }
    }
}

// ---- Parsing ----

fn is_dav(ns: &ResolveResult<'_>) -> bool {
    matches!(ns, ResolveResult::Bound(Namespace("DAV:")))
}

fn ns_string(ns: &ResolveResult<'_>) -> String {
    match ns {
        ResolveResult::Bound(Namespace(n)) => n.to_string(),
        _ => String::new(),
    }
}

fn utf8(body: &[u8]) -> XmlResult<&str> {
    std::str::from_utf8(body).map_err(|_| "body is not UTF-8".to_string())
}

/// Text of a `&name;` / `&#…;` reference inside character data.
fn resolve_reference(name: &str) -> Option<Cow<'static, str>> {
    if let Some(num) = name.strip_prefix('#') {
        let code = match num.strip_prefix('x') {
            Some(hex) => u32::from_str_radix(hex, 16).ok()?,
            None => num.parse().ok()?,
        };
        return char::from_u32(code).map(|c| Cow::Owned(c.to_string()));
    }
    let s = match name {
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" => "'",
        _ => return None,
    };
    Some(Cow::Borrowed(s))
}

/// Append character data of a Text / CData / GeneralRef event to `out`.
fn push_text(event: &Event<'_>, out: &mut String) -> XmlResult<()> {
    match event {
        Event::Text(t) => out.push_str(&t.xml10_content()),
        Event::CData(c) => out.push_str(&c.xml10_content()),
        Event::GeneralRef(r) => {
            let name = r.xml10_content();
            let resolved =
                resolve_reference(&name).ok_or_else(|| format!("unknown entity &{name};"))?;
            out.push_str(&resolved);
        }
        _ => {}
    }
    Ok(())
}

fn reader(body: &str) -> NsReader<&[u8]> {
    let mut r = NsReader::from_reader(body.as_bytes());
    r.config_mut().trim_text(false);
    r
}

/// Parse a PROPFIND body.
pub fn parse_propfind(body: &[u8]) -> XmlResult<PropfindRequest> {
    let text = utf8(body)?;
    if text.trim().is_empty() {
        return Ok(PropfindRequest::AllProp);
    }
    let mut r = reader(text);
    let mut depth = 0usize;
    let mut saw_root = false;
    let mut in_prop = false;
    let mut kind: Option<PropfindRequest> = None;
    let mut props = Vec::new();
    loop {
        let (ns, ev) = r.read_resolved_event().map_err(|e| e.to_string())?;
        match ev {
            Event::Start(ref e) | Event::Empty(ref e) => {
                let local = e.local_name().as_ref().to_string();
                let empty = matches!(ev, Event::Empty(_));
                match depth {
                    0 => {
                        if !(is_dav(&ns) && local == "propfind") {
                            return Err("expected DAV:propfind".into());
                        }
                        saw_root = true;
                    }
                    1 if is_dav(&ns) => match local.as_str() {
                        "allprop" => kind = Some(PropfindRequest::AllProp),
                        "propname" => kind = Some(PropfindRequest::PropName),
                        "prop" => in_prop = !empty,
                        _ => {}
                    },
                    2 if in_prop => props.push(PropName {
                        ns: ns_string(&ns),
                        local,
                    }),
                    _ => {}
                }
                if !empty {
                    depth += 1;
                }
            }
            Event::End(_) => {
                depth = depth.saturating_sub(1);
                if depth == 1 {
                    in_prop = false;
                }
            }
            // A DTD could make Radicale read the document differently than we do (default
            // attributes, entities); Oscar alone decides which hrefs leave.
            Event::DocType(_) => return Err("DTDs are not accepted".into()),
            Event::Eof => break,
            _ => {}
        }
    }
    if !saw_root {
        return Err("expected DAV:propfind".into());
    }
    Ok(match kind {
        Some(k) => k,
        None => PropfindRequest::Props(props),
    })
}

/// Property names a PROPPATCH tries to set or remove.
pub fn parse_proppatch(body: &[u8]) -> XmlResult<Vec<PropName>> {
    let text = utf8(body)?;
    let mut r = reader(text);
    // Element stack as (is DAV:, local name).
    let mut stack: Vec<(bool, String)> = Vec::new();
    let mut names = Vec::new();
    loop {
        let (ns, ev) = r.read_resolved_event().map_err(|e| e.to_string())?;
        match ev {
            Event::Start(ref e) | Event::Empty(ref e) => {
                let local = e.local_name().as_ref().to_string();
                if stack.is_empty() && !(is_dav(&ns) && local == "propertyupdate") {
                    return Err("expected DAV:propertyupdate".into());
                }
                // propertyupdate > set|remove > prop > <name>
                if stack.len() == 3 && stack[2] == (true, "prop".to_string()) {
                    names.push(PropName {
                        ns: ns_string(&ns),
                        local: local.clone(),
                    });
                }
                if matches!(ev, Event::Start(_)) {
                    stack.push((is_dav(&ns), local));
                }
            }
            Event::End(_) => {
                stack.pop();
            }
            // A DTD could make Radicale read the document differently than we do (default
            // attributes, entities); Oscar alone decides which hrefs leave.
            Event::DocType(_) => return Err("DTDs are not accepted".into()),
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(names)
}

/// Name of the root element of a REPORT body.
pub fn report_name(body: &[u8]) -> XmlResult<PropName> {
    let text = utf8(body)?;
    let mut r = reader(text);
    loop {
        let (ns, ev) = r.read_resolved_event().map_err(|e| e.to_string())?;
        match ev {
            Event::Start(ref e) | Event::Empty(ref e) => {
                return Ok(PropName {
                    ns: ns_string(&ns),
                    local: e.local_name().as_ref().to_string(),
                })
            }
            // A DTD could make Radicale read the document differently than we do (default
            // attributes, entities); Oscar alone decides which hrefs leave.
            Event::DocType(_) => return Err("DTDs are not accepted".into()),
            Event::Eof => return Err("empty REPORT body".into()),
            _ => {}
        }
    }
}

/// One `<D:response>` of an upstream multistatus: its href and the text of every property
/// reported with a 2xx status.
#[derive(Debug, Clone, Default)]
pub struct ParsedResponse {
    pub href: String,
    pub props: HashMap<PropName, String>,
}

/// Parse an upstream multistatus (used for getctag / sync-token and to locate objects).
pub fn parse_multistatus(body: &[u8]) -> XmlResult<Vec<ParsedResponse>> {
    let text = utf8(body)?;
    let mut r = reader(text);
    let mut out = Vec::new();
    // Path of DAV: element names (non-DAV elements recorded as "").
    let mut stack: Vec<String> = Vec::new();
    let mut current: Option<ParsedResponse> = None;
    let mut href_text = String::new();
    let mut propstat_props: Vec<(PropName, String)> = Vec::new();
    let mut propstat_status = String::new();
    let mut prop_capture: Option<(PropName, String, usize)> = None;
    let mut status_text = String::new();
    loop {
        let (ns, ev) = r.read_resolved_event().map_err(|e| e.to_string())?;
        let dav = is_dav(&ns);
        match &ev {
            Event::Start(e) | Event::Empty(e) => {
                let local = e.local_name().as_ref().to_string();
                let empty = matches!(ev, Event::Empty(_));
                let parent = stack.last().map(String::as_str);
                if dav && local == "response" {
                    current = Some(ParsedResponse::default());
                } else if dav && local == "href" && parent == Some("response") {
                    href_text.clear();
                } else if dav && local == "propstat" {
                    propstat_props.clear();
                    propstat_status.clear();
                } else if dav && local == "status" {
                    status_text.clear();
                } else if parent == Some("prop") && prop_capture.is_none() {
                    let name = PropName {
                        ns: ns_string(&ns),
                        local: local.clone(),
                    };
                    if empty {
                        propstat_props.push((name, String::new()));
                    } else {
                        prop_capture = Some((name, String::new(), stack.len()));
                    }
                }
                if !empty {
                    stack.push(if dav { local } else { String::new() });
                }
            }
            Event::Text(_) | Event::CData(_) | Event::GeneralRef(_) => {
                if let Some((_, buf, _)) = prop_capture.as_mut() {
                    push_text(&ev, buf)?;
                } else {
                    match stack.last().map(String::as_str) {
                        Some("href") => push_text(&ev, &mut href_text)?,
                        Some("status") => push_text(&ev, &mut status_text)?,
                        _ => {}
                    }
                }
            }
            Event::End(_) => {
                let closed = stack.pop().unwrap_or_default();
                if let Some((_, _, at)) = &prop_capture {
                    if stack.len() == *at {
                        if let Some((name, value, _)) = prop_capture.take() {
                            propstat_props.push((name, value));
                        }
                    }
                    continue;
                }
                let parent = stack.last().map(String::as_str);
                match (closed.as_str(), parent) {
                    ("href", Some("response")) => {
                        if let Some(c) = current.as_mut() {
                            c.href = href_text.trim().to_string();
                        }
                    }
                    ("status", Some("propstat")) => propstat_status = status_text.clone(),
                    ("propstat", _) => {
                        if status_is_success(&propstat_status) {
                            if let Some(c) = current.as_mut() {
                                c.props.extend(propstat_props.drain(..));
                            }
                        }
                    }
                    ("response", _) => {
                        if let Some(c) = current.take() {
                            out.push(c);
                        }
                    }
                    _ => {}
                }
            }
            // A DTD could make Radicale read the document differently than we do (default
            // attributes, entities); Oscar alone decides which hrefs leave.
            Event::DocType(_) => return Err("DTDs are not accepted".into()),
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(out)
}

fn status_is_success(status: &str) -> bool {
    status
        .split_whitespace()
        .nth(1)
        .is_some_and(|code| code.starts_with('2'))
}

// ---- Rendering ----

pub fn escape(s: &str) -> Cow<'_, str> {
    quick_xml::escape::escape(s)
}

fn qualified(name: &PropName) -> (String, Option<String>) {
    match KNOWN_PREFIXES.iter().find(|(ns, _)| *ns == name.ns) {
        Some((_, prefix)) => (format!("{prefix}:{}", name.local), None),
        None if name.ns.is_empty() => (name.local.clone(), Some(" xmlns=\"\"".to_string())),
        None => (
            format!("X:{}", name.local),
            Some(format!(" xmlns:X=\"{}\"", escape(&name.ns))),
        ),
    }
}

fn render_prop(out: &mut String, name: &PropName, value: Option<&PropValue>) {
    let (tag, decl) = qualified(name);
    let decl = decl.unwrap_or_default();
    let inner = match value {
        None => String::new(),
        Some(PropValue::Text(t)) => escape(t).into_owned(),
        Some(PropValue::Hrefs(hrefs)) => hrefs
            .iter()
            .map(|h| format!("<D:href>{}</D:href>", escape(h)))
            .collect(),
        Some(PropValue::Xml(x)) => x.clone(),
    };
    if inner.is_empty() {
        out.push_str(&format!("<{tag}{decl}/>"));
    } else {
        out.push_str(&format!("<{tag}{decl}>{inner}</{tag}>"));
    }
}

fn namespace_decls() -> String {
    KNOWN_PREFIXES
        .iter()
        .map(|(ns, prefix)| format!(" xmlns:{prefix}=\"{ns}\""))
        .collect()
}

/// A self-contained `<D:response>` (declares its own namespaces, so it can be spliced into an
/// upstream multistatus that uses other prefixes).
pub fn render_response(resource: &ResourceProps) -> String {
    let mut out = format!(
        "<D:response{}><D:href>{}</D:href>",
        namespace_decls(),
        escape(&resource.href)
    );
    if !resource.found.is_empty() {
        out.push_str("<D:propstat><D:prop>");
        for (name, value) in &resource.found {
            render_prop(&mut out, name, Some(value));
        }
        out.push_str("</D:prop><D:status>HTTP/1.1 200 OK</D:status></D:propstat>");
    }
    if !resource.missing.is_empty() {
        out.push_str("<D:propstat><D:prop>");
        for name in &resource.missing {
            render_prop(&mut out, name, None);
        }
        out.push_str("</D:prop><D:status>HTTP/1.1 404 Not Found</D:status></D:propstat>");
    }
    out.push_str("</D:response>");
    out
}

pub fn render_multistatus(resources: &[ResourceProps]) -> String {
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<D:multistatus{}>",
        namespace_decls()
    );
    for r in resources {
        out.push_str(&render_response(r));
    }
    out.push_str("</D:multistatus>");
    out
}

/// PROPPATCH answer refusing every property (calendar admin stays in Oscar). iOS reverts a
/// local colour or name change when it sees the 403.
pub fn render_proppatch_forbidden(href: &str, names: &[PropName]) -> String {
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<D:multistatus{}><D:response><D:href>{}</D:href><D:propstat><D:prop>",
        namespace_decls(),
        escape(href)
    );
    for name in names {
        render_prop(&mut out, name, None);
    }
    out.push_str(
        "</D:prop><D:status>HTTP/1.1 403 Forbidden</D:status></D:propstat></D:response></D:multistatus>",
    );
    out
}

/// `<D:error>` body for a refused precondition (e.g. `supported-report`).
pub fn render_error(name: &PropName) -> String {
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<D:error{}>",
        namespace_decls()
    );
    render_prop(&mut out, name, None);
    out.push_str("</D:error>");
    out
}

// ---- Href mapping ----

/// Object names as they appear in a path or href (percent-encoded, one segment). Decoded once;
/// anything that could address another collection or a hidden file is refused.
pub fn decode_object_name(raw: &str) -> Option<String> {
    if raw.is_empty() || raw.contains('/') {
        return None;
    }
    let decoded = percent_decode_str(raw).decode_utf8().ok()?.into_owned();
    if decoded.is_empty()
        || decoded.len() > MAX_OBJECT_NAME_BYTES
        || decoded.contains('/')
        || decoded.contains('\\')
        || decoded.contains("..")
        || decoded.starts_with('.')
        || decoded.chars().any(char::is_control)
    {
        return None;
    }
    Some(decoded)
}

/// Path part of an href, which may be an absolute URL.
pub fn href_path(href: &str) -> &str {
    let href = href.trim();
    for scheme in ["https://", "http://"] {
        if let Some(rest) = href.strip_prefix(scheme) {
            return match rest.find('/') {
                Some(i) => &rest[i..],
                None => "/",
            };
        }
    }
    href
}

/// Maps hrefs of one calendar between the public `/dav/calendars/U/C/` space and the
/// upstream collection path.
#[derive(Debug, Clone)]
pub struct HrefMapper {
    /// `/dav/calendars/<user>/<calendar>/`
    pub public_prefix: String,
    /// The calendar's CalDAV path on Radicale, e.g. `/oscar/<calendar>/`.
    pub upstream_prefix: String,
    /// `/<svc>/` — the service principal; shown to the client as `principal_href`.
    pub upstream_principal: String,
    /// `/dav/principals/<user>/`
    pub principal_href: String,
}

impl HrefMapper {
    fn map(path: &str, from: &str, to: &str) -> Option<String> {
        let rest = path.strip_prefix(from)?;
        if rest.is_empty() {
            return Some(to.to_string());
        }
        decode_object_name(rest)?;
        Some(format!("{to}{rest}"))
    }

    /// Client href → upstream path; `None` when it is outside the calendar.
    pub fn to_upstream(&self, href: &str) -> Option<String> {
        let path = href_path(href);
        // A collection href without the trailing slash.
        if format!("{path}/") == self.public_prefix {
            return Some(self.upstream_prefix.clone());
        }
        Self::map(path, &self.public_prefix, &self.upstream_prefix)
    }

    /// Upstream href → public href; `None` when it is outside the calendar.
    pub fn to_public(&self, href: &str) -> Option<String> {
        let path = href_path(href);
        if format!("{path}/") == self.upstream_prefix {
            return Some(self.public_prefix.clone());
        }
        Self::map(path, &self.upstream_prefix, &self.public_prefix)
    }

    /// Hrefs nested in property values (owner, current-user-principal, …): the service
    /// principal becomes the user's principal, anything else unknown the DAV root.
    fn nested_to_public(&self, href: &str) -> String {
        if let Some(mapped) = self.to_public(href) {
            return mapped;
        }
        let path = href_path(href);
        if path == self.upstream_principal || format!("{path}/") == self.upstream_principal {
            return self.principal_href.clone();
        }
        "/dav/".to_string()
    }
}

/// Rewrite the hrefs of a REPORT body (calendar-multiget) for upstream. Hrefs outside the
/// calendar are removed. Returns the new body and how many hrefs were kept.
pub fn rewrite_request_hrefs(body: &[u8], mapper: &HrefMapper) -> XmlResult<(Vec<u8>, usize)> {
    let text = utf8(body)?;
    let mut r = reader(text);
    let mut w = Writer::new(Vec::new());
    let mut kept = 0usize;
    let mut in_href: Option<(Event<'static>, String)> = None;
    loop {
        let (ns, ev) = r.read_resolved_event().map_err(|e| e.to_string())?;
        let dav = is_dav(&ns);
        match ev {
            Event::Start(ref e) if dav && e.local_name().as_ref() == "href" => {
                in_href = Some((ev.clone().into_owned(), String::new()));
            }
            Event::Text(_) | Event::CData(_) | Event::GeneralRef(_) if in_href.is_some() => {
                if let Some((_, buf)) = in_href.as_mut() {
                    push_text(&ev, buf)?;
                }
            }
            Event::End(_) if in_href.is_some() => {
                if let Some((start, href)) = in_href.take() {
                    if let Some(mapped) = mapper.to_upstream(&href) {
                        kept += 1;
                        w.write_event(start).map_err(|e| e.to_string())?;
                        w.write_event(Event::Text(BytesText::new(&mapped)))
                            .map_err(|e| e.to_string())?;
                        w.write_event(ev).map_err(|e| e.to_string())?;
                    }
                }
            }
            // A DTD could make Radicale read the document differently than we do (default
            // attributes, entities); Oscar alone decides which hrefs leave.
            Event::DocType(_) => return Err("DTDs are not accepted".into()),
            Event::Eof => break,
            other => w.write_event(other).map_err(|e| e.to_string())?,
        }
    }
    Ok((w.into_inner(), kept))
}

/// Rewrite an upstream multistatus for the client: response hrefs are mapped into the public
/// space and responses outside the calendar are dropped. With `own_collection`, the upstream
/// response for the collection itself is replaced by Oscar's rendering (displayname, privileges
/// and colour come from Postgres, not Radicale).
pub fn rewrite_multistatus(
    body: &[u8],
    mapper: &HrefMapper,
    own_collection: Option<&ResourceProps>,
) -> XmlResult<Vec<u8>> {
    let text = utf8(body)?;
    let mut r = reader(text);
    let mut w = Writer::new(Vec::new());
    let mut depth = 0usize;
    // Buffered events of the current <D:response> and its depth.
    let mut response: Option<(Vec<Event<'static>>, usize)> = None;
    let mut drop_response = false;
    let mut is_own_collection = false;
    // Open href: (start event, text, whether it is the response's own href).
    let mut href: Option<(Event<'static>, String, bool)> = None;
    let mut root_seen = false;

    loop {
        let (ns, ev) = r.read_resolved_event().map_err(|e| e.to_string())?;
        let dav = is_dav(&ns);
        if let Some((start, buf, top)) = href.as_mut() {
            match ev {
                Event::Text(_) | Event::CData(_) | Event::GeneralRef(_) => {
                    push_text(&ev, buf)?;
                    continue;
                }
                Event::End(_) => {
                    depth = depth.saturating_sub(1);
                    let mapped = if *top {
                        match mapper.to_public(buf) {
                            Some(m) => {
                                if own_collection.is_some() && m == mapper.public_prefix {
                                    is_own_collection = true;
                                }
                                m
                            }
                            None => {
                                drop_response = true;
                                String::new()
                            }
                        }
                    } else {
                        mapper.nested_to_public(buf)
                    };
                    let events = [
                        start.clone(),
                        Event::Text(BytesText::new(&mapped)).into_owned(),
                        ev.into_owned(),
                    ];
                    match response.as_mut() {
                        Some((buffered, _)) => buffered.extend(events),
                        None => {
                            for e in events {
                                w.write_event(e).map_err(|e| e.to_string())?;
                            }
                        }
                    }
                    href = None;
                    continue;
                }
                _ => return Err("unexpected markup inside DAV:href".into()),
            }
        }

        match ev {
            Event::Start(ref e) => {
                let local = e.local_name();
                if dav && local.as_ref() == "href" {
                    let top = response.as_ref().is_some_and(|(_, d)| depth == d + 1);
                    href = Some((ev.clone().into_owned(), String::new(), top));
                    depth += 1;
                    continue;
                }
                if dav && local.as_ref() == "response" && response.is_none() {
                    response = Some((vec![ev.clone().into_owned()], depth));
                    drop_response = false;
                    is_own_collection = false;
                    depth += 1;
                    continue;
                }
                depth += 1;
                let first_root = !root_seen;
                root_seen = true;
                match response.as_mut() {
                    Some((buffered, _)) => buffered.push(ev.into_owned()),
                    None => w.write_event(ev).map_err(|e| e.to_string())?,
                }
                if first_root {
                    if let Some(own) = own_collection {
                        w.get_mut()
                            .extend_from_slice(render_response(own).as_bytes());
                    }
                }
            }
            Event::End(_) => {
                depth = depth.saturating_sub(1);
                let closes_response = response.as_ref().is_some_and(|(_, d)| *d == depth);
                match response.as_mut() {
                    Some((buffered, _)) => buffered.push(ev.into_owned()),
                    None => w.write_event(ev).map_err(|e| e.to_string())?,
                }
                if closes_response {
                    if let Some((buffered, _)) = response.take() {
                        if !drop_response && !is_own_collection {
                            for e in buffered {
                                w.write_event(e).map_err(|e| e.to_string())?;
                            }
                        }
                    }
                }
            }
            // A DTD could make Radicale read the document differently than we do (default
            // attributes, entities); Oscar alone decides which hrefs leave.
            Event::DocType(_) => return Err("DTDs are not accepted".into()),
            Event::Eof => break,
            other => match response.as_mut() {
                Some((buffered, _)) => buffered.push(other.into_owned()),
                None => w.write_event(other).map_err(|e| e.to_string())?,
            },
        }
    }
    Ok(w.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    const U: &str = "11111111-1111-4111-8111-111111111111";
    const B: &str = "22222222-2222-4222-8222-222222222222";
    const Z: &str = "33333333-3333-4333-8333-333333333333";

    fn mapper() -> HrefMapper {
        HrefMapper {
            public_prefix: format!("/dav/calendars/{U}/{B}/"),
            upstream_prefix: format!("/oscar/{B}/"),
            upstream_principal: "/oscar/".into(),
            principal_href: format!("/dav/principals/{U}/"),
        }
    }

    #[test]
    fn propfind_parses_prop_list_allprop_and_empty_body() {
        let body = br#"<?xml version="1.0"?><A:propfind xmlns:A="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav" xmlns:X="urn:x"><A:prop><A:displayname/><C:calendar-home-set/><X:custom/></A:prop></A:propfind>"#;
        assert_eq!(
            parse_propfind(body).unwrap(),
            PropfindRequest::Props(vec![
                PropName::dav("displayname"),
                PropName::caldav("calendar-home-set"),
                PropName::new("urn:x", "custom"),
            ])
        );
        assert_eq!(
            parse_propfind(br#"<propfind xmlns="DAV:"><allprop/></propfind>"#).unwrap(),
            PropfindRequest::AllProp
        );
        assert_eq!(parse_propfind(b"  ").unwrap(), PropfindRequest::AllProp);
        assert!(parse_propfind(b"<foo/>").is_err());
        assert!(parse_propfind(br#"<!DOCTYPE propfind [<!ATTLIST propfind xmlns:D CDATA "DAV:">]><propfind xmlns="DAV:"><allprop/></propfind>"#).is_err());
    }

    #[test]
    fn proppatch_collects_set_and_remove_names() {
        let body = br#"<D:propertyupdate xmlns:D="DAV:" xmlns:I="http://apple.com/ns/ical/"><D:set><D:prop><I:calendar-color>#ff0000</I:calendar-color></D:prop></D:set><D:remove><D:prop><D:displayname/></D:prop></D:remove></D:propertyupdate>"#;
        assert_eq!(
            parse_proppatch(body).unwrap(),
            vec![
                PropName::new(NS_APPLE_ICAL, "calendar-color"),
                PropName::dav("displayname")
            ]
        );
        let rendered = render_proppatch_forbidden("/dav/x/", &parse_proppatch(body).unwrap());
        assert!(rendered.contains("<I:calendar-color/>"));
        assert!(rendered.contains("403 Forbidden"));
    }

    #[test]
    fn object_names_reject_traversal_and_oddities() {
        assert_eq!(decode_object_name("foo.ics").as_deref(), Some("foo.ics"));
        assert_eq!(
            decode_object_name("abc%40phone.ics").as_deref(),
            Some("abc@phone.ics")
        );
        for bad in [
            "",
            "..",
            "a..b",
            ".hidden",
            "%2e%2e",
            "a%2Fb",
            "a/b",
            "%00x",
            "a%5Cb",
            &"x".repeat(256),
        ] {
            assert!(decode_object_name(bad).is_none(), "{bad} accepted");
        }
    }

    #[test]
    fn hrefs_map_both_ways_and_drop_other_calendars() {
        let m = mapper();
        assert_eq!(
            m.to_upstream(&format!("/dav/calendars/{U}/{B}/foo.ics"))
                .as_deref(),
            Some(format!("/oscar/{B}/foo.ics").as_str())
        );
        assert_eq!(
            m.to_upstream(&format!(
                "https://oscar.example/dav/calendars/{U}/{B}/foo.ics"
            ))
            .as_deref(),
            Some(format!("/oscar/{B}/foo.ics").as_str())
        );
        assert_eq!(
            m.to_upstream(&format!("/dav/calendars/{U}/{B}")).as_deref(),
            Some(format!("/oscar/{B}/").as_str())
        );
        assert!(m
            .to_upstream(&format!("/dav/calendars/{U}/{Z}/foo.ics"))
            .is_none());
        assert!(m
            .to_upstream(&format!("/dav/calendars/{U}/{B}/..%2F{Z}%2Ffoo.ics"))
            .is_none());
        assert!(m
            .to_upstream(&format!("/dav/calendars/{U}/{B}/sub/foo.ics"))
            .is_none());

        assert_eq!(
            m.to_public(&format!("http://radicale:5232/oscar/{B}/x.ics"))
                .as_deref(),
            Some(format!("/dav/calendars/{U}/{B}/x.ics").as_str())
        );
        assert!(m.to_public(&format!("/oscar/{Z}/x.ics")).is_none());
    }

    #[test]
    fn multiget_request_drops_cross_calendar_hrefs() {
        let body = format!(
            r#"<?xml version="1.0"?><C:calendar-multiget xmlns:D="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav"><D:prop><D:getetag/><C:calendar-data/></D:prop><D:href>/dav/calendars/{U}/{B}/a.ics</D:href><D:href>/dav/calendars/{U}/{Z}/secret.ics</D:href></C:calendar-multiget>"#
        );
        let (out, kept) = rewrite_request_hrefs(body.as_bytes(), &mapper()).unwrap();
        let out = String::from_utf8(out).unwrap();
        assert_eq!(kept, 1);
        assert!(out.contains(&format!("<D:href>/oscar/{B}/a.ics</D:href>")));
        assert!(!out.contains("secret"));
        assert!(!out.contains(Z));
    }

    #[test]
    fn multistatus_response_maps_hrefs_and_drops_foreign_responses() {
        let body = format!(
            r#"<?xml version="1.0"?>
<multistatus xmlns="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav"><response><href>/oscar/{B}/a.ics</href><propstat><prop><getetag>"1"</getetag><owner><href>/oscar/</href></owner></prop><status>HTTP/1.1 200 OK</status></propstat></response><response><href>/oscar/{Z}/b.ics</href><propstat><prop><getetag>"2"</getetag></prop><status>HTTP/1.1 200 OK</status></propstat></response><sync-token>http://radicale.org/ns/sync/abc</sync-token></multistatus>"#
        );
        let out = rewrite_multistatus(body.as_bytes(), &mapper(), None).unwrap();
        let out = String::from_utf8(out).unwrap();
        assert!(out.contains(&format!("<href>/dav/calendars/{U}/{B}/a.ics</href>")));
        assert!(out.contains(&format!("<owner><href>/dav/principals/{U}/</href></owner>")));
        assert!(!out.contains(Z), "{out}");
        assert!(out.contains("<sync-token>http://radicale.org/ns/sync/abc</sync-token>"));
        let parsed =
            parse_multistatus(&rewrite_multistatus(body.as_bytes(), &mapper(), None).unwrap())
                .unwrap();
        assert_eq!(parsed.len(), 1);
    }

    #[test]
    fn multistatus_replaces_upstream_collection_response() {
        let body = format!(
            r#"<multistatus xmlns="DAV:"><response><href>/oscar/{B}/</href><propstat><prop><displayname>radicale-name</displayname></prop><status>HTTP/1.1 200 OK</status></propstat></response><response><href>/oscar/{B}/a.ics</href><propstat><prop><getetag>"1"</getetag></prop><status>HTTP/1.1 200 OK</status></propstat></response></multistatus>"#
        );
        let own = ResourceProps {
            href: format!("/dav/calendars/{U}/{B}/"),
            found: vec![(
                PropName::dav("displayname"),
                PropValue::Text("Übungen".into()),
            )],
            missing: vec![],
        };
        let out = rewrite_multistatus(body.as_bytes(), &mapper(), Some(&own)).unwrap();
        let parsed = parse_multistatus(&out).unwrap();
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].href, format!("/dav/calendars/{U}/{B}/"));
        assert_eq!(
            parsed[0]
                .props
                .get(&PropName::dav("displayname"))
                .map(String::as_str),
            Some("Übungen")
        );
        assert!(!String::from_utf8(out).unwrap().contains("radicale-name"));
    }

    #[test]
    fn parse_multistatus_reads_success_props_and_entities() {
        let body = br#"<D:multistatus xmlns:D="DAV:" xmlns:CS="http://calendarserver.org/ns/" xmlns:C="urn:ietf:params:xml:ns:caldav"><D:response><D:href>/oscar/x/</D:href><D:propstat><D:prop><CS:getctag>"abc"</CS:getctag><C:calendar-data>BEGIN:VCALENDAR&#13;
SUMMARY:A &amp; B
END:VCALENDAR</C:calendar-data></D:prop><D:status>HTTP/1.1 200 OK</D:status></D:propstat><D:propstat><D:prop><D:sync-token/></D:prop><D:status>HTTP/1.1 404 Not Found</D:status></D:propstat></D:response></D:multistatus>"#;
        let parsed = parse_multistatus(body).unwrap();
        assert_eq!(parsed.len(), 1);
        let p = &parsed[0];
        assert_eq!(p.href, "/oscar/x/");
        assert_eq!(
            p.props
                .get(&PropName::new(NS_CALSERVER, "getctag"))
                .map(String::as_str),
            Some("\"abc\"")
        );
        assert!(p.props[&PropName::caldav("calendar-data")].contains("SUMMARY:A & B"));
        assert!(!p.props.contains_key(&PropName::dav("sync-token")));
    }

    #[test]
    fn select_props_splits_found_and_missing() {
        let available = vec![
            (PropName::dav("displayname"), PropValue::Text("A".into())),
            (
                PropName::dav("resourcetype"),
                PropValue::Xml("<D:collection/>".into()),
            ),
        ];
        let r = ResourceProps::select(
            "/x/".into(),
            available,
            &PropfindRequest::Props(vec![
                PropName::dav("displayname"),
                PropName::new("urn:x", "nope"),
            ]),
        );
        let xml = render_response(&r);
        assert!(xml.contains("<D:displayname>A</D:displayname>"));
        assert!(xml.contains("<X:nope xmlns:X=\"urn:x\"/>"));
        assert!(xml.contains("404 Not Found"));
    }
}
