use chrono::{DateTime, Utc};
use serde::Serialize;
use tokio::sync::broadcast;

use crate::services::alarm_responses::AlarmResponseCounts;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationRecipient {
    pub user_id: uuid::Uuid,
}

/// Wire shape of every SSE event: `eventType` is the snake_case variant name, every field is
/// camelCase — the shape `frontend/src/lib/api.ts` declares for `LiveStreamEvent`.
#[derive(Debug, Clone, Serialize)]
#[serde(
    tag = "eventType",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum NotificationMessage {
    InterventionCreated {
        alarm_id: uuid::Uuid,
        incident_number: String,
        keyword: Option<String>,
        resource_called: Option<String>,
        roster_id: Option<uuid::Uuid>,
        alarm_datetime: Option<DateTime<Utc>>,
        #[serde(skip_serializing)]
        recipients: Vec<NotificationRecipient>,
    },
    InternshipRequestCreated {
        request_id: uuid::Uuid,
        trainee_name: String,
        internship_name: String,
        #[serde(skip_serializing)]
        recipients: Vec<NotificationRecipient>,
    },
    InternshipRequestCompleted {
        request_id: uuid::Uuid,
        preceptor_name: String,
        internship_name: String,
        #[serde(skip_serializing)]
        recipients: Vec<NotificationRecipient>,
    },
    InternshipRequestRejected {
        request_id: uuid::Uuid,
        preceptor_name: String,
        internship_name: String,
        rejection_reason: Option<String>,
        #[serde(skip_serializing)]
        recipients: Vec<NotificationRecipient>,
    },
    MemberInternshipAssigned {
        member_internship_id: uuid::Uuid,
        internship_name: String,
        preceptor_name: String,
        preceptor_email: Option<String>,
        #[serde(skip_serializing)]
        recipients: Vec<NotificationRecipient>,
    },
    /// Counts only. Names an alarm, so it reaches `alarms:see_all` holders and, among other
    /// users with alarm visibility, only the alarm's `audience` (called-shift crew and backup
    /// group) — never someone the list endpoints would hide the alarm from.
    AlarmResponseUpdated {
        alarm_id: uuid::Uuid,
        incident_number: String,
        counts: AlarmResponseCounts,
        #[serde(skip_serializing)]
        audience: Vec<NotificationRecipient>,
    },
}

impl NotificationMessage {
    pub fn recipients(&self) -> &[NotificationRecipient] {
        match self {
            Self::InterventionCreated { recipients, .. }
            | Self::InternshipRequestCreated { recipients, .. }
            | Self::InternshipRequestCompleted { recipients, .. }
            | Self::InternshipRequestRejected { recipients, .. }
            | Self::MemberInternshipAssigned { recipients, .. } => recipients,
            Self::AlarmResponseUpdated { .. } => &[],
        }
    }

    /// Whether the stream delivers this event to `user_id`. Targeted events go to their
    /// recipients only; response counts go to `see_all` holders and to other users with alarm
    /// visibility only when they are in the alarm's audience.
    pub fn is_delivered_to(
        &self,
        user_id: uuid::Uuid,
        sees_all_alarms: bool,
        sees_alarms: bool,
    ) -> bool {
        match self {
            Self::AlarmResponseUpdated { audience, .. } => {
                sees_all_alarms
                    || (sees_alarms && audience.iter().any(|member| member.user_id == user_id))
            }
            _ => self
                .recipients()
                .iter()
                .any(|recipient| recipient.user_id == user_id),
        }
    }
}

#[derive(Clone)]
pub struct NotificationService {
    tx: broadcast::Sender<NotificationMessage>,
}

impl NotificationService {
    pub fn new(buffer: usize) -> Self {
        let (tx, _rx) = broadcast::channel(buffer.max(16));
        Self { tx }
    }

    pub fn notify(&self, message: NotificationMessage) {
        // Ignore lagging/no-subscriber send errors; this is a best-effort live stream.
        let _ = self.tx.send(message);
    }

