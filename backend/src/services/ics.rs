//! RFC 5545 helpers shared by the kiosk feed fetcher and the CalDAV calendar service.
//!
//! - `parse_vevents` / `expand_between`: read a `VCALENDAR` and produce concrete event instances
//!   in a window, expanding `RRULE`s, honouring every `EXDATE` line, and substituting
//!   `RECURRENCE-ID` override components for the occurrence they replace.
//! - `RecurrenceRule`: the structured subset of `RRULE` that Oscar lets users author.
//! - `Series` + `build_series_ics`: an in-memory single-UID object (master + overrides) that the
//!   calendar service mutates for "this / following / all" edits and writes back as ICS.
//!
//! All instants are UTC. All-day values are Luxembourg dates (midnight in `Europe/Luxembourg`).

use std::collections::{BTreeMap, HashMap};

use chrono::{DateTime, Duration, NaiveDate, NaiveDateTime, TimeZone, Utc};
use chrono_tz::Europe::Luxembourg;
use icalendar::parser::{read_calendar, unfold, Component, Property};
use icalendar::rrule::RRuleSet;
use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};
use crate::services::calendar_ics::ical_escape;

/// Upper bound on instances produced per series and window.
pub const MAX_INSTANCES_PER_SERIES: u16 = 500;
const LUX_TZID: &str = "Europe/Luxembourg";

/// `VEVENT` properties Oscar reads and writes itself. Everything else in a component (ATTENDEE,
/// CATEGORIES, X-APPLE-*, sub-components such as VALARM, …) is kept verbatim in
/// `SeriesEvent::extra` so editing a phone's event in Oscar does not strip it.
const MANAGED_PROPS: &[&str] = &[
    "UID",
    "DTSTAMP",
    "DTSTART",
    "DTEND",
    "DURATION",
    "SUMMARY",
    "DESCRIPTION",
    "LOCATION",
    "RRULE",
    "EXDATE",
    "RECURRENCE-ID",
    "SEQUENCE",
    "LAST-MODIFIED",
];

/// Europe/Luxembourg rules (EU DST since 1996), emitted whenever a `TZID` references it.
const LUX_VTIMEZONE: &[&str] = &[
    "BEGIN:VTIMEZONE",
    "TZID:Europe/Luxembourg",
    "BEGIN:DAYLIGHT",
    "TZOFFSETFROM:+0100",
    "TZOFFSETTO:+0200",
    "TZNAME:CEST",
    "DTSTART:19700329T020000",
    "RRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU",
    "END:DAYLIGHT",
    "BEGIN:STANDARD",
    "TZOFFSETFROM:+0200",
    "TZOFFSETTO:+0100",
    "TZNAME:CET",
    "DTSTART:19701025T030000",
    "RRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU",
    "END:STANDARD",
    "END:VTIMEZONE",
];

