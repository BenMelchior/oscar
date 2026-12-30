//! Per-roster intervention notification subscriptions for chefs de section.

use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

use crate::error::{AppError, AppResult};

pub const SUBSCRIBE_INTERVENTIONS_PERMISSION: &str = "alarms:subscribe_interventions";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitInterventionNotificationSubscription {
    pub unit_id: Uuid,
    pub unit_name: String,
    pub vehicle_name: Option<String>,
    pub push_enabled: bool,
    pub frontend_enabled: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InterventionNotificationSettingsResponse {
    pub primary_entity_name: Option<String>,
    pub units: Vec<UnitInterventionNotificationSubscription>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PatchInterventionNotificationSubscription {
    pub unit_id: Uuid,
    pub push_enabled: bool,
    pub frontend_enabled: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PatchInterventionNotificationSettingsRequest {
    pub subscriptions: Vec<PatchInterventionNotificationSubscription>,
}

#[derive(Debug, Clone)]
pub struct InterventionNotificationRecipients {
    pub push_user_ids: Vec<Uuid>,
    pub frontend_user_ids: Vec<Uuid>,
}

#[derive(Clone)]
pub struct InterventionNotificationService {
    pool: PgPool,
}

impl InterventionNotificationService {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn get_settings(
        &self,
        user_id: Uuid,
    ) -> AppResult<InterventionNotificationSettingsResponse> {
        let primary_entity_name: Option<String> =
            sqlx::query_scalar("SELECT name FROM entities WHERE is_primary = true LIMIT 1")
                .fetch_optional(&self.pool)
                .await?;

        #[derive(sqlx::FromRow)]
        struct UnitRow {
            unit_id: Uuid,
            unit_name: String,
            vehicle_name: Option<String>,
            push_enabled: Option<bool>,
            frontend_enabled: Option<bool>,
        }

        let rows = sqlx::query_as::<_, UnitRow>(
            r#"
            SELECT
                u.id AS unit_id,
                u.name AS unit_name,
                u.vehicle_name,
                s.push_enabled,
                s.frontend_enabled
            FROM units u
            JOIN entities e ON e.id = u.entity_id AND e.is_primary = true
            LEFT JOIN user_intervention_notification_subscriptions s
                ON s.unit_id = u.id AND s.user_id = $1
            -- Subscriber fan-out needs a roster shift, which manual vehicles never have.
            WHERE u.source = 'roster'
            ORDER BY u.name
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;

        let units = rows
            .into_iter()
            .map(|row| UnitInterventionNotificationSubscription {
                unit_id: row.unit_id,
                unit_name: row.unit_name,
                vehicle_name: row.vehicle_name,
                push_enabled: row.push_enabled.unwrap_or(false),
                frontend_enabled: row.frontend_enabled.unwrap_or(false),
            })
            .collect();

        Ok(InterventionNotificationSettingsResponse {
            primary_entity_name,
            units,
        })
    }

    pub async fn patch_settings(
        &self,
        user_id: Uuid,
        patch: &PatchInterventionNotificationSettingsRequest,
    ) -> AppResult<InterventionNotificationSettingsResponse> {
        let allowed_unit_ids: Vec<Uuid> = sqlx::query_scalar(
            r#"
            SELECT u.id
            FROM units u
            JOIN entities e ON e.id = u.entity_id AND e.is_primary = true
            WHERE u.source = 'roster'
            "#,
        )
        .fetch_all(&self.pool)
        .await?;

        let allowed: std::collections::HashSet<Uuid> = allowed_unit_ids.into_iter().collect();

        for sub in &patch.subscriptions {
            if !allowed.contains(&sub.unit_id) {
                return Err(AppError::Validation(
                    "Subscription unit is not part of the primary entity.".to_string(),
                ));
            }

            sqlx::query(
                r#"
                INSERT INTO user_intervention_notification_subscriptions (
                    user_id, unit_id, push_enabled, frontend_enabled
                )
                VALUES ($1, $2, $3, $4)
                ON CONFLICT (user_id, unit_id) DO UPDATE SET
                    push_enabled = EXCLUDED.push_enabled,
                    frontend_enabled = EXCLUDED.frontend_enabled,
                    updated_at = NOW()
                "#,
            )
            .bind(user_id)
            .bind(sub.unit_id)
            .bind(sub.push_enabled)
            .bind(sub.frontend_enabled)
            .execute(&self.pool)
            .await?;
        }

        self.get_settings(user_id).await
    }

    pub async fn resolve_recipients_for_roster_shift(
        &self,
        roster_shift_id: Uuid,
    ) -> AppResult<InterventionNotificationRecipients> {
        let unit_id: Option<Uuid> =
            sqlx::query_scalar("SELECT unit_id FROM roster_shifts WHERE id = $1")
                .bind(roster_shift_id)
                .fetch_optional(&self.pool)
                .await?;

        let Some(unit_id) = unit_id else {
            return Ok(InterventionNotificationRecipients {
                push_user_ids: Vec::new(),
                frontend_user_ids: Vec::new(),
            });
        };

        self.resolve_recipients_for_unit(unit_id).await
    }

    pub async fn resolve_recipients_for_unit(
        &self,
        unit_id: Uuid,
    ) -> AppResult<InterventionNotificationRecipients> {
        #[derive(sqlx::FromRow)]
        struct SubscriberRow {
            user_id: Uuid,
            push_enabled: bool,
            frontend_enabled: bool,
        }

        let subscribers = sqlx::query_as::<_, SubscriberRow>(
            r#"
            SELECT DISTINCT
                s.user_id,
                s.push_enabled,
                s.frontend_enabled
            FROM user_intervention_notification_subscriptions s
            JOIN users u ON u.id = s.user_id AND u.is_active = true
            JOIN user_groups ug ON ug.user_id = s.user_id
            JOIN group_roles gr ON gr.group_id = ug.group_id
            JOIN role_permissions rp ON rp.role_id = gr.role_id
            JOIN permissions p ON p.id = rp.permission_id
            WHERE s.unit_id = $1
              AND p.name = $2
              AND (s.push_enabled OR s.frontend_enabled)
            "#,
        )
        .bind(unit_id)
        .bind(SUBSCRIBE_INTERVENTIONS_PERMISSION)
        .fetch_all(&self.pool)
        .await?;

        let mut push_user_ids = Vec::new();
        let mut frontend_user_ids = Vec::new();

        for row in subscribers {
            if row.push_enabled {
                push_user_ids.push(row.user_id);
            }
            if row.frontend_enabled {
                frontend_user_ids.push(row.user_id);
            }
        }

        push_user_ids.sort_unstable();
        push_user_ids.dedup();
        frontend_user_ids.sort_unstable();
        frontend_user_ids.dedup();

        Ok(InterventionNotificationRecipients {
            push_user_ids,
            frontend_user_ids,
        })
    }
}
