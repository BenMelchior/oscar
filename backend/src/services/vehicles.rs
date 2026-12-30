//! Vehicles (Fahrzeuge): every `units` row, read-only when it comes from the roster export
//! (`source = 'roster'`), editable when an admin created it by hand (`source = 'manual'`).
//! Manual vehicles exist for cars that never appear in the export: as `units` rows their
//! interventions are counted by the per-unit statistics, and their backup group is pushed on
//! every new alarm for them (`AlarmResponseService::resolve_manual_vehicle_backup`). A roster
//! export with the same name adopts the row (`RosterProcessor::process_file`).
//!
//! Names are matched against `alarms.resource_called` case-insensitively, so they are unique
//! case-insensitively too. Every write is audited inside its transaction.
//!
//! Setting or changing the backup group needs `alarms:view_details` on top of
//! `vehicles:manage`: members who answer "coming" get detail access to the alarm, so picking a
//! group one belongs to would otherwise bypass the alarm permissions. System groups are refused.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::models::CreateAuditLog;
use crate::services::auth::AuthService;

pub const PERMISSION_READ: &str = "vehicles:read";
pub const PERMISSION_MANAGE: &str = "vehicles:manage";
/// Needed to set or change a vehicle's backup group (see the module docs).
pub const PERMISSION_ASSIGN_BACKUP_GROUP: &str = "alarms:view_details";

pub const SOURCE_ROSTER: &str = "roster";
pub const SOURCE_MANUAL: &str = "manual";

const MAX_NAME_LEN: usize = 100;
const MSG_NOT_FOUND: &str = "Fahrzeug nicht gefunden";
const MSG_NAME_TAKEN: &str = "Name bereits vergeben";
const MSG_ROSTER_READ_ONLY: &str = "Wird aus dem Roster-Export gepflegt";
const MSG_BACKUP_GROUP_FORBIDDEN: &str =
    "Backup-Gruppe zuweisen erfordert die Berechtigung alarms:view_details";

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Vehicle {
    pub id: Uuid,
    pub name: String,
    /// `roster` or `manual`.
    pub source: String,
    pub vehicle_name: Option<String>,
    pub vehicle_registration: Option<String>,
    pub vehicle_portal_name: Option<String>,
    pub vehicle_type: Option<String>,
    pub entity_id: Option<Uuid>,
    pub entity_name: Option<String>,
    pub backup_group_id: Option<Uuid>,
    pub backup_group_name: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VehicleDetail {
    #[serde(flatten)]
    pub vehicle: Vehicle,
    /// `units.roster_type` from the export.
    pub unit_type: Option<String>,
    /// Roster vehicles only; always `None` for manual ones.
    pub optional_group_id: Option<Uuid>,
    pub optional_group_name: Option<String>,
    /// Roster vehicles only.
    pub use_backup_when: Option<Vec<String>>,
    pub shift_count: i64,
    /// Same match as the per-unit statistics: the alarm's shift belongs to the unit, or its
    /// `resource_called` equals the name case-insensitively.
    pub intervention_count: i64,
    pub last_intervention_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateVehicleRequest {
    pub name: String,
    #[serde(default)]
    pub vehicle_name: Option<String>,
    #[serde(default)]
    pub vehicle_registration: Option<String>,
    #[serde(default)]
    pub vehicle_portal_name: Option<String>,
    #[serde(default)]
    pub vehicle_type: Option<String>,
    #[serde(default)]
    pub entity_id: Option<Uuid>,
    #[serde(default)]
    pub backup_group_id: Option<Uuid>,
}

/// Absent field = unchanged, `null` = cleared (`name` cannot be cleared).
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpdateVehicleRequest {
    #[serde(default, deserialize_with = "double_option")]
    pub name: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub vehicle_name: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub vehicle_registration: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub vehicle_portal_name: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub vehicle_type: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub entity_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "double_option")]
    pub backup_group_id: Option<Option<Uuid>>,
}

fn double_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}