// ---- Structured recurrence rule ----

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RecurrenceFreq {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

impl RecurrenceFreq {
    fn as_str(self) -> &'static str {
        match self {
            RecurrenceFreq::Daily => "DAILY",
            RecurrenceFreq::Weekly => "WEEKLY",
            RecurrenceFreq::Monthly => "MONTHLY",
            RecurrenceFreq::Yearly => "YEARLY",
        }
    }
    fn parse(s: &str) -> Option<Self> {
        match s {
            "DAILY" => Some(RecurrenceFreq::Daily),
            "WEEKLY" => Some(RecurrenceFreq::Weekly),
            "MONTHLY" => Some(RecurrenceFreq::Monthly),
            "YEARLY" => Some(RecurrenceFreq::Yearly),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RecurrenceWeekday {
    Mo,
    Tu,
    We,
    Th,
    Fr,
    Sa,
    Su,
}

impl RecurrenceWeekday {
    fn as_str(self) -> &'static str {
        match self {
            RecurrenceWeekday::Mo => "MO",
            RecurrenceWeekday::Tu => "TU",
            RecurrenceWeekday::We => "WE",
            RecurrenceWeekday::Th => "TH",
            RecurrenceWeekday::Fr => "FR",
            RecurrenceWeekday::Sa => "SA",
            RecurrenceWeekday::Su => "SU",
        }
    }
    fn parse(s: &str) -> Option<Self> {
        match s {
            "MO" => Some(RecurrenceWeekday::Mo),
            "TU" => Some(RecurrenceWeekday::Tu),
            "WE" => Some(RecurrenceWeekday::We),
            "TH" => Some(RecurrenceWeekday::Th),
            "FR" => Some(RecurrenceWeekday::Fr),
            "SA" => Some(RecurrenceWeekday::Sa),
            "SU" => Some(RecurrenceWeekday::Su),
            _ => None,
        }
    }
}

/// The subset of `RRULE` Oscar exposes in the UI. Foreign rules with other parts (BYMONTHDAY,
/// BYSETPOS, …) do not round-trip and are reported as `None` by `parse`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecurrenceRule {
    pub freq: RecurrenceFreq,
    #[serde(default = "default_interval")]
    pub interval: u16,
    /// Weekly only; empty means the weekday of the series start.
    #[serde(default)]
    pub by_weekday: Vec<RecurrenceWeekday>,
    /// Inclusive end instant. Mutually exclusive with `count`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<u16>,
}

fn default_interval() -> u16 {
    1
}

impl RecurrenceRule {
    pub fn validate(&self) -> AppResult<()> {
        if !(1..=99).contains(&self.interval) {
            return Err(AppError::Validation(
                "Repeat interval must be between 1 and 99".into(),
            ));
        }
        if self.until.is_some() && self.count.is_some() {
            return Err(AppError::Validation(
                "Repeat end: choose either a date or a count".into(),
            ));
        }
        if let Some(c) = self.count {
            if !(1..=999).contains(&c) {
                return Err(AppError::Validation(
                    "Repeat count must be between 1 and 999".into(),
                ));
            }
        }
        if self.freq != RecurrenceFreq::Weekly && !self.by_weekday.is_empty() {
            return Err(AppError::Validation(
                "Weekdays can only be chosen for weekly repeats".into(),
            ));
        }
        Ok(())
    }

    /// `FREQ=…;INTERVAL=…;BYDAY=…;UNTIL=…;COUNT=…` without the `RRULE:` prefix. `UNTIL` is
    /// written in the value type of the series start (RFC 5545 §3.3.10): a Luxembourg date for
    /// all-day series, UTC otherwise.
    pub fn to_rrule(&self, all_day: bool) -> String {
        let mut parts = vec![format!("FREQ={}", self.freq.as_str())];
        if self.interval > 1 {
            parts.push(format!("INTERVAL={}", self.interval));
        }
        if self.freq == RecurrenceFreq::Weekly && !self.by_weekday.is_empty() {
            let mut days: Vec<RecurrenceWeekday> = self.by_weekday.clone();
            days.dedup();
            parts.push(format!(
                "BYDAY={}",
                days.iter()
                    .map(|d| d.as_str())
                    .collect::<Vec<_>>()
                    .join(",")
            ));
        }
        if let Some(until) = self.until {
            if all_day {
                parts.push(format!(
                    "UNTIL={}",
                    until.with_timezone(&Luxembourg).format("%Y%m%d")
                ));
            } else {
                parts.push(format!("UNTIL={}", until.format("%Y%m%dT%H%M%SZ")));
            }
        }
        if let Some(count) = self.count {
            parts.push(format!("COUNT={count}"));
        }
        parts.join(";")
    }

    /// Parse what `to_rrule` writes (and the common equivalent spellings). `None` when the rule
    /// uses parts the UI cannot represent.
    pub fn parse(raw: &str) -> Option<RecurrenceRule> {
        let raw = raw.trim().trim_start_matches("RRULE:");
        let mut freq = None;
        let mut interval = 1u16;
        let mut by_weekday = Vec::new();
        let mut until = None;
        let mut count = None;
        for part in raw.split(';').filter(|p| !p.is_empty()) {
            let (key, value) = part.split_once('=')?;
            match key.to_ascii_uppercase().as_str() {
                "FREQ" => freq = Some(RecurrenceFreq::parse(&value.to_ascii_uppercase())?),
                "INTERVAL" => interval = value.parse().ok()?,
                "BYDAY" => {
                    for d in value.split(',') {
                        by_weekday.push(RecurrenceWeekday::parse(&d.trim().to_ascii_uppercase())?);
                    }
                }
                "UNTIL" => until = Some(parse_until(value)?),
                "COUNT" => count = Some(value.parse().ok()?),
                "WKST" => {}
                _ => return None,
            }
        }
        let freq = freq?;
        if freq != RecurrenceFreq::Weekly && !by_weekday.is_empty() {
            return None;
        }
        Some(RecurrenceRule {
            freq,
            interval,
            by_weekday,
            until,
            count,
        })
    }
}

/// `UNTIL` as an inclusive UTC instant. A date-only value covers that whole Luxembourg day.
fn parse_until(value: &str) -> Option<DateTime<Utc>> {
    let v = value.trim();
    if v.len() == 8 && v.chars().all(|c| c.is_ascii_digit()) {
        let d = NaiveDate::parse_from_str(v, "%Y%m%d").ok()?;
        return luxembourg_local(d.and_hms_opt(23, 59, 59)?);
    }
    if let Some(stripped) = v.strip_suffix('Z') {
        let naive = NaiveDateTime::parse_from_str(stripped, "%Y%m%dT%H%M%S").ok()?;
        return Some(DateTime::<Utc>::from_naive_utc_and_offset(naive, Utc));
    }
    let naive = NaiveDateTime::parse_from_str(v, "%Y%m%dT%H%M%S").ok()?;
    luxembourg_local(naive)
}

fn luxembourg_local(naive: NaiveDateTime) -> Option<DateTime<Utc>> {
    Luxembourg
        .from_local_datetime(&naive)
        .earliest()
        .map(|d| d.with_timezone(&Utc))
}

/// Midnight (Luxembourg) of the Luxembourg date `dt` falls on.
pub fn luxembourg_midnight(dt: DateTime<Utc>) -> DateTime<Utc> {
    let date = dt.with_timezone(&Luxembourg).date_naive();
    date.and_hms_opt(0, 0, 0)
        .and_then(luxembourg_local)
        .unwrap_or(dt)
}

/// What a user perceives as "moved by": the wall-clock difference in Luxembourg, so a move across
/// a DST switch keeps the local time of day.
pub fn wall_clock_delta(from: DateTime<Utc>, to: DateTime<Utc>) -> Duration {
    to.with_timezone(&Luxembourg).naive_local() - from.with_timezone(&Luxembourg).naive_local()
}

/// Shift an instant by a Luxembourg wall-clock delta (DST-safe counterpart of `dt + delta`).
pub fn shift_wall_clock(dt: DateTime<Utc>, delta: Duration) -> DateTime<Utc> {
    let local = dt.with_timezone(&Luxembourg).naive_local() + delta;
    luxembourg_local(local).unwrap_or(dt + delta)
}

/// End of an all-day instance starting at `start`: the master's number of nominal days later,
/// at Luxembourg midnight (RFC 5545 DATE spans are days, not 24-hour blocks).
pub fn all_day_end(
    start: DateTime<Utc>,
    master_start: DateTime<Utc>,
    master_end: DateTime<Utc>,
) -> DateTime<Utc> {
    let days = (master_end.with_timezone(&Luxembourg).date_naive()
        - master_start.with_timezone(&Luxembourg).date_naive())
    .num_days()
    .max(1);
    let date = start.with_timezone(&Luxembourg).date_naive() + Duration::days(days);
    date.and_hms_opt(0, 0, 0)
        .and_then(luxembourg_local)
        .unwrap_or(start + Duration::days(days))
}

// ---- Parsing ----

/// One `VEVENT` component as stored, before recurrence expansion.
#[derive(Debug, Clone)]
pub struct ParsedVEvent {
    pub uid: String,
    pub summary: String,
    pub description: Option<String>,
    pub location: Option<String>,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub all_day: bool,
    /// `TZID` of `DTSTART`, when given and known to chrono-tz.
    pub tzid: Option<String>,
    /// `RRULE` value without the property name.
    pub rrule_raw: Option<String>,
    pub exdates: Vec<DateTime<Utc>>,
    /// Set on override components: the original start of the occurrence they replace.
    pub recurrence_id: Option<DateTime<Utc>>,
    pub sequence: u32,
}

/// A concrete occurrence inside a window.
#[derive(Debug, Clone)]
pub struct EventInstance {
    pub uid: String,
    pub summary: String,
    pub description: Option<String>,
    pub location: Option<String>,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub all_day: bool,
    /// Original occurrence start; `None` for non-recurring events.
    pub recurrence_id: Option<DateTime<Utc>>,
    /// Instance comes from a `RECURRENCE-ID` override component.
    pub is_exception: bool,
    /// Rule of the series the instance belongs to.
    pub rrule_raw: Option<String>,
    /// `DTSTART` of the series master.
    pub series_start: Option<DateTime<Utc>>,
}

impl EventInstance {
    /// Stable, URL-safe per-instance id: the UID for singles, `uid_<occurrence>` for series.
    pub fn instance_id(&self) -> String {
        match self.recurrence_id {
            Some(rid) => format!("{}_{}", self.uid, rid.format("%Y%m%dT%H%M%SZ")),
            None => self.uid.clone(),
        }
    }
}

/// Parse every top-level `VEVENT` of a `VCALENDAR`. Unparseable components are logged and
/// skipped rather than failing the whole feed.
pub fn parse_vevents(ics: &str) -> AppResult<Vec<ParsedVEvent>> {
    if ics.trim().is_empty() {
        return Ok(Vec::new());
    }
    let blocks = extract_vevent_blocks(ics);
    if blocks.is_empty() {
        let mut out = Vec::new();
        let calendar =
            read_calendar(ics).map_err(|e| AppError::Internal(format!("parse ics: {e}")))?;
        collect_vevents(&calendar.components, &mut out);
        return Ok(out);
    }
    Ok(parse_blocks(blocks).into_iter().map(|(ev, _)| ev).collect())
}

/// Like `parse_vevents`, but each event comes with the lines Oscar does not manage (see
/// `MANAGED_PROPS`): unfolded properties and whole sub-components, in their original order.
pub fn parse_vevents_with_extra(ics: &str) -> Vec<(ParsedVEvent, Vec<String>)> {
    parse_blocks(extract_vevent_blocks(ics))
}

// Google Calendar and others embed VALARM (etc.) inside VEVENT; the full-file parser chokes on
// that, so each VEVENT is re-wrapped without sub-components.
fn parse_blocks(blocks: Vec<VEventBlock>) -> Vec<(ParsedVEvent, Vec<String>)> {
    let mut out = Vec::new();
    for block in blocks {
        let wrapped = format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Oscar//Calendars//EN\r\n{}\r\nEND:VCALENDAR\r\n",
            block.managed
        );
        match read_calendar(&wrapped) {
            Ok(calendar) => {
                let mut events = Vec::new();
                collect_vevents(&calendar.components, &mut events);
                for ev in events {
                    out.push((ev, block.extra.clone()));
                }
            }
            Err(e) => tracing::warn!("skip VEVENT block: {}", e),
        }
    }
    out
}

