//! Minimal iCalendar (RFC 5545) output for shift subscription feeds.
//! One event per time-contiguous block on the same unit (roster): span from earliest start to
//! latest end. SUMMARY is only the unit (Einsatzmittel) name; no DESCRIPTION.

use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::roster::{MyCurrentShiftResponse, UnitRosterUnit};

pub(crate) fn ical_escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace(';', "\\;")
        .replace(',', "\\,")
        .replace('\r', "")
        .replace('\n', "\\n")
}

/// Sort by start, then group: same unit and next shift starts no later than previous ends
/// (`start_next <= end_prev` — same rule as frontend `groupContiguousShiftBlocks`).
fn group_contiguous_shift_blocks(
    mut items: Vec<MyCurrentShiftResponse>,
) -> Vec<Vec<MyCurrentShiftResponse>> {
    items.sort_by_key(|item| item.shift.start_at);
    let mut blocks: Vec<Vec<MyCurrentShiftResponse>> = Vec::new();
    for item in items {
        let append_to_last = if let Some(block) = blocks.last() {
            if let Some(last) = block.last() {
                last.unit.id == item.unit.id && item.shift.start_at <= last.shift.end_at
            } else {
                false
            }
        } else {
            false
        };
        if append_to_last {
            blocks.last_mut().expect("just checked").push(item);
        } else {
            blocks.push(vec![item]);
        }
    }
    blocks
}

fn block_time_span(block: &[MyCurrentShiftResponse]) -> (DateTime<Utc>, DateTime<Utc>, Vec<Uuid>) {
    let start = block
        .iter()
        .map(|s| s.shift.start_at)
        .min()
        .expect("non-empty block");
    let end = block
        .iter()
        .map(|s| s.shift.end_at)
        .max()
        .expect("non-empty block");
    let ids: Vec<Uuid> = block.iter().map(|s| s.shift.id).collect();
    (start, end, ids)
}

fn merged_block_uid(ids: &[Uuid]) -> String {
    let mut parts: Vec<String> = ids.iter().map(|u| format!("{}", u.as_simple())).collect();
    parts.sort();
    format!("{}@oscar-shifts", parts.join("-"))
}

/// Build a `VCALENDAR` with one `VEVENT` per contiguous block (same unit, chained in time).
pub fn shifts_to_ics(shifts: &[MyCurrentShiftResponse]) -> String {
    let blocks = group_contiguous_shift_blocks(shifts.to_vec());

    let mut out = String::new();
    let stamp = Utc::now().format("%Y%m%dT%H%M%SZ");
    out.push_str("BEGIN:VCALENDAR\r\n");
    out.push_str("VERSION:2.0\r\n");
    out.push_str("PRODID:-//Oscar//Shift Calendar//DE\r\n");
    out.push_str("CALSCALE:GREGORIAN\r\n");
    out.push_str("X-WR-CALNAME:Oscar Schichten\r\n");

    for block in blocks {
        let unit: &UnitRosterUnit = &block[0].unit;
        let (start_at, end_at, shift_ids) = block_time_span(&block);
        let summary = ical_escape(&unit.name);
        let uid = merged_block_uid(&shift_ids);
        let dtstart = start_at.format("%Y%m%dT%H%M%SZ");
        let dtend = end_at.format("%Y%m%dT%H%M%SZ");

        out.push_str("BEGIN:VEVENT\r\n");
        out.push_str(&format!("UID:{uid}\r\n"));
        out.push_str(&format!("DTSTAMP:{stamp}\r\n"));
        out.push_str(&format!("DTSTART:{dtstart}\r\n"));
        out.push_str(&format!("DTEND:{dtend}\r\n"));
        out.push_str(&format!("SUMMARY:{summary}\r\n"));
        out.push_str("END:VEVENT\r\n");
    }

    out.push_str("END:VCALENDAR\r\n");
    out
}