#[derive(Debug, sqlx::FromRow)]
struct DetailRow {
    #[sqlx(flatten)]
    vehicle: Vehicle,
    unit_type: Option<String>,
    optional_group_id: Option<Uuid>,
    optional_group_name: Option<String>,
    use_backup_when: Option<serde_json::Value>,
    shift_count: i64,
    intervention_count: i64,
    last_intervention_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

/// The stored, editable fields of a manual vehicle after validation.
#[derive(Debug, Clone, PartialEq)]
struct VehicleFields {
    name: String,
    vehicle_name: Option<String>,
    vehicle_registration: Option<String>,
    vehicle_portal_name: Option<String>,
    vehicle_type: Option<String>,
    entity_id: Option<Uuid>,
    backup_group_id: Option<Uuid>,
}

impl VehicleFields {
    fn from_vehicle(v: &Vehicle) -> Self {
        Self {
            name: v.name.clone(),
            vehicle_name: v.vehicle_name.clone(),
            vehicle_registration: v.vehicle_registration.clone(),
            vehicle_portal_name: v.vehicle_portal_name.clone(),
            vehicle_type: v.vehicle_type.clone(),
            entity_id: v.entity_id,
            backup_group_id: v.backup_group_id,
        }
    }

    /// camelCase names of the fields that differ from `other`, for the update audit.
    fn changed_fields(&self, other: &Self) -> Vec<&'static str> {
        let mut changed = Vec::new();
        if self.name != other.name {
            changed.push("name");
        }
        if self.vehicle_name != other.vehicle_name {
            changed.push("vehicleName");
        }
        if self.vehicle_registration != other.vehicle_registration {
            changed.push("vehicleRegistration");
        }
        if self.vehicle_portal_name != other.vehicle_portal_name {
            changed.push("vehiclePortalName");
        }
        if self.vehicle_type != other.vehicle_type {
            changed.push("vehicleType");
        }
        if self.entity_id != other.entity_id {
            changed.push("entityId");
        }
        if self.backup_group_id != other.backup_group_id {
            changed.push("backupGroupId");
        }
        changed
    }

    fn audit_details(&self) -> serde_json::Value {
        json!({
            "name": self.name,
            "vehicleName": self.vehicle_name,
            "vehicleRegistration": self.vehicle_registration,
            "vehiclePortalName": self.vehicle_portal_name,
            "vehicleType": self.vehicle_type,
            "entityId": self.entity_id,
            "backupGroupId": self.backup_group_id,
        })
    }
}

fn validate_name(value: &str) -> AppResult<String> {
    let name = value.trim();
    if name.is_empty() {
        return Err(AppError::Validation("Name darf nicht leer sein".into()));
    }
    if name.chars().count() > MAX_NAME_LEN {
        return Err(AppError::Validation(format!(
            "Name darf höchstens {MAX_NAME_LEN} Zeichen lang sein"
        )));
    }
    Ok(name.to_string())
}

/// Trimmed; blank becomes `None`. `max` matches the column width.
fn optional_text(value: Option<&str>, label: &str, max: usize) -> AppResult<Option<String>> {
    let Some(value) = value.map(str::trim).filter(|v| !v.is_empty()) else {
        return Ok(None);
    };
    if value.chars().count() > max {
        return Err(AppError::Validation(format!(
            "{label} darf höchstens {max} Zeichen lang sein"
        )));
    }
    Ok(Some(value.to_string()))
}

/// Unique-index violations (23505) from a concurrent write become a 409; an FK violation (23503,
/// entity or group deleted meanwhile) a 400. Everything else passes through.
fn map_write_error(error: sqlx::Error) -> AppError {
    if let sqlx::Error::Database(db) = &error {
        match db.code().as_deref() {
            Some("23505") => return AppError::Conflict(MSG_NAME_TAKEN.into()),
            Some("23503") => {
                return AppError::Validation("Unbekannte Entity oder Gruppe".into());
            }
            _ => {}
        }
    }
    AppError::Database(error)
}

/// `useBackupWhen` as stored by the importer: a JSON array of strings, anything else `None`.
fn string_list(value: Option<serde_json::Value>) -> Option<Vec<String>> {
    value?.as_array().map(|items| {
        items
            .iter()
            .filter_map(serde_json::Value::as_str)
            .map(str::to_string)
            .collect()
    })
}