/// One top-level VEVENT: its own properties (re-wrapped for the parser) and the rest.
struct VEventBlock {
    /// `BEGIN:VEVENT` … `END:VEVENT` with top-level properties only.
    managed: String,
    /// Unmanaged properties and whole sub-components (`BEGIN:VALARM\r\n…\r\nEND:VALARM`).
    extra: Vec<String>,
}

/// Name of a content line (`ATTENDEE;CN=…:mailto:…` → `ATTENDEE`), upper-cased.
fn line_name(line: &str) -> String {
    line.split([';', ':'])
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase()
}

/// Extract top-level VEVENT blocks; nested sub-components (VALARM, etc.) go to `extra`.
fn extract_vevent_blocks(ics: &str) -> Vec<VEventBlock> {
    let normalized = unfold(ics);
    let mut blocks = Vec::new();
    let mut in_vevent = false;
    let mut sub_depth = 0i32;
    let mut current = String::from("BEGIN:VEVENT\r\n");
    let mut extra: Vec<String> = Vec::new();
    let mut sub: Vec<&str> = Vec::new();

    for line in normalized.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed == "BEGIN:VEVENT" {
            in_vevent = true;
            sub_depth = 0;
            current = String::from("BEGIN:VEVENT\r\n");
            extra.clear();
            sub.clear();
            continue;
        }
        if !in_vevent {
            continue;
        }
        if trimmed == "END:VEVENT" && sub_depth == 0 {
            current.push_str("END:VEVENT\r\n");
            blocks.push(VEventBlock {
                managed: std::mem::take(&mut current),
                extra: std::mem::take(&mut extra),
            });
            in_vevent = false;
            continue;
        }
        if trimmed.starts_with("BEGIN:") {
            sub_depth += 1;
            sub.push(trimmed);
            continue;
        }
        if sub_depth > 0 {
            sub.push(trimmed);
            if trimmed.starts_with("END:") {
                sub_depth -= 1;
                if sub_depth == 0 {
                    extra.push(sub.join("\r\n"));
                    sub.clear();
                }
            }
            continue;
        }
        if trimmed.starts_with("END:") {
            continue;
        }
        if MANAGED_PROPS.contains(&line_name(trimmed).as_str()) {
            current.push_str(trimmed);
            current.push_str("\r\n");
        } else {
            extra.push(trimmed.to_string());
        }
    }
    blocks
}

fn collect_vevents(components: &[Component<'_>], out: &mut Vec<ParsedVEvent>) {
    for comp in components {
        if comp.name.as_ref() == "VEVENT" {
            match parse_vevent(comp) {
                Ok(ev) => out.push(ev),
                Err(e) => tracing::warn!("skip VEVENT: {}", e),
            }
        }
        collect_vevents(&comp.components, out);
    }
}

fn parse_vevent(comp: &Component<'_>) -> AppResult<ParsedVEvent> {
    let uid = prop_value(comp, "UID").unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let summary = prop_value(comp, "SUMMARY").unwrap_or_else(|| "(Ohne Titel)".to_string());
    let location = prop_value(comp, "LOCATION");
    let description = prop_value(comp, "DESCRIPTION");

    let dtstart_prop = find_prop(comp, "DTSTART")
        .ok_or_else(|| AppError::Internal("VEVENT missing DTSTART".into()))?;
    let (start, all_day) = parse_prop_datetime(dtstart_prop, dtstart_prop.val.as_ref())?;
    let tzid = param(dtstart_prop, "TZID")
        .filter(|tz| tz.parse::<chrono_tz::Tz>().is_ok())
        .map(|s| s.to_string());

    let end = if let Some(p) = find_prop(comp, "DTEND") {
        parse_prop_datetime(p, p.val.as_ref())?.0
    } else if let Some(dur) = prop_value(comp, "DURATION") {
        start + parse_duration(&dur)?
    } else if all_day {
        start + Duration::days(1)
    } else {
        start + Duration::hours(1)
    };
    let end = if end <= start {
        start + Duration::minutes(1)
    } else {
        end
    };

    let rrule_raw = prop_value(comp, "RRULE").map(|r| r.trim_start_matches("RRULE:").to_string());

    let mut exdates = Vec::new();
    for p in comp
        .properties
        .iter()
        .filter(|p| p.name.as_ref() == "EXDATE")
    {
        for part in p.val.as_ref().split(',') {
            match parse_prop_datetime(p, part.trim()) {
                Ok((dt, _)) => exdates.push(dt),
                Err(e) => tracing::warn!(uid = %uid, "skip EXDATE {}: {}", part, e),
            }
        }
    }

    let recurrence_id = match find_prop(comp, "RECURRENCE-ID") {
        Some(p) => Some(parse_prop_datetime(p, p.val.as_ref())?.0),
        None => None,
    };
    let sequence = prop_value(comp, "SEQUENCE")
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0);

    Ok(ParsedVEvent {
        uid,
        summary,
        description,
        location,
        start,
        end,
        all_day,
        tzid,
        rrule_raw,
        exdates,
        recurrence_id,
        sequence,
    })
}

fn find_prop<'a, 'b>(comp: &'a Component<'b>, name: &str) -> Option<&'a Property<'b>> {
    comp.properties.iter().find(|p| p.name.as_ref() == name)
}

fn prop_value(comp: &Component<'_>, name: &str) -> Option<String> {
    find_prop(comp, name).map(|p| unescape_ics(p.val.as_ref()))
}

fn param<'a>(prop: &'a Property<'_>, key: &str) -> Option<&'a str> {
    prop.params.iter().find_map(|p| {
        if p.key.as_ref().eq_ignore_ascii_case(key) {
            p.val.as_ref().map(|s| s.as_ref())
        } else {
            None
        }
    })
}

fn unescape_ics(s: &str) -> String {
    s.replace("\\n", "\n")
        .replace("\\N", "\n")
        .replace("\\,", ",")
        .replace("\\;", ";")
        .replace("\\\\", "\\")
}

