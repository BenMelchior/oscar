//! A person's rights over their own data: export (GDPR Art. 15 / 20) and erasure (Art. 17).

use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

use crate::error::{AppError, AppResult};

/// Shown wherever an erased account is still referenced (old rosters, responses).
pub const ERASED_USER_NAME: &str = "Gelöschter Benutzer";

pub struct UserDataService {
    pool: PgPool,
}

impl UserDataService {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Everything stored about `user_id`, as one JSON document. Secrets (token hashes, push
    /// tokens) are left out: they identify a device or session, not the person, and handing
    /// them out would make the export a credential.
    pub async fn export(&self, user_id: Uuid) -> AppResult<Value> {
        let document: Option<Value> = sqlx::query_scalar(
            r#"
            SELECT jsonb_build_object(
                'exportedAt', NOW(),
                'profile', (
                    SELECT jsonb_build_object(
                        'id', u.id, 'firstname', u.firstname, 'name', u.name, 'email', u.email,
                        'handle', u.handle, 'isActive', u.is_active, 'preferences', u.preferences,
                        'createdAt', u.created_at, 'updatedAt', u.updated_at,
                        'hasAvatar', EXISTS (SELECT 1 FROM user_profile_avatars a WHERE a.user_id = u.id)
                    ) FROM users u WHERE u.id = $1
                ),
                'groups', (
                    SELECT COALESCE(jsonb_agg(g.name ORDER BY g.name), '[]'::jsonb)
                    FROM user_groups ug JOIN groups g ON g.id = ug.group_id WHERE ug.user_id = $1
                ),
                'entities', (
                    SELECT COALESCE(jsonb_agg(e.name ORDER BY e.name), '[]'::jsonb)
                    FROM user_entities ue JOIN entities e ON e.id = ue.entity_id WHERE ue.user_id = $1
                ),
                'sessions', (
                    SELECT COALESCE(jsonb_agg(jsonb_build_object(
                        'createdAt', t.created_at, 'expiresAt', t.expires_at,
                        'usedAt', t.used_at, 'revokedAt', t.revoked_at) ORDER BY t.created_at), '[]'::jsonb)
                    FROM refresh_tokens t WHERE t.user_id = $1
                ),
                'loginRequests', (
                    SELECT COALESCE(jsonb_agg(jsonb_build_object(
                        'type', t.token_type, 'createdAt', t.created_at,
                        'expiresAt', t.expires_at, 'usedAt', t.used_at) ORDER BY t.created_at), '[]'::jsonb)
                    FROM auth_tokens t WHERE t.user_id = $1
                ),
                'devices', (
                    SELECT COALESCE(jsonb_agg(jsonb_build_object(
                        'platform', d.platform, 'appVersion', d.app_version, 'deviceName', d.device_name,
                        'createdAt', d.created_at, 'updatedAt', d.updated_at) ORDER BY d.created_at), '[]'::jsonb)
                    FROM user_push_tokens d WHERE d.user_id = $1
                ),
                'calendarAppPasswords', (
                    SELECT COALESCE(jsonb_agg(jsonb_build_object(
                        'name', c.name, 'createdAt', c.created_at, 'lastUsedAt', c.last_used_at,
                        'lastUsedIp', host(c.last_used_ip), 'revokedAt', c.revoked_at) ORDER BY c.created_at), '[]'::jsonb)
                    FROM caldav_app_passwords c WHERE c.user_id = $1
                ),
                'calendarFeed', (
                    SELECT jsonb_build_object('createdAt', f.created_at)
                    FROM user_calendar_feed_tokens f WHERE f.user_id = $1 LIMIT 1
                ),
                'homeAssistant', (
                    SELECT jsonb_build_object('createdAt', h.created_at, 'lastUsedAt', h.last_used_at)
                    FROM user_home_assistant_tokens h WHERE h.user_id = $1 LIMIT 1
                ),
                'interventionNotifications', (
                    SELECT COALESCE(jsonb_agg(jsonb_build_object(
                        'unit', un.name, 'push', s.push_enabled, 'frontend', s.frontend_enabled)
                        ORDER BY un.name), '[]'::jsonb)
                    FROM user_intervention_notification_subscriptions s
                    JOIN units un ON un.id = s.unit_id WHERE s.user_id = $1
                ),
                'shifts', (
                    SELECT COALESCE(jsonb_agg(jsonb_build_object(
                        'unit', un.name, 'startAt', rs.start_at, 'endAt', rs.end_at,
                        'position', ra.position_name, 'asProfessional', ra.as_professional,
                        'isBarracked', ra.is_barracked) ORDER BY rs.start_at), '[]'::jsonb)
                    FROM roster_assignments ra
                    JOIN roster_shifts rs ON rs.id = ra.roster_shift_id
                    JOIN units un ON un.id = rs.unit_id
                    WHERE ra.user_id = $1
                ),
                'alarmResponses', (
                    SELECT COALESCE(jsonb_agg(jsonb_build_object(
                        'incidentNumber', a.incident_number, 'alarmAt', a.alarm_datetime,
                        'keyword', a.keyword, 'answer', r.answer,
                        'createdAt', r.created_at, 'updatedAt', r.updated_at) ORDER BY r.created_at), '[]'::jsonb)
                    FROM alarm_responses r JOIN alarms a ON a.id = r.alarm_id WHERE r.user_id = $1
                ),
                'activities', (
                    SELECT COALESCE(jsonb_agg(jsonb_build_object(
                        'startAt', ac.start_at, 'endAt', ac.end_at, 'description', ac.description,
                        'state', p.state, 'source', p.source, 'updatedAt', p.updated_at)
                        ORDER BY ac.start_at), '[]'::jsonb)
                    FROM activity_participants p JOIN activities ac ON ac.id = p.activity_id
                    WHERE p.user_id = $1
                ),
                'internships', (
                    SELECT COALESCE(jsonb_agg(jsonb_build_object(
                        'startedAt', mi.started_at, 'completedAt', mi.completed_at, 'status', mi.status,
                        'requests', (
                            SELECT COALESCE(jsonb_agg(jsonb_build_object(
                                'status', q.status, 'captureMode', q.capture_mode,
                                'rejectionReason', q.rejection_reason,
                                'createdAt', q.created_at, 'completedAt', q.completed_at,
                                'evaluations', (
                                    SELECT COALESCE(jsonb_agg(jsonb_build_object(
                                        'evaluationPointId', ev.evaluation_point_id,
                                        'stars', ev.stars, 'comment', ev.comment)), '[]'::jsonb)
                                    FROM internship_preceptor_request_evaluations ev
                                    WHERE ev.request_id = q.id
                                )) ORDER BY q.created_at), '[]'::jsonb)
                            FROM internship_preceptor_requests q
                            WHERE q.member_internship_id = mi.id
                        )) ORDER BY mi.started_at), '[]'::jsonb)
                    FROM member_internships mi WHERE mi.user_id = $1
                ),
                'evaluationRequestsAsPreceptor', (
                    SELECT COALESCE(jsonb_agg(jsonb_build_object(
                        'status', q.status, 'captureMode', q.capture_mode,
                        'createdAt', q.created_at, 'completedAt', q.completed_at)
                        ORDER BY q.created_at), '[]'::jsonb)
                    FROM internship_preceptor_requests q WHERE q.preceptor_user_id = $1
                ),
                'auditLog', (
                    SELECT COALESCE(jsonb_agg(jsonb_build_object(
                        'action', l.action, 'resourceType', l.resource_type,
                        'ipAddress', host(l.ip_address), 'createdAt', l.created_at)
                        ORDER BY l.created_at), '[]'::jsonb)
                    FROM audit_logs l WHERE l.user_id = $1
                )
            )
            WHERE EXISTS (SELECT 1 FROM users WHERE id = $1 AND deleted_at IS NULL)
            "#,
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;

        document.ok_or(AppError::UserNotFound)
    }

    /// Remove a person's data. The `users` row stays as an anonymous placeholder (see
    /// migration 023) so shared records keep their counts; everything that says who the
    /// person was, how to reach them or how they were assessed is deleted.
    pub async fn erase(&self, user_id: Uuid) -> AppResult<()> {
        let mut tx = self.pool.begin().await?;

        let email: Option<Option<String>> = sqlx::query_scalar(
            "SELECT email FROM users WHERE id = $1 AND deleted_at IS NULL FOR UPDATE",
        )
        .bind(user_id)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(email) = email else {
            return Err(AppError::UserNotFound);
        };

        // Rows that only exist for this person. The last one removes the person's own
        // internships, and with them the evaluations written about them.
        for statement in [
            "DELETE FROM user_groups WHERE user_id = $1",
            "DELETE FROM user_entities WHERE user_id = $1",
            "DELETE FROM auth_tokens WHERE user_id = $1",
            "DELETE FROM email_change_requests WHERE user_id = $1",
            "DELETE FROM refresh_tokens WHERE user_id = $1",
            "DELETE FROM user_profile_avatars WHERE user_id = $1",
            "DELETE FROM user_calendar_feed_tokens WHERE user_id = $1",
            "DELETE FROM user_home_assistant_tokens WHERE user_id = $1",
            "DELETE FROM user_push_tokens WHERE user_id = $1",
            "DELETE FROM caldav_app_passwords WHERE user_id = $1",
            "DELETE FROM caldav_profile_tickets WHERE user_id = $1",
            "DELETE FROM user_intervention_notification_subscriptions WHERE user_id = $1",
            "DELETE FROM activity_survey_tokens WHERE user_id = $1",
            "DELETE FROM member_internships WHERE user_id = $1",
        ] {
            sqlx::query(statement)
                .bind(user_id)
                .execute(&mut *tx)
                .await?;
        }

        // Rejection reasons the person wrote as a preceptor are free text about a trainee
        // and stay; nothing else in those requests names the preceptor.

        if let Some(email) = email {
            sqlx::query("DELETE FROM auth_rate_limits WHERE email_lower = LOWER($1)")
                .bind(email)
                .execute(&mut *tx)
                .await?;
        }

        // What the person did and what was done to their account: the entries stay as a
        // trail, without IP, details (emails, device names, reasons) or the account link.
        sqlx::query(
            "UPDATE audit_logs SET ip_address = NULL, details = NULL \
             WHERE user_id = $1 OR (resource_type = 'user' AND resource_id = $1)",
        )
        .bind(user_id)
        .execute(&mut *tx)
        .await?;

        // A handle starting with a digit can never be a roster handle (4 letters + 2 digits),
        // so a later import of the same person creates a fresh account instead of reviving this.
        let placeholder = format!(
            "0{}",
            Uuid::new_v4().simple().to_string()[..5].to_uppercase()
        );
        sqlx::query(
            "UPDATE users SET firstname = NULL, name = $2, email = NULL, handle = $3, \
             is_active = false, preferences = '{}'::jsonb, deleted_at = NOW(), updated_at = NOW() \
             WHERE id = $1",
        )
        .bind(user_id)
        .bind(ERASED_USER_NAME)
        .bind(placeholder)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support;

    #[tokio::test]
    async fn export_then_erase_leaves_an_anonymous_placeholder() {
        let Some(pool) = test_support::pool().await else {
            return;
        };
        let service = UserDataService::new(pool.clone());
        let (group_id, user_id) = test_support::group_with_member(&pool).await;
        let email = format!("{}@export.invalid", test_support::unique_name("erase"));
        sqlx::query("UPDATE users SET email = $2 WHERE id = $1")
            .bind(user_id)
            .bind(&email)
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO user_push_tokens (user_id, push_token, platform, app_version, device_name) \
             VALUES ($1, $2, 'ios', '1.0', 'iPhone von Test')",
        )
        .bind(user_id)
        .bind(test_support::unique_name("push"))
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO audit_logs (user_id, action, details, ip_address) \
             VALUES ($1, 'erase.test', '{\"email\": \"x\"}', '192.0.2.7')",
        )
        .bind(user_id)
        .execute(&pool)
        .await
        .unwrap();

        let export = service.export(user_id).await.unwrap();
        assert_eq!(export["profile"]["email"], email.as_str());
        assert_eq!(export["groups"].as_array().unwrap().len(), 1);
        assert_eq!(export["devices"][0]["deviceName"], "iPhone von Test");
        assert_eq!(export["auditLog"][0]["ipAddress"], "192.0.2.7");
        // No credential in the export.
        assert!(!export.to_string().contains("push_token"));
        assert!(export["devices"][0].get("pushToken").is_none());

        service.erase(user_id).await.unwrap();

        let (firstname, name, stored_email, handle, is_active, deleted): (
            Option<String>,
            Option<String>,
            Option<String>,
            String,
            bool,
            bool,
        ) = sqlx::query_as(
            "SELECT firstname, name, email, handle, is_active, deleted_at IS NOT NULL \
             FROM users WHERE id = $1",
        )
        .bind(user_id)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(firstname, None);
        assert_eq!(name.as_deref(), Some(ERASED_USER_NAME));
        assert_eq!(stored_email, None);
        assert!(handle.starts_with('0'));
        assert!(!is_active && deleted);

        let leftovers: i64 = sqlx::query_scalar(
            "SELECT (SELECT COUNT(*) FROM user_groups WHERE user_id = $1) \
                  + (SELECT COUNT(*) FROM user_push_tokens WHERE user_id = $1) \
                  + (SELECT COUNT(*) FROM audit_logs WHERE user_id = $1 \
                        AND (details IS NOT NULL OR ip_address IS NOT NULL))",
        )
        .bind(user_id)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(leftovers, 0);

        // Erased accounts cannot be exported or erased again.
        assert!(matches!(
            service.export(user_id).await,
            Err(AppError::UserNotFound)
        ));
        assert!(matches!(
            service.erase(user_id).await,
            Err(AppError::UserNotFound)
        ));

        sqlx::query("DELETE FROM audit_logs WHERE user_id = $1")
            .bind(user_id)
            .execute(&pool)
            .await
            .unwrap();
        test_support::delete_group_with_member(&pool, group_id, user_id).await;
    }
}