#[derive(Clone)]
pub struct VehicleService {
    pool: PgPool,
}

impl VehicleService {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn list(&self) -> AppResult<Vec<Vehicle>> {
        Ok(sqlx::query_as::<_, Vehicle>(
            r#"
            SELECT u.id, u.name, u.source, u.vehicle_name, u.vehicle_registration,
                   u.vehicle_portal_name, u.vehicle_type, u.entity_id, e.name AS entity_name,
                   u.backup_group_id, bg.name AS backup_group_name
            FROM units u
            LEFT JOIN entities e ON e.id = u.entity_id
            LEFT JOIN groups bg ON bg.id = u.backup_group_id
            ORDER BY u.name
            "#,
        )
        .fetch_all(&self.pool)
        .await?)
    }

    pub async fn get(&self, id: Uuid) -> AppResult<VehicleDetail> {
        let row = sqlx::query_as::<_, DetailRow>(
            r#"
            SELECT u.id, u.name, u.source, u.vehicle_name, u.vehicle_registration,
                   u.vehicle_portal_name, u.vehicle_type, u.entity_id, e.name AS entity_name,
                   u.backup_group_id, bg.name AS backup_group_name,
                   u.roster_type AS unit_type, u.optional_group_id,
                   og.name AS optional_group_name, u.use_backup_when,
                   (SELECT COUNT(*) FROM roster_shifts rs WHERE rs.unit_id = u.id) AS shift_count,
                   stats.intervention_count, stats.last_intervention_at,
                   u.created_at, u.updated_at
            FROM units u
            LEFT JOIN entities e ON e.id = u.entity_id
            LEFT JOIN groups bg ON bg.id = u.backup_group_id
            LEFT JOIN groups og ON og.id = u.optional_group_id
            CROSS JOIN LATERAL (
                SELECT COUNT(DISTINCT a.id) AS intervention_count,
                       MAX(COALESCE(a.alarm_datetime, a.created_at)) AS last_intervention_at
                FROM alarms a
                LEFT JOIN roster_shifts rs ON rs.id = a.roster_id
                WHERE rs.unit_id = u.id
                   OR upper(u.name) = ANY(alarm_resource_units(a.resource_called))
            ) stats
            WHERE u.id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| AppError::NotFound(MSG_NOT_FOUND.into()))?;

        let is_manual = row.vehicle.source == SOURCE_MANUAL;
        Ok(VehicleDetail {
            vehicle: row.vehicle,
            unit_type: row.unit_type,
            optional_group_id: row.optional_group_id.filter(|_| !is_manual),
            optional_group_name: row.optional_group_name.filter(|_| !is_manual),
            use_backup_when: if is_manual {
                None
            } else {
                string_list(row.use_backup_when)
            },
            shift_count: row.shift_count,
            intervention_count: row.intervention_count,
            last_intervention_at: row.last_intervention_at,
            created_at: row.created_at,
            updated_at: row.updated_at,
        })
    }