/// Parse a DATE or DATE-TIME value using the property's own `TZID` / `VALUE` parameters.
/// Returns the UTC instant and whether the value was a date (all-day).
fn parse_prop_datetime(prop: &Property<'_>, value: &str) -> AppResult<(DateTime<Utc>, bool)> {
    let v = value.trim();
    if v.len() == 8 && v.chars().all(|c| c.is_ascii_digit()) {
        let d = NaiveDate::parse_from_str(v, "%Y%m%d")
            .map_err(|e| AppError::Internal(format!("date parse {v}: {e}")))?;
        let dt = d
            .and_hms_opt(0, 0, 0)
            .and_then(luxembourg_local)
            .ok_or_else(|| AppError::Internal(format!("date out of range: {v}")))?;
        return Ok((dt, true));
    }
    if let Ok(dt) = DateTime::parse_from_rfc3339(v) {
        return Ok((dt.with_timezone(&Utc), false));
    }
    if let Some(stripped) = v.strip_suffix('Z') {
        let naive = NaiveDateTime::parse_from_str(stripped, "%Y%m%dT%H%M%S")
            .map_err(|e| AppError::Internal(format!("datetime parse {v}: {e}")))?;
        return Ok((
            DateTime::<Utc>::from_naive_utc_and_offset(naive, Utc),
            false,
        ));
    }
    let naive = NaiveDateTime::parse_from_str(v, "%Y%m%dT%H%M%S")
        .map_err(|e| AppError::Internal(format!("datetime parse {v}: {e}")))?;
    if let Some(tz) = param(prop, "TZID").and_then(|t| t.parse::<chrono_tz::Tz>().ok()) {
        if let Some(local) = tz.from_local_datetime(&naive).earliest() {
            return Ok((local.with_timezone(&Utc), false));
        }
    }
    // Floating time: treat as Luxembourg local, which is what every Oscar user means.
    Ok((
        luxembourg_local(naive)
            .unwrap_or_else(|| DateTime::<Utc>::from_naive_utc_and_offset(naive, Utc)),
        false,
    ))
}

fn parse_duration(dur: &str) -> AppResult<Duration> {
    let s = dur.trim().to_uppercase();
    let (negative, body) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s.as_str()),
    };
    let body = body
        .strip_prefix('P')
        .ok_or_else(|| AppError::Internal(format!("invalid duration: {dur}")))?;
    let mut total_secs: i64 = 0;
    let mut num = String::new();
    let mut in_time = false;
    for ch in body.chars() {
        if ch.is_ascii_digit() {
            num.push(ch);
            continue;
        }
        let n: i64 = num.parse().unwrap_or(0);
        num.clear();
        match ch {
            'W' => total_secs += n * 7 * 86400,
            'D' if !in_time => total_secs += n * 86400,
            'H' => total_secs += n * 3600,
            'M' if in_time => total_secs += n * 60,
            'S' => total_secs += n,
            'T' => in_time = true,
            _ => {}
        }
    }
    Ok(Duration::seconds(if negative {
        -total_secs
    } else {
        total_secs
    }))
}

// ---- Recurrence expansion ----

/// Everything needed to enumerate a series' occurrence starts.
#[derive(Debug, Clone)]
pub struct Recurrence<'a> {
    pub start: DateTime<Utc>,
    pub all_day: bool,
    /// Time zone the rule is evaluated in (DST-aware). Defaults to Luxembourg.
    pub tzid: Option<&'a str>,
    pub rrule_raw: &'a str,
    pub exdates: &'a [DateTime<Utc>],
}

fn lux_local_string(dt: DateTime<Utc>) -> String {
    dt.with_timezone(&Luxembourg)
        .format("%Y%m%dT%H%M%S")
        .to_string()
}

/// `UNTIL` must be comparable to a TZID start, so the rrule-crate string always carries it in UTC.
fn rrule_with_utc_until(raw: &str) -> String {
    raw.split(';')
        .map(|part| match part.split_once('=') {
            Some((k, v)) if k.eq_ignore_ascii_case("UNTIL") => match parse_until(v) {
                Some(dt) => format!("UNTIL={}", dt.format("%Y%m%dT%H%M%SZ")),
                None => part.to_string(),
            },
            _ => part.to_string(),
        })
        .collect::<Vec<_>>()
        .join(";")
}

/// Occurrence starts (UTC) with `after <= start <= before`, EXDATEs removed, at most `limit`.
/// Returns `None` when the rule cannot be parsed.
pub fn occurrences(
    rec: &Recurrence<'_>,
    after: DateTime<Utc>,
    before: DateTime<Utc>,
    limit: u16,
) -> Option<Vec<DateTime<Utc>>> {
    let tz: chrono_tz::Tz = rec.tzid.and_then(|t| t.parse().ok()).unwrap_or(Luxembourg);
    let dtstart_local = rec.start.with_timezone(&tz).format("%Y%m%dT%H%M%S");
    let mut set_str = format!(
        "DTSTART;TZID={}:{}\nRRULE:{}",
        tz.name(),
        dtstart_local,
        rrule_with_utc_until(rec.rrule_raw)
    );
    for ex in rec.exdates {
        set_str.push_str(&format!("\nEXDATE:{}", ex.format("%Y%m%dT%H%M%SZ")));
    }
    let set: RRuleSet = match set_str.parse() {
        Ok(s) => s,
        Err(e) => {
            tracing::warn!("unsupported RRULE `{}`: {}", rec.rrule_raw, e);
            return None;
        }
    };
    let rtz: icalendar::rrule::Tz = tz.into();
    let result = set
        .after(after.with_timezone(&rtz))
        .before(before.with_timezone(&rtz))
        .all(limit);
    Some(
        result
            .dates
            .into_iter()
            .map(|d| d.with_timezone(&Utc))
            .collect(),
    )
}

/// Number of occurrences strictly before `at`, ignoring EXDATEs (what `COUNT` counts).
pub fn occurrences_before(rec: &Recurrence<'_>, at: DateTime<Utc>) -> Option<usize> {
    let stripped = Recurrence {
        exdates: &[],
        ..rec.clone()
    };
    let far_past = Utc.with_ymd_and_hms(1970, 1, 1, 0, 0, 0).single()?;
    let dates = occurrences(&stripped, far_past, at, u16::MAX)?;
    Some(dates.into_iter().filter(|d| *d < at).count())
}

