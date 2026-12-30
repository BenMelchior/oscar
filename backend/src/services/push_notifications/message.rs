//! Provider-independent push payloads.
//!
//! A [`PushMessage`] is what the rest of the backend builds; `apns.rs` and
//! `fcm.rs` turn it into the provider's wire format. `data` is a flat
//! string→string map because FCM only accepts string values in `data` and the
//! apps read the same keys from both providers (`type`, `targetScreen`,
//! `alarmId`, …).

use std::collections::BTreeMap;

use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushMessage {
    pub title: String,
    pub body: String,
    pub data: BTreeMap<String, String>,
}

impl PushMessage {
    fn new(title: &str, body: String, kind: &str, target_screen: &str) -> Self {
        let mut data = BTreeMap::new();
        data.insert("type".to_string(), kind.to_string());
        data.insert("targetScreen".to_string(), target_screen.to_string());
        Self {
            title: title.to_string(),
            body,
            data,
        }
    }

    fn with(mut self, key: &str, value: impl ToString) -> Self {
        self.data.insert(key.to_string(), value.to_string());
        self
    }

    /// The wire form: title prefixed with the instance name (`"Oscar: Neuer Einsatz"`) and
    /// `instanceId` / `instanceName` in `data`, so a phone signed in to several Oscar
    /// backends can attribute the push. Applied once by the dispatcher, never by the
    /// constructors, which keep the bare title.
    pub fn stamped(&self, instance_id: Uuid, instance_name: &str) -> PushMessage {
        let mut data = self.data.clone();
        data.insert("instanceId".to_string(), instance_id.to_string());
        data.insert("instanceName".to_string(), instance_name.to_string());
        PushMessage {
            title: format!("{instance_name}: {}", self.title),
            body: self.body.clone(),
            data,
        }
    }

    /// "Testbenachrichtigung senden" in the app settings.
    pub fn test() -> Self {
        Self::new(
            "Testbenachrichtigung",
            "Push-Benachrichtigungen funktionieren.".to_string(),
            "test_notification",
            "Interventions",
        )
    }

    pub fn intervention_created(
        incident_number: &str,
        keyword: Option<&str>,
        resource_called: Option<&str>,
        alarm_id: Uuid,
    ) -> Self {
        let keyword_label = keyword.unwrap_or("Einsatz").trim();
        let roster_label = resource_called.unwrap_or("").trim();
        let body = if roster_label.is_empty() {
            format!("{keyword_label} · {incident_number}")
        } else {
            format!("{keyword_label} · {roster_label} · {incident_number}")
        };
        Self::new(
            "Neuer Einsatz",
            body,
            "intervention_created",
            "InterventionDetail",
        )
        .with("alarmId", alarm_id)
        .with("incidentNumber", incident_number)
    }

    /// Backup group asked to respond to a new alarm; opens the response screen.
    pub fn alarm_backup_requested(
        incident_number: &str,
        keyword: Option<&str>,
        unit_name: &str,
        alarm_id: Uuid,
    ) -> Self {
        let keyword_label = keyword
            .map(str::trim)
            .filter(|k| !k.is_empty())
            .unwrap_or("Einsatz");
        let unit_label = unit_name.trim();
        let body = if unit_label.is_empty() {
            format!("{keyword_label} · {incident_number} — bitte Rückmeldung geben.")
        } else {
            format!("{keyword_label} · {unit_label} · {incident_number} — bitte Rückmeldung geben.")
        };
        Self::new(
            "Verstärkung angefordert",
            body,
            "alarm_backup_requested",
            "AlarmResponse",
        )
        .with("alarmId", alarm_id)
        .with("incidentNumber", incident_number)
    }

    pub fn internship_request_created(internship_name: &str, request_id: Uuid) -> Self {
        // No person's name in a push: it passes through Apple's and Google's servers and shows
        // on the lock screen.
        Self::new(
            "Neue Praktikumsanfrage",
            format!("Neue Bewertungsanfrage fuer \"{internship_name}\"."),
            "internship_request_created",
            "Internship",
        )
        .with("requestId", request_id)
    }