    /// `can_assign_backup_group`: the actor holds [`PERMISSION_ASSIGN_BACKUP_GROUP`].
    pub async fn create(
        &self,
        actor: Uuid,
        can_assign_backup_group: bool,
        req: &CreateVehicleRequest,
    ) -> AppResult<VehicleDetail> {
        let fields = VehicleFields {
            name: validate_name(&req.name)?,
            vehicle_name: optional_text(req.vehicle_name.as_deref(), "Fahrzeug", 100)?,
            vehicle_registration: optional_text(
                req.vehicle_registration.as_deref(),
                "Kennzeichen",
                50,
            )?,
            vehicle_portal_name: optional_text(
                req.vehicle_portal_name.as_deref(),
                "Portalname",
                100,
            )?,
            vehicle_type: optional_text(req.vehicle_type.as_deref(), "Typ", 50)?,
            entity_id: req.entity_id,
            backup_group_id: req.backup_group_id,
        };
        if fields.backup_group_id.is_some() && !can_assign_backup_group {
            return Err(AppError::Forbidden(MSG_BACKUP_GROUP_FORBIDDEN.into()));
        }
        self.require_references(&fields).await?;
        if self.name_taken(&fields.name, None).await? {
            return Err(AppError::Conflict(MSG_NAME_TAKEN.into()));
        }

        let mut tx = self.pool.begin().await?;
        let id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO units (
                name, source, vehicle_name, vehicle_registration, vehicle_portal_name,
                vehicle_type, entity_id, backup_group_id
            ) VALUES ($1, 'manual', $2, $3, $4, $5, $6, $7)
            RETURNING id
            "#,
        )
        .bind(&fields.name)
        .bind(&fields.vehicle_name)
        .bind(&fields.vehicle_registration)
        .bind(&fields.vehicle_portal_name)
        .bind(&fields.vehicle_type)
        .bind(fields.entity_id)
        .bind(fields.backup_group_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(map_write_error)?;
        AuthService::create_audit_log_in_tx(
            &mut tx,
            CreateAuditLog::new("vehicle_created")
                .with_user(actor)
                .with_resource("vehicle", id)
                .with_details(fields.audit_details()),
        )
        .await?;
        tx.commit().await?;

        self.get(id).await
    }

    /// 409 for roster vehicles: the next import would overwrite the edit. Sending the current
    /// backup group again is not a change and needs no extra permission.
    pub async fn update(
        &self,
        actor: Uuid,
        can_assign_backup_group: bool,
        id: Uuid,
        req: &UpdateVehicleRequest,
    ) -> AppResult<VehicleDetail> {
        let current = self.get(id).await?;
        if current.vehicle.source != SOURCE_MANUAL {
            return Err(AppError::Conflict(MSG_ROSTER_READ_ONLY.into()));
        }
        let before = VehicleFields::from_vehicle(&current.vehicle);
        let text = |patch: &Option<Option<String>>,
                    old: &Option<String>,
                    label: &str,
                    max: usize|
         -> AppResult<Option<String>> {
            match patch {
                Some(value) => optional_text(value.as_deref(), label, max),
                None => Ok(old.clone()),
            }
        };
        let after = VehicleFields {
            name: match &req.name {
                Some(Some(name)) => validate_name(name)?,
                Some(None) => {
                    return Err(AppError::Validation("Name darf nicht leer sein".into()));
                }
                None => before.name.clone(),
            },
            vehicle_name: text(&req.vehicle_name, &before.vehicle_name, "Fahrzeug", 100)?,
            vehicle_registration: text(
                &req.vehicle_registration,
                &before.vehicle_registration,
                "Kennzeichen",
                50,
            )?,
            vehicle_portal_name: text(
                &req.vehicle_portal_name,
                &before.vehicle_portal_name,
                "Portalname",
                100,
            )?,
            vehicle_type: text(&req.vehicle_type, &before.vehicle_type, "Typ", 50)?,
            entity_id: req.entity_id.unwrap_or(before.entity_id),
            backup_group_id: req.backup_group_id.unwrap_or(before.backup_group_id),
        };
        let changed = after.changed_fields(&before);
        if changed.is_empty() {
            return Ok(current);
        }
        if after.backup_group_id != before.backup_group_id
            && after.backup_group_id.is_some()
            && !can_assign_backup_group
        {
            return Err(AppError::Forbidden(MSG_BACKUP_GROUP_FORBIDDEN.into()));
        }
        self.require_references(&after).await?;
        if after.name.to_uppercase() != before.name.to_uppercase()
            && self.name_taken(&after.name, Some(id)).await?
        {
            return Err(AppError::Conflict(MSG_NAME_TAKEN.into()));
        }

        let mut tx = self.pool.begin().await?;
        // `source` in the WHERE: an import that adopted the row meanwhile wins.
        let updated = sqlx::query(
            r#"
            UPDATE units SET
                name = $2, vehicle_name = $3, vehicle_registration = $4,
                vehicle_portal_name = $5, vehicle_type = $6, entity_id = $7,
                backup_group_id = $8, updated_at = NOW()
            WHERE id = $1 AND source = 'manual'
            "#,
        )
        .bind(id)
        .bind(&after.name)
        .bind(&after.vehicle_name)
        .bind(&after.vehicle_registration)
        .bind(&after.vehicle_portal_name)
        .bind(&after.vehicle_type)
        .bind(after.entity_id)
        .bind(after.backup_group_id)
        .execute(&mut *tx)
        .await
        .map_err(map_write_error)?
        .rows_affected();
        if updated == 0 {
            return Err(AppError::Conflict(MSG_ROSTER_READ_ONLY.into()));
        }
        let mut details = after.audit_details();
        details["changed"] = json!(changed);
        AuthService::create_audit_log_in_tx(
            &mut tx,
            CreateAuditLog::new("vehicle_updated")
                .with_user(actor)
                .with_resource("vehicle", id)
                .with_details(details),
        )
        .await?;
        tx.commit().await?;

        self.get(id).await
    }