/// Expand parsed components into instances overlapping `[from, to)`.
pub fn expand_parsed(
    parsed: Vec<ParsedVEvent>,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> Vec<EventInstance> {
    let overlaps = |start: DateTime<Utc>, end: DateTime<Utc>| end > from && start < to;

    let mut masters: Vec<ParsedVEvent> = Vec::new();
    let mut overrides: HashMap<String, BTreeMap<i64, ParsedVEvent>> = HashMap::new();
    for ev in parsed {
        match ev.recurrence_id {
            Some(rid) => {
                overrides
                    .entry(ev.uid.clone())
                    .or_default()
                    .insert(rid.timestamp(), ev);
            }
            None => masters.push(ev),
        }
    }

    let mut out = Vec::new();
    for master in masters {
        let mut series_overrides = overrides.remove(&master.uid).unwrap_or_default();
        let Some(rule) = master.rrule_raw.as_deref() else {
            if overlaps(master.start, master.end) {
                out.push(instance_from(&master, None, false, None, None));
            }
            // Overrides without a rule on the master are malformed; show them as plain events.
            for (_, o) in series_overrides {
                if overlaps(o.start, o.end) {
                    out.push(instance_from(&o, o.recurrence_id, true, None, None));
                }
            }
            continue;
        };
        let duration = master.end - master.start;
        let rec = Recurrence {
            start: master.start,
            all_day: master.all_day,
            tzid: master.tzid.as_deref(),
            rrule_raw: rule,
            exdates: &master.exdates,
        };
        let starts = match occurrences(&rec, from - duration, to, MAX_INSTANCES_PER_SERIES) {
            Some(s) => s,
            None => {
                // Unparseable rule: fall back to the master as a single event.
                if overlaps(master.start, master.end) {
                    out.push(instance_from(&master, None, false, None, None));
                }
                continue;
            }
        };
        for start in starts {
            if let Some(o) = series_overrides.remove(&start.timestamp()) {
                if overlaps(o.start, o.end) {
                    out.push(instance_from(
                        &o,
                        Some(start),
                        true,
                        Some(rule),
                        Some(master.start),
                    ));
                }
                continue;
            }
            let end = if master.all_day {
                all_day_end(start, master.start, master.end)
            } else {
                start + duration
            };
            if overlaps(start, end) {
                out.push(EventInstance {
                    uid: master.uid.clone(),
                    summary: master.summary.clone(),
                    description: master.description.clone(),
                    location: master.location.clone(),
                    start,
                    end,
                    all_day: master.all_day,
                    recurrence_id: Some(start),
                    is_exception: false,
                    rrule_raw: Some(rule.to_string()),
                    series_start: Some(master.start),
                });
            }
        }
        // Overrides whose original occurrence lies outside the window but were moved into it.
        for (_, o) in series_overrides {
            if overlaps(o.start, o.end) {
                out.push(instance_from(
                    &o,
                    o.recurrence_id,
                    true,
                    Some(rule),
                    Some(master.start),
                ));
            }
        }
    }
    // Orphan overrides (no master in the data): show as plain events.
    for (_, series) in overrides {
        for (_, o) in series {
            if overlaps(o.start, o.end) {
                out.push(instance_from(&o, o.recurrence_id, true, None, None));
            }
        }
    }
    out.sort_by(|a, b| {
        a.start
            .cmp(&b.start)
            .then_with(|| a.summary.cmp(&b.summary))
    });
    out
}

fn instance_from(
    ev: &ParsedVEvent,
    recurrence_id: Option<DateTime<Utc>>,
    is_exception: bool,
    rrule_raw: Option<&str>,
    series_start: Option<DateTime<Utc>>,
) -> EventInstance {
    EventInstance {
        uid: ev.uid.clone(),
        summary: ev.summary.clone(),
        description: ev.description.clone(),
        location: ev.location.clone(),
        start: ev.start,
        end: ev.end,
        all_day: ev.all_day,
        recurrence_id,
        is_exception,
        rrule_raw: rrule_raw.map(|s| s.to_string()),
        series_start,
    }
}

/// Parse and expand in one step: every instance overlapping `[from, to)`, sorted by start.
pub fn expand_between(
    ics: &str,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> AppResult<Vec<EventInstance>> {
    Ok(expand_parsed(parse_vevents(ics)?, from, to))
}

// ---- Series (single-UID object) ----

/// Event fields of a master or an override component.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeriesEvent {
    pub summary: String,
    pub description: Option<String>,
    pub location: Option<String>,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub all_day: bool,
    /// Lines Oscar does not manage, written back unchanged: unfolded properties and whole
    /// sub-components (`BEGIN:VALARM\r\n…\r\nEND:VALARM`). Empty for events made in Oscar.
    pub extra: Vec<String>,
}

/// One stored calendar object: the master `VEVENT` plus its `RECURRENCE-ID` overrides.
#[derive(Debug, Clone)]
pub struct Series {
    pub uid: String,
    pub master: SeriesEvent,
    pub rrule_raw: Option<String>,
    pub exdates: Vec<DateTime<Utc>>,
    /// Keyed by the original occurrence start.
    pub overrides: BTreeMap<DateTime<Utc>, SeriesEvent>,
    pub sequence: u32,
}

impl Series {
    pub fn single(uid: String, master: SeriesEvent) -> Self {
        Series {
            uid,
            master,
            rrule_raw: None,
            exdates: Vec::new(),
            overrides: BTreeMap::new(),
            sequence: 0,
        }
    }

    pub fn is_recurring(&self) -> bool {
        self.rrule_raw.is_some()
    }

    pub fn rule(&self) -> Option<RecurrenceRule> {
        self.rrule_raw.as_deref().and_then(RecurrenceRule::parse)
    }

    pub fn recurrence(&self) -> Option<Recurrence<'_>> {
        self.rrule_raw.as_deref().map(|r| Recurrence {
            start: self.master.start,
            all_day: self.master.all_day,
            tzid: None,
            rrule_raw: r,
            exdates: &self.exdates,
        })
    }

    /// Instances of this object overlapping `[from, to)`.
    pub fn instances(&self, from: DateTime<Utc>, to: DateTime<Utc>) -> Vec<EventInstance> {
        expand_parsed(self.to_parsed(), from, to)
    }

    /// The instance whose original start is `occurrence_start`, if the series generates it.
    pub fn instance_at(&self, occurrence_start: DateTime<Utc>) -> Option<EventInstance> {
        // An override may have been moved anywhere; it is keyed by the original start.
        if let Some(o) = self.overrides.get(&occurrence_start) {
            return Some(EventInstance {
                uid: self.uid.clone(),
                summary: o.summary.clone(),
                description: o.description.clone(),
                location: o.location.clone(),
                start: o.start,
                end: o.end,
                all_day: o.all_day,
                recurrence_id: Some(occurrence_start),
                is_exception: true,
                rrule_raw: self.rrule_raw.clone(),
                series_start: Some(self.master.start),
            });
        }
        let window = Duration::days(1) + (self.master.end - self.master.start);
        self.instances(occurrence_start - window, occurrence_start + window)
            .into_iter()
            .find(|i| {
                i.recurrence_id == Some(occurrence_start)
                    || (i.recurrence_id.is_none() && i.start == occurrence_start)
            })
    }

    fn to_parsed(&self) -> Vec<ParsedVEvent> {
        let mut out = vec![ParsedVEvent {
            uid: self.uid.clone(),
            summary: self.master.summary.clone(),
            description: self.master.description.clone(),
            location: self.master.location.clone(),
            start: self.master.start,
            end: self.master.end,
            all_day: self.master.all_day,
            tzid: None,
            rrule_raw: self.rrule_raw.clone(),
            exdates: self.exdates.clone(),
            recurrence_id: None,
            sequence: self.sequence,
        }];
        for (rid, o) in &self.overrides {
            out.push(ParsedVEvent {
                uid: self.uid.clone(),
                summary: o.summary.clone(),
                description: o.description.clone(),
                location: o.location.clone(),
                start: o.start,
                end: o.end,
                all_day: o.all_day,
                tzid: None,
                rrule_raw: None,
                exdates: Vec::new(),
                recurrence_id: Some(*rid),
                sequence: self.sequence,
            });
        }
        out
    }
}

