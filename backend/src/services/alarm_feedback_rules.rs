//! Keyword rules for alarm responses (Rückmeldung): an alarm word plus the units it applies to.
//! When an alarm resolves to a shift of one of those units and its keyword matches, the unit's
//! backup group is asked regardless of the shift status (see
//! `AlarmResponseService::resolve_backup_alert`). Managed under `alarm_feedback_rules:manage`.
//!
//! Matching is exact after trimming, collapsing inner whitespace and ignoring case; keywords are
//! stored in that normalized form and compared with `LOWER()` on both sides.

use std::collections::BTreeSet;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

use crate::error::{AppError, AppResult};

pub const PERMISSION_MANAGE: &str = "alarm_feedback_rules:manage";

const MAX_KEYWORD_LEN: usize = 100;
const MSG_RULE_NOT_FOUND: &str = "Regel nicht gefunden";
const MSG_KEYWORD_TAKEN: &str = "Für dieses Stichwort gibt es bereits eine Regel";

/// Trim and collapse inner whitespace runs to one space. Case is kept for display; comparisons
/// use `LOWER()`.
pub fn normalize_keyword(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct AlarmFeedbackRuleUnit {
    pub id: Uuid,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlarmFeedbackRule {
    pub id: Uuid,
    pub keyword: String,
    pub is_active: bool,
    pub units: Vec<AlarmFeedbackRuleUnit>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateAlarmFeedbackRuleRequest {
    pub keyword: String,
    pub unit_ids: Vec<Uuid>,
    #[serde(default)]
    pub is_active: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpdateAlarmFeedbackRuleRequest {
    #[serde(default)]
    pub keyword: Option<String>,
    #[serde(default)]
    pub unit_ids: Option<Vec<Uuid>>,
    #[serde(default)]
    pub is_active: Option<bool>,
}

#[derive(Debug, sqlx::FromRow)]
struct RuleRow {
    id: Uuid,
    keyword: String,
    is_active: bool,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(Debug, sqlx::FromRow)]
struct RuleUnitRow {
    rule_id: Uuid,
    id: Uuid,
    name: String,
}

fn validate_keyword(value: &str) -> AppResult<String> {
    let keyword = normalize_keyword(value);
    if keyword.is_empty() {
        return Err(AppError::Validation(
            "Stichwort darf nicht leer sein".into(),
        ));
    }
    if keyword.chars().count() > MAX_KEYWORD_LEN {
        return Err(AppError::Validation(format!(
            "Stichwort darf höchstens {MAX_KEYWORD_LEN} Zeichen lang sein"
        )));
    }
    Ok(keyword)
}

fn dedup_unit_ids(unit_ids: &[Uuid]) -> AppResult<Vec<Uuid>> {
    let ids: Vec<Uuid> = unit_ids
        .iter()
        .copied()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if ids.is_empty() {
        return Err(AppError::Validation(
            "Mindestens eine Einheit auswählen".into(),
        ));
    }
    Ok(ids)
}

/// Unique-index (23505) or FK (23503) violations from a concurrent write become a 409 instead of
/// leaking as a 500; everything else passes through.
fn constraint_conflict(error: sqlx::Error, message: &str) -> AppError {
    if let sqlx::Error::Database(db) = &error {
        if matches!(db.code().as_deref(), Some("23505") | Some("23503")) {
            return AppError::Conflict(message.to_string());
        }
    }
    AppError::Database(error)
}

#[derive(Clone)]
pub struct AlarmFeedbackRuleService {
    pool: PgPool,
}

impl AlarmFeedbackRuleService {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn list(&self) -> AppResult<Vec<AlarmFeedbackRule>> {
        let rows = sqlx::query_as::<_, RuleRow>(
            r#"
            SELECT id, keyword, is_active, created_at, updated_at
            FROM alarm_feedback_rules
            ORDER BY LOWER(keyword)
            "#,
        )
        .fetch_all(&self.pool)
        .await?;
        let ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
        let units = self.units_for(&ids).await?;
        Ok(rows
            .into_iter()
            .map(|row| Self::assemble(row, &units))
            .collect())
    }

    pub async fn get(&self, id: Uuid) -> AppResult<AlarmFeedbackRule> {
        let row = sqlx::query_as::<_, RuleRow>(
            r#"
            SELECT id, keyword, is_active, created_at, updated_at
            FROM alarm_feedback_rules WHERE id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| AppError::NotFound(MSG_RULE_NOT_FOUND.into()))?;
        let units = self.units_for(&[id]).await?;
        Ok(Self::assemble(row, &units))
    }

    pub async fn create(
        &self,
        req: &CreateAlarmFeedbackRuleRequest,
    ) -> AppResult<AlarmFeedbackRule> {
        let keyword = validate_keyword(&req.keyword)?;
        let unit_ids = dedup_unit_ids(&req.unit_ids)?;
        self.require_units_exist(&unit_ids).await?;
        if self.keyword_taken(&keyword, None).await? {
            return Err(AppError::Conflict(MSG_KEYWORD_TAKEN.into()));
        }

        let mut tx = self.pool.begin().await?;
        let id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO alarm_feedback_rules (keyword, is_active)
            VALUES ($1, $2)
            RETURNING id
            "#,
        )
        .bind(&keyword)
        .bind(req.is_active.unwrap_or(true))
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| constraint_conflict(e, MSG_KEYWORD_TAKEN))?;
        Self::replace_units(&mut tx, id, &unit_ids).await?;
        tx.commit().await?;

        self.get(id).await
    }

    pub async fn update(
        &self,
        id: Uuid,
        req: &UpdateAlarmFeedbackRuleRequest,
    ) -> AppResult<AlarmFeedbackRule> {
        let current = self.get(id).await?;
        let keyword = match &req.keyword {
            Some(keyword) => validate_keyword(keyword)?,
            None => current.keyword.clone(),
        };
        if keyword.to_lowercase() != current.keyword.to_lowercase()
            && self.keyword_taken(&keyword, Some(id)).await?
        {
            return Err(AppError::Conflict(MSG_KEYWORD_TAKEN.into()));
        }
        let unit_ids = match &req.unit_ids {
            Some(ids) => {
                let ids = dedup_unit_ids(ids)?;
                self.require_units_exist(&ids).await?;
                Some(ids)
            }
            None => None,
        };

        let mut tx = self.pool.begin().await?;
        sqlx::query(
            r#"
            UPDATE alarm_feedback_rules
            SET keyword = $2, is_active = $3, updated_at = NOW()
            WHERE id = $1
            "#,
        )
        .bind(id)
        .bind(&keyword)
        .bind(req.is_active.unwrap_or(current.is_active))
        .execute(&mut *tx)
        .await
        .map_err(|e| constraint_conflict(e, MSG_KEYWORD_TAKEN))?;
        if let Some(unit_ids) = &unit_ids {
            Self::replace_units(&mut tx, id, unit_ids).await?;
        }
        tx.commit().await?;

        self.get(id).await
    }

    /// Alarms keep their `backup_reason`; `backup_rule_id` is nulled by the FK.
    pub async fn delete(&self, id: Uuid) -> AppResult<()> {
        let rows = sqlx::query("DELETE FROM alarm_feedback_rules WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        if rows.rows_affected() == 0 {
            return Err(AppError::NotFound(MSG_RULE_NOT_FOUND.into()));
        }
        Ok(())
    }

    async fn keyword_taken(&self, keyword: &str, except: Option<Uuid>) -> AppResult<bool> {
        let existing: Option<Uuid> = sqlx::query_scalar(
            r#"
            SELECT id FROM alarm_feedback_rules
            WHERE LOWER(keyword) = LOWER($1) AND ($2::uuid IS NULL OR id <> $2)
            "#,
        )
        .bind(keyword)
        .bind(except)
        .fetch_optional(&self.pool)
        .await?;
        Ok(existing.is_some())
    }

    async fn require_units_exist(&self, unit_ids: &[Uuid]) -> AppResult<()> {
        let found: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM units WHERE id = ANY($1)")
            .bind(unit_ids)
            .fetch_one(&self.pool)
            .await?;
        if found != unit_ids.len() as i64 {
            return Err(AppError::Validation("Unbekannte Einheit".into()));
        }
        Ok(())
    }

    async fn replace_units(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        rule_id: Uuid,
        unit_ids: &[Uuid],
    ) -> AppResult<()> {
        sqlx::query("DELETE FROM alarm_feedback_rule_units WHERE rule_id = $1")
            .bind(rule_id)
            .execute(&mut **tx)
            .await?;
        sqlx::query(
            r#"
            INSERT INTO alarm_feedback_rule_units (rule_id, unit_id)
            SELECT $1, UNNEST($2::uuid[])
            "#,
        )
        .bind(rule_id)
        .bind(unit_ids)
        .execute(&mut **tx)
        .await
        .map_err(|e| constraint_conflict(e, "Unbekannte Einheit"))?;
        Ok(())
    }

    async fn units_for(&self, rule_ids: &[Uuid]) -> AppResult<Vec<RuleUnitRow>> {
        Ok(sqlx::query_as::<_, RuleUnitRow>(
            r#"
            SELECT ru.rule_id, u.id, u.name
            FROM alarm_feedback_rule_units ru
            JOIN units u ON u.id = ru.unit_id
            WHERE ru.rule_id = ANY($1)
            ORDER BY LOWER(u.name)
            "#,
        )
        .bind(rule_ids)
        .fetch_all(&self.pool)
        .await?)
    }

    fn assemble(row: RuleRow, units: &[RuleUnitRow]) -> AlarmFeedbackRule {
        AlarmFeedbackRule {
            id: row.id,
            keyword: row.keyword,
            is_active: row.is_active,
            units: units
                .iter()
                .filter(|u| u.rule_id == row.id)
                .map(|u| AlarmFeedbackRuleUnit {
                    id: u.id,
                    name: u.name.clone(),
                })
                .collect(),
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyword_is_trimmed_and_whitespace_collapsed() {
        assert_eq!(normalize_keyword("  B3   Y\t Wohnung "), "B3 Y Wohnung");
        assert_eq!(normalize_keyword("   "), "");
    }

    #[test]
    fn keyword_validation_rejects_blank_and_too_long() {
        assert!(validate_keyword(" \n ").is_err());
        assert!(validate_keyword(&"x".repeat(MAX_KEYWORD_LEN + 1)).is_err());
        assert_eq!(validate_keyword(" b3  y ").unwrap(), "b3 y");
    }

    #[test]
    fn unit_ids_are_deduplicated_and_required() {
        let a = Uuid::new_v4();
        assert_eq!(dedup_unit_ids(&[a, a]).unwrap(), vec![a]);
        assert!(dedup_unit_ids(&[]).is_err());
    }

    #[test]
    fn rule_serialises_camel_case() {
        let rule = AlarmFeedbackRule {
            id: Uuid::nil(),
            keyword: "B3".into(),
            is_active: true,
            units: vec![],
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        let v = serde_json::to_value(rule).unwrap();
        assert!(v.get("isActive").is_some());
        assert!(v.get("createdAt").is_some());
    }
}