    pub fn subscribe(&self) -> broadcast::Receiver<NotificationMessage> {
        self.tx.subscribe()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn response_update(audience: &[uuid::Uuid]) -> NotificationMessage {
        NotificationMessage::AlarmResponseUpdated {
            alarm_id: uuid::Uuid::nil(),
            incident_number: "2026-0001".into(),
            counts: AlarmResponseCounts {
                coming: 2,
                coming_later: 1,
                not_coming: 0,
                no_answer: 3,
                eligible: 6,
            },
            audience: audience
                .iter()
                .map(|&user_id| NotificationRecipient { user_id })
                .collect(),
        }
    }

    #[test]
    fn alarm_response_updated_serialises_camel_case_counts_without_audience() {
        let message = response_update(&[uuid::Uuid::from_u128(1)]);
        assert!(message.recipients().is_empty());
        let value = serde_json::to_value(&message).unwrap();
        assert_eq!(value["eventType"], json!("alarm_response_updated"));
        assert_eq!(value["alarmId"], json!(uuid::Uuid::nil().to_string()));
        assert_eq!(value["incidentNumber"], json!("2026-0001"));
        assert_eq!(value["counts"]["comingLater"], json!(1));
        assert_eq!(value["counts"]["noAnswer"], json!(3));
        assert!(value.get("alarm_id").is_none());
        assert!(value.get("audience").is_none());
    }

    #[test]
    fn alarm_response_updated_reaches_see_all_and_the_alarms_own_audience_only() {
        let member = uuid::Uuid::from_u128(1);
        let stranger = uuid::Uuid::from_u128(2);
        let message = response_update(&[member]);

        // see_all: every alarm
        assert!(message.is_delivered_to(stranger, true, true));
        // see_own / view_details: only an alarm whose crew or backup group they belong to
        assert!(message.is_delivered_to(member, false, true));
        assert!(!message.is_delivered_to(stranger, false, true));
        // no alarm visibility at all: nothing, even in the audience
        assert!(!message.is_delivered_to(member, false, false));
    }

    #[test]
    fn targeted_events_reach_their_recipients_only() {
        let recipient = uuid::Uuid::from_u128(1);
        let message = NotificationMessage::InternshipRequestCreated {
            request_id: uuid::Uuid::nil(),
            trainee_name: "Erika".into(),
            internship_name: "RS".into(),
            recipients: vec![NotificationRecipient { user_id: recipient }],
        };
        assert!(message.is_delivered_to(recipient, false, false));
        assert!(!message.is_delivered_to(uuid::Uuid::from_u128(2), true, true));
    }

    #[test]
    fn targeted_events_serialise_camel_case_fields() {
        let message = NotificationMessage::InterventionCreated {
            alarm_id: uuid::Uuid::nil(),
            incident_number: "2026-0001".into(),
            keyword: None,
            resource_called: Some("HLF 1".into()),
            roster_id: None,
            alarm_datetime: None,
            recipients: vec![NotificationRecipient {
                user_id: uuid::Uuid::nil(),
            }],
        };
        let value = serde_json::to_value(&message).unwrap();
        assert_eq!(value["eventType"], json!("intervention_created"));
        assert_eq!(value["alarmId"], json!(uuid::Uuid::nil().to_string()));
        assert_eq!(value["incidentNumber"], json!("2026-0001"));
        assert_eq!(value["resourceCalled"], json!("HLF 1"));
        // Subscribers learn only that an event was meant for them, never who else got it.
        assert!(value.get("recipients").is_none());
        assert!(value.get("alarm_id").is_none());
        assert!(value.get("incident_number").is_none());

        let message = NotificationMessage::MemberInternshipAssigned {
            member_internship_id: uuid::Uuid::nil(),
            internship_name: "RS".into(),
            preceptor_name: "Ben".into(),
            preceptor_email: None,
            recipients: Vec::new(),
        };
        let value = serde_json::to_value(&message).unwrap();
        assert_eq!(value["eventType"], json!("member_internship_assigned"));
        assert!(value.get("memberInternshipId").is_some());
        assert!(value.get("preceptorEmail").is_some());
        assert!(value.get("recipients").is_none());
    }
}