/// Read a stored object back into a `Series`. Fails when there is no master component.
pub fn parse_series(ics: &str) -> AppResult<Series> {
    let parsed = parse_vevents_with_extra(ics);
    let (master, master_extra) = parsed
        .iter()
        .find(|(e, _)| e.recurrence_id.is_none())
        .cloned()
        .ok_or_else(|| AppError::CalDav("stored object has no master VEVENT".into()))?;
    let mut overrides = BTreeMap::new();
    for (ev, extra) in parsed.into_iter().filter(|(e, _)| e.uid == master.uid) {
        if let Some(rid) = ev.recurrence_id {
            overrides.insert(
                rid,
                SeriesEvent {
                    summary: ev.summary,
                    description: ev.description,
                    location: ev.location,
                    start: ev.start,
                    end: ev.end,
                    all_day: ev.all_day,
                    extra,
                },
            );
        }
    }
    Ok(Series {
        uid: master.uid,
        master: SeriesEvent {
            summary: master.summary,
            description: master.description,
            location: master.location,
            start: master.start,
            end: master.end,
            all_day: master.all_day,
            extra: master_extra,
        },
        rrule_raw: master.rrule_raw,
        exdates: master.exdates,
        overrides,
        sequence: master.sequence,
    })
}

// ---- Serialising ----

/// Fold a content line at 75 octets (RFC 5545 §3.1) without splitting UTF-8 sequences.
pub fn fold_ics_line(line: &str) -> String {
    const LIMIT: usize = 74;
    if line.len() <= LIMIT {
        return line.to_string();
    }
    let mut out = String::with_capacity(line.len() + line.len() / LIMIT * 3);
    let mut current = 0usize;
    for ch in line.chars() {
        let w = ch.len_utf8();
        if current + w > LIMIT {
            out.push_str("\r\n ");
            current = 1;
        }
        out.push(ch);
        current += w;
    }
    out
}

/// A date/date-time property in the value type of the series: `VALUE=DATE` for all-day,
/// `TZID=Europe/Luxembourg` local time for recurring timed series, UTC otherwise.
fn date_prop(name: &str, dt: DateTime<Utc>, all_day: bool, local: bool) -> String {
    if all_day {
        format!(
            "{name};VALUE=DATE:{}",
            dt.with_timezone(&Luxembourg).format("%Y%m%d")
        )
    } else if local {
        format!("{name};TZID={LUX_TZID}:{}", lux_local_string(dt))
    } else {
        format!("{name}:{}", dt.format("%Y%m%dT%H%M%SZ"))
    }
}

fn push_event_lines(
    lines: &mut Vec<String>,
    uid: &str,
    ev: &SeriesEvent,
    stamp: &str,
    sequence: u32,
    local: bool,
) {
    lines.push(format!("UID:{uid}"));
    lines.push(format!("DTSTAMP:{stamp}"));
    lines.push(format!("LAST-MODIFIED:{stamp}"));
    lines.push(format!("SEQUENCE:{sequence}"));
    lines.push(date_prop("DTSTART", ev.start, ev.all_day, local));
    lines.push(date_prop("DTEND", ev.end, ev.all_day, local));
    lines.push(format!("SUMMARY:{}", ical_escape(&ev.summary)));
    if let Some(d) = &ev.description {
        lines.push(format!("DESCRIPTION:{}", ical_escape(d)));
    }
    if let Some(l) = &ev.location {
        lines.push(format!("LOCATION:{}", ical_escape(l)));
    }
    for extra in &ev.extra {
        lines.extend(extra.split("\r\n").map(str::to_string));
    }
}