    pub fn internship_request_completed(internship_name: &str, request_id: Uuid) -> Self {
        Self::new(
            "Bewertungsanfrage genehmigt",
            format!("Deine Bewertungsanfrage fuer \"{internship_name}\" wurde genehmigt."),
            "internship_request_completed",
            "Internship",
        )
        .with("requestId", request_id)
    }

    pub fn internship_request_rejected(internship_name: &str, request_id: Uuid) -> Self {
        Self::new(
            "Bewertungsanfrage abgelehnt",
            format!("Deine Bewertungsanfrage fuer \"{internship_name}\" wurde abgelehnt."),
            "internship_request_rejected",
            "Internship",
        )
        .with("requestId", request_id)
    }

    pub fn member_internship_assigned(internship_name: &str, member_internship_id: Uuid) -> Self {
        Self::new(
            "Neues Praktikum",
            format!("Dir wurde das Praktikum \"{internship_name}\" zugewiesen."),
            "member_internship_assigned",
            "Internship",
        )
        .with("memberInternshipId", member_internship_id)
    }

    /// Attendance survey opened; `label` is "{Kategorie} · {Datum}".
    pub fn activity_survey_opened(label: &str, group_name: &str, activity_id: Uuid) -> Self {
        Self::new(
            "Umfrage",
            format!("{label} — bitte an- oder abmelden."),
            "activity_survey_opened",
            "ActivitySurvey",
        )
        .with("activityId", activity_id)
        .with("groupName", group_name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_message_matches_legacy_texts() {
        let msg = PushMessage::test();
        assert_eq!(msg.title, "Testbenachrichtigung");
        assert_eq!(msg.body, "Push-Benachrichtigungen funktionieren.");
        assert_eq!(msg.data["type"], "test_notification");
        assert_eq!(msg.data["targetScreen"], "Interventions");
        assert_eq!(msg.data.len(), 2);
    }

    #[test]
    fn intervention_body_without_roster_label() {
        let id = Uuid::nil();
        let msg = PushMessage::intervention_created("2025-0042", Some("Brand"), None, id);
        assert_eq!(msg.body, "Brand · 2025-0042");
        assert_eq!(msg.data["alarmId"], id.to_string());
        assert_eq!(msg.data["incidentNumber"], "2025-0042");
        assert_eq!(msg.data["targetScreen"], "InterventionDetail");
    }

    #[test]
    fn intervention_body_with_roster_label_and_default_keyword() {
        let msg = PushMessage::intervention_created("7", None, Some("  HLF 1 "), Uuid::nil());
        assert_eq!(msg.body, "Einsatz · HLF 1 · 7");
        // Blank roster label counts as absent.
        let msg = PushMessage::intervention_created("7", Some("TH"), Some("   "), Uuid::nil());
        assert_eq!(msg.body, "TH · 7");
    }

    #[test]
    fn alarm_backup_requested_targets_response_screen() {
        let id = Uuid::nil();
        let msg = PushMessage::alarm_backup_requested("2025-0042", Some("Brand"), " HLF 1 ", id);
        assert_eq!(msg.title, "Verstärkung angefordert");
        assert_eq!(
            msg.body,
            "Brand · HLF 1 · 2025-0042 — bitte Rückmeldung geben."
        );
        assert_eq!(msg.data["type"], "alarm_backup_requested");
        assert_eq!(msg.data["targetScreen"], "AlarmResponse");
        assert_eq!(msg.data["alarmId"], id.to_string());
        assert_eq!(msg.data["incidentNumber"], "2025-0042");
        assert_eq!(msg.data.len(), 4);

        // Blank keyword falls back to "Einsatz"; a blank unit drops its segment.
        let msg = PushMessage::alarm_backup_requested("7", Some("  "), "", id);
        assert_eq!(msg.body, "Einsatz · 7 — bitte Rückmeldung geben.");
        let msg = PushMessage::alarm_backup_requested("7", None, "RTW 2", id);
        assert_eq!(msg.body, "Einsatz · RTW 2 · 7 — bitte Rückmeldung geben.");
    }

    #[test]
    fn internship_messages_keep_legacy_strings() {
        let id = Uuid::nil();
        let created = PushMessage::internship_request_created("RS", id);
        assert_eq!(created.title, "Neue Praktikumsanfrage");
        assert_eq!(created.body, "Neue Bewertungsanfrage fuer \"RS\".");
        assert_eq!(created.data["requestId"], id.to_string());
        assert_eq!(created.data["targetScreen"], "Internship");

        let completed = PushMessage::internship_request_completed("RS", id);
        assert_eq!(completed.title, "Bewertungsanfrage genehmigt");
        assert_eq!(
            completed.body,
            "Deine Bewertungsanfrage fuer \"RS\" wurde genehmigt."
        );

        let rejected = PushMessage::internship_request_rejected("RS", id);
        assert_eq!(rejected.title, "Bewertungsanfrage abgelehnt");
        assert_eq!(
            rejected.body,
            "Deine Bewertungsanfrage fuer \"RS\" wurde abgelehnt."
        );

        let assigned = PushMessage::member_internship_assigned("RS", id);
        assert_eq!(assigned.title, "Neues Praktikum");
        assert_eq!(assigned.body, "Dir wurde das Praktikum \"RS\" zugewiesen.");
        assert_eq!(assigned.data["memberInternshipId"], id.to_string());
    }

    #[test]
    fn activity_survey_opened_targets_survey_screen() {
        let id = Uuid::nil();
        let msg =
            PushMessage::activity_survey_opened("Schulung · Mi, 12.11.2026 19:00", "Zug 1", id);
        assert_eq!(msg.title, "Umfrage");
        assert_eq!(
            msg.body,
            "Schulung · Mi, 12.11.2026 19:00 — bitte an- oder abmelden."
        );
        assert_eq!(msg.data["type"], "activity_survey_opened");
        assert_eq!(msg.data["targetScreen"], "ActivitySurvey");
        assert_eq!(msg.data["activityId"], id.to_string());
        assert_eq!(msg.data["groupName"], "Zug 1");
    }

    #[test]
    fn stamped_prefixes_title_and_adds_instance_keys() {
        let id = Uuid::new_v4();
        let bare = PushMessage::intervention_created("2025-0042", Some("Brand"), None, Uuid::nil());
        let msg = bare.stamped(id, "Feuerwehr B");
        assert_eq!(msg.title, "Feuerwehr B: Neuer Einsatz");
        assert_eq!(msg.body, bare.body);
        assert_eq!(msg.data["instanceId"], id.to_string());
        assert_eq!(msg.data["instanceName"], "Feuerwehr B");
        assert_eq!(msg.data["type"], "intervention_created");
        assert_eq!(msg.data["alarmId"], Uuid::nil().to_string());
        assert_eq!(msg.data.len(), bare.data.len() + 2);
        // The default instance name reproduces the legacy titles.
        assert_eq!(
            PushMessage::test().stamped(id, "Oscar").title,
            "Oscar: Testbenachrichtigung"
        );
    }

    /// FCM rejects non-string `data` values, so the JSON form must be all strings.
    #[test]
    fn every_data_value_serialises_as_a_string() {
        let msg = PushMessage::intervention_created("1", Some("x"), Some("y"), Uuid::new_v4());
        let json = serde_json::to_value(&msg.data).expect("serialise data");
        let object = json.as_object().expect("object");
        assert!(!object.is_empty());
        assert!(object.values().all(|v| v.is_string()));
    }
}