    /// 409 for roster vehicles. Alarms keep `resource_called` and past response rounds reference
    /// the group, so the intervention history survives; only the per-unit statistics row goes.
    pub async fn delete(&self, actor: Uuid, id: Uuid) -> AppResult<()> {
        let current = self.get(id).await?;
        if current.vehicle.source != SOURCE_MANUAL {
            return Err(AppError::Conflict(MSG_ROSTER_READ_ONLY.into()));
        }
        let mut tx = self.pool.begin().await?;
        let deleted = sqlx::query("DELETE FROM units WHERE id = $1 AND source = 'manual'")
            .bind(id)
            .execute(&mut *tx)
            .await?
            .rows_affected();
        if deleted == 0 {
            return Err(AppError::Conflict(MSG_ROSTER_READ_ONLY.into()));
        }
        AuthService::create_audit_log_in_tx(
            &mut tx,
            CreateAuditLog::new("vehicle_deleted")
                .with_user(actor)
                .with_resource("vehicle", id)
                .with_details(VehicleFields::from_vehicle(&current.vehicle).audit_details()),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn name_taken(&self, name: &str, except: Option<Uuid>) -> AppResult<bool> {
        let existing: Option<Uuid> = sqlx::query_scalar(
            r#"
            SELECT id FROM units
            WHERE upper(name) = upper($1) AND ($2::uuid IS NULL OR id <> $2)
            LIMIT 1
            "#,
        )
        .bind(name)
        .bind(except)
        .fetch_optional(&self.pool)
        .await?;
        Ok(existing.is_some())
    }

    /// 400 when the entity or backup group does not exist, or the group is a system group.
    async fn require_references(&self, fields: &VehicleFields) -> AppResult<()> {
        if let Some(entity_id) = fields.entity_id {
            let exists: bool =
                sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM entities WHERE id = $1)")
                    .bind(entity_id)
                    .fetch_one(&self.pool)
                    .await?;
            if !exists {
                return Err(AppError::Validation("Unbekannte Entity".into()));
            }
        }
        if let Some(group_id) = fields.backup_group_id {
            let is_system: Option<bool> =
                sqlx::query_scalar("SELECT is_system FROM groups WHERE id = $1")
                    .bind(group_id)
                    .fetch_optional(&self.pool)
                    .await?;
            match is_system {
                None => return Err(AppError::Validation("Unbekannte Gruppe".into())),
                Some(true) => {
                    return Err(AppError::Validation(
                        "Systemgruppen können nicht als Backup-Gruppe verwendet werden".into(),
                    ));
                }
                Some(false) => {}
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support;

    fn create_request(name: &str) -> CreateVehicleRequest {
        CreateVehicleRequest {
            name: name.into(),
            vehicle_name: Some("  MTW  ".into()),
            vehicle_registration: Some(" ".into()),
            vehicle_portal_name: None,
            vehicle_type: None,
            entity_id: None,
            backup_group_id: None,
        }
    }

    #[test]
    fn name_is_trimmed_and_bounded() {
        assert_eq!(
            validate_name("  Junglinster-MTW ").unwrap(),
            "Junglinster-MTW"
        );
        assert!(validate_name("   ").is_err());
        assert!(validate_name(&"x".repeat(MAX_NAME_LEN + 1)).is_err());
    }

    #[test]
    fn patch_distinguishes_absent_from_null() {
        let req: UpdateVehicleRequest =
            serde_json::from_value(json!({ "vehicleName": null, "vehicleType": "MTW" })).unwrap();
        assert_eq!(req.vehicle_name, Some(None));
        assert_eq!(req.vehicle_type, Some(Some("MTW".into())));
        assert_eq!(req.vehicle_registration, None);
    }

    #[test]
    fn detail_serialises_flat_camel_case() {
        let detail = VehicleDetail {
            vehicle: Vehicle {
                id: Uuid::nil(),
                name: "Junglinster-MTW".into(),
                source: SOURCE_MANUAL.into(),
                vehicle_name: None,
                vehicle_registration: None,
                vehicle_portal_name: None,
                vehicle_type: None,
                entity_id: None,
                entity_name: None,
                backup_group_id: None,
                backup_group_name: None,
            },
            unit_type: None,
            optional_group_id: None,
            optional_group_name: None,
            use_backup_when: None,
            shift_count: 0,
            intervention_count: 2,
            last_intervention_at: None,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        let v = serde_json::to_value(detail).unwrap();
        assert_eq!(v["source"], "manual");
        assert_eq!(v["interventionCount"], 2);
        assert!(v.get("backupGroupName").is_some());
        assert!(v.get("vehicle").is_none());
    }

    #[tokio::test]
    async fn create_trims_and_audits() {
        let Some(pool) = test_support::pool().await else {
            return;
        };
        let service = VehicleService::new(pool.clone());
        let actor = test_support::user(&pool).await;
        let name = test_support::unique_name("Test-MTW");
        let created = service
            .create(actor, true, &create_request(&format!("  {name} ")))
            .await
            .unwrap();
        assert_eq!(created.vehicle.name, name);
        assert_eq!(created.vehicle.source, SOURCE_MANUAL);
        assert_eq!(created.vehicle.vehicle_name.as_deref(), Some("MTW"));
        assert_eq!(created.vehicle.vehicle_registration, None);
        assert_eq!(created.shift_count, 0);
        let audits: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM audit_logs WHERE action = 'vehicle_created' AND resource_id = $1",
        )
        .bind(created.vehicle.id)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(audits, 1);
        test_support::delete_unit(&pool, created.vehicle.id).await;
        test_support::delete_user(&pool, actor).await;
    }

    #[tokio::test]
    async fn duplicate_name_in_other_case_conflicts() {
        let Some(pool) = test_support::pool().await else {
            return;
        };
        let service = VehicleService::new(pool.clone());
        let actor = test_support::user(&pool).await;
        let name = test_support::unique_name("Test-MTW");
        let created = service
            .create(actor, true, &create_request(&name))
            .await
            .unwrap();
        let err = service
            .create(actor, true, &create_request(&name.to_uppercase()))
            .await
            .unwrap_err();
        assert!(matches!(err, AppError::Conflict(_)), "{err:?}");
        test_support::delete_unit(&pool, created.vehicle.id).await;
        test_support::delete_user(&pool, actor).await;
    }

    #[tokio::test]
    async fn roster_vehicle_cannot_be_patched_or_deleted() {
        let Some(pool) = test_support::pool().await else {
            return;
        };
        let service = VehicleService::new(pool.clone());
        let actor = test_support::user(&pool).await;
        let id: Uuid = sqlx::query_scalar("INSERT INTO units (name) VALUES ($1) RETURNING id")
            .bind(test_support::unique_name("Test-HLF"))
            .fetch_one(&pool)
            .await
            .unwrap();
        let patch = UpdateVehicleRequest {
            vehicle_type: Some(Some("HLF".into())),
            ..Default::default()
        };
        let err = service.update(actor, true, id, &patch).await.unwrap_err();
        assert!(matches!(err, AppError::Conflict(_)), "{err:?}");
        let err = service.delete(actor, id).await.unwrap_err();
        assert!(matches!(err, AppError::Conflict(_)), "{err:?}");
        assert_eq!(service.get(id).await.unwrap().vehicle.source, SOURCE_ROSTER);
        test_support::delete_unit(&pool, id).await;
        test_support::delete_user(&pool, actor).await;
    }

    #[tokio::test]
    async fn manual_vehicle_update_and_delete() {
        let Some(pool) = test_support::pool().await else {
            return;
        };
        let service = VehicleService::new(pool.clone());
        let actor = test_support::user(&pool).await;
        let created = service
            .create(
                actor,
                true,
                &create_request(&test_support::unique_name("Test-MTW")),
            )
            .await
            .unwrap();
        let id = created.vehicle.id;
        let patch = UpdateVehicleRequest {
            vehicle_name: Some(None),
            vehicle_type: Some(Some("MTW".into())),
            ..Default::default()
        };
        let updated = service.update(actor, true, id, &patch).await.unwrap();
        assert_eq!(updated.vehicle.vehicle_name, None);
        assert_eq!(updated.vehicle.vehicle_type.as_deref(), Some("MTW"));
        let bad_group = UpdateVehicleRequest {
            backup_group_id: Some(Some(Uuid::new_v4())),
            ..Default::default()
        };
        let err = service
            .update(actor, true, id, &bad_group)
            .await
            .unwrap_err();
        assert!(matches!(err, AppError::Validation(_)), "{err:?}");
        service.delete(actor, id).await.unwrap();
        assert!(matches!(
            service.get(id).await.unwrap_err(),
            AppError::NotFound(_)
        ));
        test_support::delete_unit(&pool, id).await;
        test_support::delete_user(&pool, actor).await;
    }

    #[tokio::test]
    async fn backup_group_needs_view_details_and_a_non_system_group() {
        let Some(pool) = test_support::pool().await else {
            return;
        };
        let service = VehicleService::new(pool.clone());
        let actor = test_support::user(&pool).await;
        let (group_id, member) = test_support::group_with_member(&pool).await;
        let with_group = CreateVehicleRequest {
            backup_group_id: Some(group_id),
            ..create_request(&test_support::unique_name("Test-MTW"))
        };

        let err = service.create(actor, false, &with_group).await.unwrap_err();
        assert!(matches!(err, AppError::Forbidden(_)), "{err:?}");

        let system_group: Uuid =
            sqlx::query_scalar("SELECT id FROM groups WHERE is_system LIMIT 1")
                .fetch_one(&pool)
                .await
                .unwrap();
        let with_system_group = CreateVehicleRequest {
            backup_group_id: Some(system_group),
            ..create_request(&test_support::unique_name("Test-MTW"))
        };
        let err = service
            .create(actor, true, &with_system_group)
            .await
            .unwrap_err();
        assert!(matches!(err, AppError::Validation(_)), "{err:?}");

        // Without the permission, other fields stay editable while the group is resent as is.
        let created = service.create(actor, true, &with_group).await.unwrap();
        let id = created.vehicle.id;
        let resend = UpdateVehicleRequest {
            vehicle_type: Some(Some("MTW".into())),
            backup_group_id: Some(Some(group_id)),
            ..Default::default()
        };
        let updated = service.update(actor, false, id, &resend).await.unwrap();
        assert_eq!(updated.vehicle.vehicle_type.as_deref(), Some("MTW"));
        let clear = UpdateVehicleRequest {
            backup_group_id: Some(None),
            ..Default::default()
        };
        let cleared = service.update(actor, false, id, &clear).await.unwrap();
        assert_eq!(cleared.vehicle.backup_group_id, None);
        let reassign = UpdateVehicleRequest {
            backup_group_id: Some(Some(group_id)),
            ..Default::default()
        };
        let err = service
            .update(actor, false, id, &reassign)
            .await
            .unwrap_err();
        assert!(matches!(err, AppError::Forbidden(_)), "{err:?}");

        test_support::delete_unit(&pool, id).await;
        test_support::delete_group_with_member(&pool, group_id, member).await;
        test_support::delete_user(&pool, actor).await;
    }
}