/// Serialise a series as one `VCALENDAR`: master (with `RRULE` / `EXDATE`s) then overrides.
pub fn build_series_ics(series: &Series) -> String {
    let stamp = Utc::now().format("%Y%m%dT%H%M%SZ").to_string();
    let local = series.is_recurring();
    let mut lines: Vec<String> = vec![
        "BEGIN:VCALENDAR".into(),
        "VERSION:2.0".into(),
        "PRODID:-//Oscar//Calendars//DE".into(),
        "CALSCALE:GREGORIAN".into(),
    ];
    // Recurring timed series are written in Luxembourg local time (`date_prop`).
    let uses_lux_tzid =
        local && (!series.master.all_day || series.overrides.values().any(|o| !o.all_day));
    if uses_lux_tzid {
        lines.extend(LUX_VTIMEZONE.iter().map(|l| l.to_string()));
    }
    lines.push("BEGIN:VEVENT".into());
    push_event_lines(
        &mut lines,
        &series.uid,
        &series.master,
        &stamp,
        series.sequence,
        local,
    );
    if let Some(rule) = &series.rrule_raw {
        lines.push(format!("RRULE:{rule}"));
        for ex in &series.exdates {
            lines.push(date_prop("EXDATE", *ex, series.master.all_day, true));
        }
    }
    lines.push("END:VEVENT".into());
    if series.is_recurring() {
        for (rid, o) in &series.overrides {
            lines.push("BEGIN:VEVENT".into());
            push_event_lines(&mut lines, &series.uid, o, &stamp, series.sequence, true);
            lines.push(date_prop(
                "RECURRENCE-ID",
                *rid,
                series.master.all_day,
                true,
            ));
            lines.push("END:VEVENT".into());
        }
    }
    lines.push("END:VCALENDAR".into());

    let mut out = String::new();
    for line in lines {
        out.push_str(&fold_ics_line(&line));
        out.push_str("\r\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utc(s: &str) -> DateTime<Utc> {
        s.parse().unwrap()
    }

    fn ev(start: &str, end: &str, all_day: bool) -> SeriesEvent {
        SeriesEvent {
            summary: "Übung".into(),
            description: None,
            location: Some("Wache 1".into()),
            start: utc(start),
            end: utc(end),
            all_day,
            extra: Vec::new(),
        }
    }

    #[test]
    fn single_timed_event_round_trips() {
        let s = Series::single(
            "abc-123".into(),
            ev("2026-03-10T09:00:00Z", "2026-03-10T11:30:00Z", false),
        );
        let ics = build_series_ics(&s);
        assert!(ics.contains("UID:abc-123\r\n"));
        assert!(ics.contains("DTSTART:20260310T090000Z\r\n"));
        assert!(ics.contains("DTEND:20260310T113000Z\r\n"));
        assert!(ics.contains("SUMMARY:Übung\r\n"));
        assert!(!ics.contains("RRULE"));
        let back = parse_series(&ics).unwrap();
        assert_eq!(back.master, s.master);
        let inst = expand_between(
            &ics,
            utc("2026-03-01T00:00:00Z"),
            utc("2026-04-01T00:00:00Z"),
        )
        .unwrap();
        assert_eq!(inst.len(), 1);
        assert_eq!(inst[0].instance_id(), "abc-123");
        assert!(inst[0].recurrence_id.is_none());
    }

    #[test]
    fn all_day_uses_luxembourg_dates() {
        // 23:30 UTC on the 10th is already the 11th in Luxembourg (CET).
        let start = luxembourg_midnight(utc("2026-03-10T23:30:00Z"));
        let s = Series::single(
            "day-1".into(),
            ev(
                &start.to_rfc3339(),
                &(start + Duration::days(1)).to_rfc3339(),
                true,
            ),
        );
        let ics = build_series_ics(&s);
        assert!(ics.contains("DTSTART;VALUE=DATE:20260311\r\n"));
        assert!(ics.contains("DTEND;VALUE=DATE:20260312\r\n"));
        let inst = expand_between(
            &ics,
            utc("2026-03-01T00:00:00Z"),
            utc("2026-04-01T00:00:00Z"),
        )
        .unwrap();
        assert_eq!(inst.len(), 1);
        assert!(inst[0].all_day);
        assert_eq!(inst[0].start, start);
    }

    #[test]
    fn rule_round_trips() {
        let rule = RecurrenceRule {
            freq: RecurrenceFreq::Weekly,
            interval: 2,
            by_weekday: vec![RecurrenceWeekday::Mo, RecurrenceWeekday::We],
            until: Some(utc("2026-12-31T22:59:59Z")),
            count: None,
        };
        let raw = rule.to_rrule(false);
        assert_eq!(
            raw,
            "FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,WE;UNTIL=20261231T225959Z"
        );
        assert_eq!(RecurrenceRule::parse(&raw).unwrap(), rule);
        let raw_all_day = rule.to_rrule(true);
        assert!(raw_all_day.ends_with("UNTIL=20261231"));
        let parsed = RecurrenceRule::parse(&raw_all_day).unwrap();
        assert_eq!(parsed.until.unwrap(), utc("2026-12-31T22:59:59Z"));
        assert!(RecurrenceRule::parse("FREQ=MONTHLY;BYMONTHDAY=1").is_none());
        assert!(RecurrenceRule::parse("FREQ=DAILY;COUNT=3").unwrap().count == Some(3));
    }

    #[test]
    fn weekly_series_keeps_local_time_across_dst() {
        // 09:00 Luxembourg on 2026-03-23 (CET) is 08:00Z; after 29 March (CEST) it is 07:00Z.
        let mut s = Series::single(
            "w-1".into(),
            ev("2026-03-23T08:00:00Z", "2026-03-23T09:00:00Z", false),
        );
        s.rrule_raw = Some("FREQ=WEEKLY;COUNT=3".into());
        let ics = build_series_ics(&s);
        assert!(ics.contains("DTSTART;TZID=Europe/Luxembourg:20260323T090000\r\n"));
        let inst = expand_between(
            &ics,
            utc("2026-03-01T00:00:00Z"),
            utc("2026-05-01T00:00:00Z"),
        )
        .unwrap();
        let starts: Vec<_> = inst.iter().map(|i| i.start.to_rfc3339()).collect();
        assert_eq!(
            starts,
            vec![
                "2026-03-23T08:00:00+00:00",
                "2026-03-30T07:00:00+00:00",
                "2026-04-06T07:00:00+00:00"
            ]
        );
        assert_eq!(inst[1].instance_id(), "w-1_20260330T070000Z");
        assert_eq!(inst[1].series_start, Some(utc("2026-03-23T08:00:00Z")));
    }

    #[test]
    fn exdates_and_overrides_replace_occurrences() {
        let mut s = Series::single(
            "d-1".into(),
            ev("2026-06-01T10:00:00Z", "2026-06-01T11:00:00Z", false),
        );
        s.rrule_raw = Some("FREQ=DAILY;COUNT=5".into());
        // Two EXDATE lines (2nd and 3rd), one override moving the 4th to the evening.
        s.exdates = vec![utc("2026-06-02T10:00:00Z"), utc("2026-06-03T10:00:00Z")];
        s.overrides.insert(
            utc("2026-06-04T10:00:00Z"),
            SeriesEvent {
                summary: "Verschoben".into(),
                ..ev("2026-06-04T18:00:00Z", "2026-06-04T19:00:00Z", false)
            },
        );
        let ics = build_series_ics(&s);
        assert_eq!(ics.matches("EXDATE;TZID=Europe/Luxembourg:").count(), 2);
        assert!(ics.contains("RECURRENCE-ID;TZID=Europe/Luxembourg:20260604T120000\r\n"));

        let inst = expand_between(
            &ics,
            utc("2026-05-01T00:00:00Z"),
            utc("2026-07-01T00:00:00Z"),
        )
        .unwrap();
        let summary: Vec<(String, String, bool)> = inst
            .iter()
            .map(|i| (i.start.to_rfc3339(), i.summary.clone(), i.is_exception))
            .collect();
        assert_eq!(
            summary,
            vec![
                (
                    "2026-06-01T10:00:00+00:00".to_string(),
                    "Übung".to_string(),
                    false
                ),
                (
                    "2026-06-04T18:00:00+00:00".to_string(),
                    "Verschoben".to_string(),
                    true
                ),
                (
                    "2026-06-05T10:00:00+00:00".to_string(),
                    "Übung".to_string(),
                    false
                ),
            ]
        );
        assert_eq!(inst[1].recurrence_id, Some(utc("2026-06-04T10:00:00Z")));

        let back = parse_series(&ics).unwrap();
        assert_eq!(back.exdates.len(), 2);
        assert_eq!(back.overrides.len(), 1);
        assert_eq!(
            back.instance_at(utc("2026-06-04T10:00:00Z"))
                .unwrap()
                .summary,
            "Verschoben"
        );
        assert!(back.instance_at(utc("2026-06-02T10:00:00Z")).is_none());
        assert_eq!(
            occurrences_before(&back.recurrence().unwrap(), utc("2026-06-04T10:00:00Z")),
            Some(3)
        );
    }

    #[test]
    fn override_moved_by_days_is_found_and_listed() {
        let mut s = Series::single(
            "m-1".into(),
            ev("2026-06-02T07:00:00Z", "2026-06-02T08:00:00Z", false),
        );
        s.rrule_raw = Some("FREQ=WEEKLY;COUNT=3".into());
        // Tuesday 9 June moved to Friday 12 June.
        s.overrides.insert(
            utc("2026-06-09T07:00:00Z"),
            SeriesEvent {
                summary: "Verlegt".into(),
                ..ev("2026-06-12T07:00:00Z", "2026-06-12T08:00:00Z", false)
            },
        );
        let found = s
            .instance_at(utc("2026-06-09T07:00:00Z"))
            .expect("moved override found");
        assert_eq!(found.summary, "Verlegt");
        assert!(found.is_exception);
        assert_eq!(found.start, utc("2026-06-12T07:00:00Z"));
        let back = parse_series(&build_series_ics(&s)).unwrap();
        let starts: Vec<_> = back
            .instances(utc("2026-06-01T00:00:00Z"), utc("2026-07-01T00:00:00Z"))
            .iter()
            .map(|i| i.start.to_rfc3339())
            .collect();
        assert_eq!(
            starts,
            vec![
                "2026-06-02T07:00:00+00:00",
                "2026-06-12T07:00:00+00:00",
                "2026-06-16T07:00:00+00:00"
            ]
        );
    }

    #[test]
    fn all_day_series_keeps_one_day_instances_across_dst() {
        // Daily all-day series over the 2026-03-29 spring-forward.
        let start = luxembourg_midnight(utc("2026-03-28T12:00:00Z"));
        let mut s = Series::single(
            "a-1".into(),
            ev(
                &start.to_rfc3339(),
                &(start + Duration::days(1)).to_rfc3339(),
                true,
            ),
        );
        s.rrule_raw = Some("FREQ=DAILY;COUNT=3".into());
        let inst = expand_between(
            &build_series_ics(&s),
            utc("2026-03-01T00:00:00Z"),
            utc("2026-04-30T00:00:00Z"),
        )
        .unwrap();
        assert_eq!(inst.len(), 3);
        for i in &inst {
            let days = (i.end.with_timezone(&Luxembourg).date_naive()
                - i.start.with_timezone(&Luxembourg).date_naive())
            .num_days();
            assert_eq!(days, 1, "instance {} spans {} days", i.start, days);
            assert_eq!(
                i.end,
                luxembourg_midnight(i.end),
                "end is a Luxembourg midnight"
            );
        }
    }

    #[test]
    fn wall_clock_shift_keeps_local_time_across_dst() {
        // 09:00 CET on 27 March moved to 30 March: still 09:00 local (CEST), i.e. 07:00Z.
        let from = utc("2026-03-27T08:00:00Z");
        let to = utc("2026-03-30T07:00:00Z");
        let delta = wall_clock_delta(from, to);
        assert_eq!(delta, Duration::days(3));
        assert_eq!(
            shift_wall_clock(utc("2026-03-20T08:00:00Z"), delta),
            utc("2026-03-23T08:00:00Z")
        );
        assert_eq!(shift_wall_clock(from, delta), to);
    }

    #[test]
    fn foreign_feed_with_valarm_and_multiple_exdates() {
        let ics = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Google Inc//Google Calendar 70.9054//EN\r\n\
BEGIN:VEVENT\r\nUID:g-1@google.com\r\nDTSTART;TZID=Europe/Berlin:20260520T100000\r\nDTEND;TZID=Europe/Berlin:20260520T110000\r\n\
RRULE:FREQ=WEEKLY;COUNT=4\r\nEXDATE;TZID=Europe/Berlin:20260527T100000\r\nEXDATE;TZID=Europe/Berlin:20260603T100000\r\n\
SUMMARY:Meeting with alarm\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-PT10M\r\nEND:VALARM\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let inst = expand_between(
            ics,
            utc("2026-05-01T00:00:00Z"),
            utc("2026-07-01T00:00:00Z"),
        )
        .unwrap();
        let starts: Vec<_> = inst.iter().map(|i| i.start.to_rfc3339()).collect();
        assert_eq!(
            starts,
            vec!["2026-05-20T08:00:00+00:00", "2026-06-10T08:00:00+00:00"]
        );
        assert_eq!(inst[0].summary, "Meeting with alarm");
    }

    const PHONE_EVENT: &str =
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Apple Inc.//iOS 26.0//EN\r\n\
BEGIN:VTIMEZONE\r\nTZID:Europe/Luxembourg\r\nEND:VTIMEZONE\r\n\
BEGIN:VEVENT\r\nUID:abc@phone\r\nDTSTAMP:20261020T080000Z\r\nCREATED:20261020T080000Z\r\n\
DTSTART;TZID=Europe/Luxembourg:20261102T100000\r\nDTEND;TZID=Europe/Luxembourg:20261102T110000\r\n\
SUMMARY:Übung\r\nCATEGORIES:Wache,Ausbildung\r\n\
ATTENDEE;CN=\"Max Muster\";PARTSTAT=ACCEPTED:mailto:max@example.\r\n com\r\n\
X-APPLE-TRAVEL-ADVISORY-BEHAVIOR:AUTOMATIC\r\n\
BEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-PT15M\r\nX-WR-ALARMUID:A1\r\nEND:VALARM\r\n\
END:VEVENT\r\nEND:VCALENDAR\r\n";

    #[test]
    fn unmanaged_lines_survive_parse_edit_and_build() {
        let mut series = parse_series(PHONE_EVENT).unwrap();
        assert_eq!(series.uid, "abc@phone");
        assert_eq!(
            series.master.extra,
            vec![
                "CREATED:20261020T080000Z".to_string(),
                "CATEGORIES:Wache,Ausbildung".to_string(),
                "ATTENDEE;CN=\"Max Muster\";PARTSTAT=ACCEPTED:mailto:max@example.com".to_string(),
                "X-APPLE-TRAVEL-ADVISORY-BEHAVIOR:AUTOMATIC".to_string(),
                "BEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-PT15M\r\nX-WR-ALARMUID:A1\r\nEND:VALARM"
                    .to_string(),
            ]
        );

        // An edit in Oscar replaces the managed fields only.
        series.master.summary = "Übung (verschoben)".into();
        series.sequence += 1;
        let ics = build_series_ics(&series);
        for line in [
            "SUMMARY:Übung (verschoben)\r\n",
            "CATEGORIES:Wache,Ausbildung\r\n",
            "X-APPLE-TRAVEL-ADVISORY-BEHAVIOR:AUTOMATIC\r\n",
            "BEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-PT15M\r\nX-WR-ALARMUID:A1\r\nEND:VALARM\r\n",
        ] {
            assert!(ics.contains(line), "missing {line:?} in\n{ics}");
        }
        assert_eq!(ics.matches("SUMMARY:").count(), 1);
        assert_eq!(ics.matches("DTSTAMP:").count(), 1);
        let again = parse_series(&ics).unwrap();
        assert_eq!(again.master.extra, series.master.extra);
        assert_eq!(again.master.summary, "Übung (verschoben)");
        // The VALARM is not mistaken for event data.
        assert_eq!(
            expand_between(
                &ics,
                utc("2026-11-01T00:00:00Z"),
                utc("2026-11-30T00:00:00Z")
            )
            .unwrap()
            .len(),
            1
        );
    }

    #[test]
    fn vtimezone_is_emitted_only_when_a_tzid_is_used() {
        let single = Series::single(
            "s-1".into(),
            ev("2026-03-10T09:00:00Z", "2026-03-10T10:00:00Z", false),
        );
        assert!(!build_series_ics(&single).contains("BEGIN:VTIMEZONE"));

        let mut weekly = single.clone();
        weekly.rrule_raw = Some("FREQ=WEEKLY;COUNT=3".into());
        let ics = build_series_ics(&weekly);
        assert!(ics.contains("DTSTART;TZID=Europe/Luxembourg:"));
        assert_eq!(ics.matches("BEGIN:VTIMEZONE").count(), 1);
        assert!(ics.contains("TZID:Europe/Luxembourg\r\n"));
        assert!(ics.find("BEGIN:VTIMEZONE") < ics.find("BEGIN:VEVENT"));

        let mut all_day = Series::single(
            "s-2".into(),
            ev("2026-03-09T23:00:00Z", "2026-03-10T23:00:00Z", true),
        );
        all_day.rrule_raw = Some("FREQ=WEEKLY;COUNT=3".into());
        assert!(!build_series_ics(&all_day).contains("BEGIN:VTIMEZONE"));
    }

    #[test]
    fn folds_long_lines_on_char_boundaries() {
        let long = format!("DESCRIPTION:{}", "ä".repeat(100));
        let folded = fold_ics_line(&long);
        for segment in folded.split("\r\n") {
            assert!(segment.len() <= 75, "segment too long: {}", segment.len());
        }
        assert_eq!(folded.replace("\r\n ", ""), long);
    }
}
