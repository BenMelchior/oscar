//! CSV rendering for the audit log export.
//!
//! Semicolon-separated with a UTF-8 BOM: Excel in German/Luxembourgish locales splits on `;` and
//! needs the BOM to read umlauts. Timestamps are local (Europe/Luxembourg).

use chrono_tz::Europe::Luxembourg;

use crate::services::auth::AuditLogListItem;

const DELIMITER: char = ';';

const HEADER: [&str; 9] = [
    "Zeitpunkt",
    "Benutzer",
    "Kürzel",
    "Benutzer-ID",
    "Aktion",
    "Ressourcentyp",
    "Ressourcen-ID",
    "IP-Adresse",
    "Details",
];

pub fn audit_logs_to_csv(items: &[AuditLogListItem]) -> String {
    let mut out = String::from('\u{feff}');
    push_row(&mut out, HEADER.iter().map(|h| h.to_string()));
    for item in items {
        let user = match (&item.user_display_name, item.user_id) {
            (Some(name), _) => name.clone(),
            (None, Some(_)) => String::new(),
            (None, None) => "System".to_string(),
        };
        push_row(
            &mut out,
            [
                item.created_at
                    .with_timezone(&Luxembourg)
                    .format("%Y-%m-%d %H:%M:%S")
                    .to_string(),
                user,
                item.user_handle.clone().unwrap_or_default(),
                item.user_id.map(|id| id.to_string()).unwrap_or_default(),
                item.action.clone(),
                item.resource_type.clone().unwrap_or_default(),
                item.resource_id
                    .map(|id| id.to_string())
                    .unwrap_or_default(),
                item.ip_address.clone().unwrap_or_default(),
                item.details
                    .as_ref()
                    .map(|d| d.to_string())
                    .unwrap_or_default(),
            ]
            .into_iter(),
        );
    }
    out
}

fn push_row(out: &mut String, cells: impl Iterator<Item = String>) {
    for (i, cell) in cells.enumerate() {
        if i > 0 {
            out.push(DELIMITER);
        }
        out.push_str(&escape_cell(&cell));
    }
    out.push_str("\r\n");
}

/// Quotes cells that need it and neutralises spreadsheet formulas: a cell starting with
/// `= + - @` (or a tab/CR) would be evaluated by Excel, so it gets a leading `'`.
fn escape_cell(cell: &str) -> String {
    let guarded = if cell.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{cell}")
    } else {
        cell.to_string()
    };
    if guarded.contains([DELIMITER, '"', '\n', '\r']) {
        format!("\"{}\"", guarded.replace('"', "\"\""))
    } else {
        guarded
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use serde_json::json;
    use uuid::Uuid;

    fn item() -> AuditLogListItem {
        AuditLogListItem {
            id: Uuid::nil(),
            user_id: None,
            user_handle: None,
            user_display_name: None,
            action: "login_success_code".to_string(),
            resource_type: None,
            resource_id: None,
            details: None,
            ip_address: Some("10.0.0.1".to_string()),
            // 12:30 UTC in summer = 14:30 in Luxembourg (CEST).
            created_at: chrono::Utc.with_ymd_and_hms(2026, 7, 1, 12, 30, 0).unwrap(),
        }
    }

    #[test]
    fn starts_with_bom_and_header() {
        let csv = audit_logs_to_csv(&[]);
        assert!(csv.starts_with('\u{feff}'));
        assert!(csv.contains("Zeitpunkt;Benutzer;Kürzel;"));
    }

    #[test]
    fn renders_local_time_and_system_user() {
        let csv = audit_logs_to_csv(&[item()]);
        let row = csv.lines().nth(1).unwrap();
        assert!(row.starts_with("2026-07-01 14:30:00;System;;;login_success_code;"));
        assert!(row.ends_with(";10.0.0.1;"));
    }

    #[test]
    fn quotes_details_json_and_escapes_quotes() {
        let mut entry = item();
        entry.details = Some(json!({ "note": "a;b" }));
        let csv = audit_logs_to_csv(&[entry]);
        assert!(csv.contains(r#""{""note"":""a;b""}""#));
    }

    #[test]
    fn neutralises_formula_cells() {
        assert_eq!(
            escape_cell("=HYPERLINK(\"x\")"),
            "\"'=HYPERLINK(\"\"x\"\")\""
        );
        assert_eq!(escape_cell("-1"), "'-1");
        assert_eq!(escape_cell("plain"), "plain");
    }
}
