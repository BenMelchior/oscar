use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use sqlx::{FromRow, Postgres, Transaction};
use uuid::Uuid;

use crate::error::{AppError, AppResult};

use super::auth::AuthService;

/// The editable fields of an internship, shared by create and update.
#[derive(Debug, Clone, Copy)]
pub struct InternshipFields<'a> {
    pub name: &'a str,
    pub description: Option<&'a str>,
    pub track_standby_hours: bool,
    pub track_incidents: bool,
    pub standby_hours: Option<i32>,
    pub standby_hours_extension: Option<i32>,
    pub incidents: Option<i32>,
    pub incidents_extension: Option<i32>,
}

#[derive(Debug, Clone, Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct InternshipListItem {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub track_standby_hours: bool,
    pub track_incidents: bool,
    pub standby_hours: Option<i32>,
    pub standby_hours_extension: Option<i32>,
    pub incidents: Option<i32>,
    pub incidents_extension: Option<i32>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub active_member_internship_count: i32,
}

#[derive(Debug, Clone, Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct EvaluationPointCategoryListItem {
    pub id: Uuid,
    pub name: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub evaluation_point_count: i32,
}

#[derive(Debug, Clone, Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct EvaluationPointListItem {
    pub id: Uuid,
    pub category_id: Uuid,
    pub category_name: String,
    pub name: String,
    pub description: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub internship_count: i32,
}

#[derive(Debug, Clone, Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct InternshipEvaluationPointItem {
    pub internship_id: Uuid,
    pub evaluation_point_id: Uuid,
    pub is_required: bool,
    pub required_evaluation_count: Option<i32>,
    pub point_name: String,
    pub point_description: Option<String>,
    pub category_id: Uuid,
    pub category_name: String,
}

#[derive(Debug, Clone, Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct MemberInternshipListItem {
    pub id: Uuid,
    pub user_id: Uuid,
    pub user_handle: String,
    pub user_display_name: String,
    pub internship_id: Uuid,
    pub internship_name: String,
    pub main_preceptor_user_id: Option<Uuid>,
    pub main_preceptor_handle: Option<String>,
    pub main_preceptor_display_name: Option<String>,
    pub started_at: chrono::NaiveDate,
    pub completed_at: Option<chrono::NaiveDate>,
    pub status: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct MemberInternshipProlongationItem {
    pub id: Uuid,
    pub standby_hours: i32,
    pub incidents: i32,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberInternshipDetailItem {
    #[serde(flatten)]
    pub inner: MemberInternshipListItem,
    pub prolongations: Vec<MemberInternshipProlongationItem>,
}

/// Current version of the catalog export format. Bumped on breaking changes.
pub const CATALOG_EXPORT_VERSION: u32 = 3;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogExportCategory {
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogExportEvaluationPoint {
    pub category_name: String,
    pub name: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogExportInternshipPoint {
    pub category_name: String,
    pub point_name: String,
    pub is_required: bool,
    pub required_evaluation_count: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogExportInternship {
    pub name: String,
    pub description: Option<String>,
    #[serde(default = "default_true")]
    pub track_standby_hours: bool,
    #[serde(default)]
    pub track_incidents: bool,
    pub standby_hours: Option<i32>,
    pub standby_hours_extension: Option<i32>,
    pub incidents: Option<i32>,
    pub incidents_extension: Option<i32>,
    #[serde(default)]
    pub evaluation_points: Vec<CatalogExportInternshipPoint>,
}

fn default_true() -> bool {
    true
}

/// Self-contained, name-referenced snapshot of the Lehrrettungswache catalog
/// (categories, evaluation points, internships and their point assignments).
/// IDs are intentionally omitted so the bundle is portable across deployments.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogExport {
    pub version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exported_at: Option<chrono::DateTime<chrono::Utc>>,
    #[serde(default)]
    pub categories: Vec<CatalogExportCategory>,
    #[serde(default)]
    pub evaluation_points: Vec<CatalogExportEvaluationPoint>,
    #[serde(default)]
    pub internships: Vec<CatalogExportInternship>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogImportResult {
    pub categories_created: u32,
    pub categories_skipped: u32,
    pub evaluation_points_created: u32,
    pub evaluation_points_skipped: u32,
    pub internships_created: u32,
    pub internships_updated: u32,
    pub assignments_upserted: u32,
}

impl AuthService {
    pub async fn list_member_internships(
        &self,
        status: Option<&str>,
    ) -> AppResult<Vec<MemberInternshipListItem>> {
        let status_filter = status.map(str::trim).filter(|s| !s.is_empty());
        if let Some(s) = status_filter {
            Self::validate_member_internship_status(s)?;
        }

        let items = sqlx::query_as::<_, MemberInternshipListItem>(
            r#"
            SELECT
                mi.id,
                mi.user_id,
                u.handle AS user_handle,
                COALESCE(NULLIF(TRIM(COALESCE(u.firstname, '') || ' ' || COALESCE(u.name, '')), ''), u.handle) AS user_display_name,
                mi.internship_id,
                i.name AS internship_name,
                mi.main_preceptor_user_id,
                mp.handle AS main_preceptor_handle,
                COALESCE(
                    NULLIF(TRIM(COALESCE(mp.firstname, '') || ' ' || COALESCE(mp.name, '')), ''),
                    mp.handle
                ) AS main_preceptor_display_name,
                mi.started_at,
                mi.completed_at,
                mi.status,
                mi.created_at
            FROM member_internships mi
            JOIN users u ON u.id = mi.user_id
            JOIN internships i ON i.id = mi.internship_id
            LEFT JOIN users mp ON mp.id = mi.main_preceptor_user_id
            WHERE ($1::text IS NULL OR mi.status = $1)
            ORDER BY mi.started_at DESC, mi.created_at DESC
            "#,
        )
        .bind(status_filter)
        .fetch_all(&self.pool)
        .await?;
        Ok(items)
    }

    pub async fn create_member_internship(
        &self,
        user_id: Uuid,
        internship_id: Uuid,
        main_preceptor_user_id: Uuid,
        started_at: chrono::NaiveDate,
        completed_at: Option<chrono::NaiveDate>,
        status: &str,
    ) -> AppResult<MemberInternshipDetailItem> {
        let status = status.trim().to_lowercase();
        Self::validate_member_internship_status(&status)?;
        Self::validate_member_internship_dates(started_at, completed_at)?;

        let _ = self.get_user_by_id(user_id).await?;
        let _ = self.get_internship_by_id(internship_id).await?;
        self.validate_main_preceptor_user(user_id, main_preceptor_user_id)
            .await?;

        if status == "active" {
            let existing_active: Option<Uuid> = sqlx::query_scalar(
                r#"
                SELECT id
                FROM member_internships
                WHERE user_id = $1
                  AND internship_id = $2
                  AND status = 'active'
                "#,
            )
            .bind(user_id)
            .bind(internship_id)
            .fetch_optional(&self.pool)
            .await?;
            if existing_active.is_some() {
                return Err(AppError::Validation(
                    "An active internship already exists for this member and internship".into(),
                ));
            }
        }

        let id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO member_internships (
                user_id,
                internship_id,
                main_preceptor_user_id,
                started_at,
                completed_at,
                status
            )
            VALUES ($1, $2, $3, $4, $5, $6)
            RETURNING id
            "#,
        )
        .bind(user_id)
        .bind(internship_id)
        .bind(main_preceptor_user_id)
        .bind(started_at)
        .bind(completed_at)
        .bind(status)
        .fetch_one(&self.pool)
        .await?;

        self.get_member_internship(id).await
    }

    pub async fn get_member_internship(
        &self,
        member_internship_id: Uuid,
    ) -> AppResult<MemberInternshipDetailItem> {
        let inner = sqlx::query_as::<_, MemberInternshipListItem>(
            r#"
            SELECT
                mi.id,
                mi.user_id,
                u.handle AS user_handle,
                COALESCE(NULLIF(TRIM(COALESCE(u.firstname, '') || ' ' || COALESCE(u.name, '')), ''), u.handle) AS user_display_name,
                mi.internship_id,
                i.name AS internship_name,
                mi.main_preceptor_user_id,
                mp.handle AS main_preceptor_handle,
                COALESCE(
                    NULLIF(TRIM(COALESCE(mp.firstname, '') || ' ' || COALESCE(mp.name, '')), ''),
                    mp.handle
                ) AS main_preceptor_display_name,
                mi.started_at,
                mi.completed_at,
                mi.status,
                mi.created_at
            FROM member_internships mi
            JOIN users u ON u.id = mi.user_id
            JOIN internships i ON i.id = mi.internship_id
            LEFT JOIN users mp ON mp.id = mi.main_preceptor_user_id
            WHERE mi.id = $1
            "#,
        )
        .bind(member_internship_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or(AppError::NotFound("Member internship not found".into()))?;

        let prolongations = self
            .list_member_internship_prolongations(member_internship_id)
            .await?;

        Ok(MemberInternshipDetailItem {
            inner,
            prolongations,
        })
    }

    async fn list_member_internship_prolongations(
        &self,
        member_internship_id: Uuid,
    ) -> AppResult<Vec<MemberInternshipProlongationItem>> {
        let rows = sqlx::query_as::<_, MemberInternshipProlongationItem>(
            r#"
            SELECT id, standby_hours, incidents, created_at
            FROM member_internship_prolongations
            WHERE member_internship_id = $1
            ORDER BY created_at ASC
            "#,
        )
        .bind(member_internship_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows)
    }

    pub async fn add_member_internship_prolongation(
        &self,
        member_internship_id: Uuid,
        standby_hours: i32,
        incidents: i32,
    ) -> AppResult<MemberInternshipDetailItem> {
        let _ = self.get_member_internship(member_internship_id).await?;
        Self::validate_non_negative_i32("standbyHours", Some(standby_hours))?;
        Self::validate_non_negative_i32("incidents", Some(incidents))?;

        sqlx::query(
            r#"
            INSERT INTO member_internship_prolongations (
                member_internship_id,
                standby_hours,
                incidents
            )
            VALUES ($1, $2, $3)
            "#,
        )
        .bind(member_internship_id)
        .bind(standby_hours)
        .bind(incidents)
        .execute(&self.pool)
        .await?;

        self.get_member_internship(member_internship_id).await
    }

    pub async fn remove_member_internship_prolongation(
        &self,
        member_internship_id: Uuid,
        prolongation_id: Uuid,
    ) -> AppResult<MemberInternshipDetailItem> {
        let _ = self.get_member_internship(member_internship_id).await?;

        let rows = sqlx::query(
            r#"
            DELETE FROM member_internship_prolongations
            WHERE id = $1 AND member_internship_id = $2
            "#,
        )
        .bind(prolongation_id)
        .bind(member_internship_id)
        .execute(&self.pool)
        .await?;
        if rows.rows_affected() == 0 {
            return Err(AppError::NotFound("Prolongation not found".into()));
        }

        self.get_member_internship(member_internship_id).await
    }

    pub async fn update_member_internship(
        &self,
        member_internship_id: Uuid,
        main_preceptor_user_id: Uuid,
        started_at: chrono::NaiveDate,
        completed_at: Option<chrono::NaiveDate>,
        status: &str,
    ) -> AppResult<MemberInternshipDetailItem> {
        let status = status.trim().to_lowercase();
        Self::validate_member_internship_status(&status)?;
        Self::validate_member_internship_dates(started_at, completed_at)?;

        let existing = self.get_member_internship(member_internship_id).await?;
        let internship_id = existing.inner.internship_id;
        self.validate_main_preceptor_user(existing.inner.user_id, main_preceptor_user_id)
            .await?;

        if status == "active" {
            let conflicting: Option<Uuid> = sqlx::query_scalar(
                r#"
                SELECT id
                FROM member_internships
                WHERE user_id = $1
                  AND internship_id = $2
                  AND status = 'active'
                  AND id != $3
                "#,
            )
            .bind(existing.inner.user_id)
            .bind(internship_id)
            .bind(member_internship_id)
            .fetch_optional(&self.pool)
            .await?;
            if conflicting.is_some() {
                return Err(AppError::Validation(
                    "An active internship already exists for this member and internship".into(),
                ));
            }
        }

        let rows = sqlx::query(
            r#"
            UPDATE member_internships
            SET
                main_preceptor_user_id = $1,
                started_at = $2,
                completed_at = $3,
                status = $4,
                updated_at = NOW()
            WHERE id = $5
            "#,
        )
        .bind(main_preceptor_user_id)
        .bind(started_at)
        .bind(completed_at)
        .bind(&status)
        .bind(member_internship_id)
        .execute(&self.pool)
        .await?;
        if rows.rows_affected() == 0 {
            return Err(AppError::NotFound("Member internship not found".into()));
        }

        self.get_member_internship(member_internship_id).await
    }

    pub async fn list_internships(&self) -> AppResult<Vec<InternshipListItem>> {
        let items = sqlx::query_as::<_, InternshipListItem>(
            r#"
            SELECT
                i.id,
                i.name,
                i.description,
                i.track_standby_hours,
                i.track_incidents,
                i.standby_hours,
                i.standby_hours_extension,
                i.incidents,
                i.incidents_extension,
                i.created_at,
                (SELECT COUNT(*)::INT FROM member_internships mi
                 WHERE mi.internship_id = i.id AND mi.status = 'active')
                    AS active_member_internship_count
            FROM internships i
            ORDER BY i.name
            "#,
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(items)
    }

    pub async fn create_internship(
        &self,
        fields: InternshipFields<'_>,
    ) -> AppResult<InternshipListItem> {
        let InternshipFields {
            name,
            description,
            track_standby_hours,
            track_incidents,
            standby_hours,
            standby_hours_extension,
            incidents,
            incidents_extension,
        } = fields;
        let name = name.trim();
        if name.is_empty() {
            return Err(AppError::Validation(
                "Internship name cannot be empty".into(),
            ));
        }
        let description = description.map(str::trim).filter(|d| !d.is_empty());
        Self::validate_non_negative_i32("standbyHours", standby_hours)?;
        Self::validate_non_negative_i32("standbyHoursExtension", standby_hours_extension)?;
        Self::validate_non_negative_i32("incidents", incidents)?;
        Self::validate_non_negative_i32("incidentsExtension", incidents_extension)?;
        Self::validate_capture_tracking(track_standby_hours, track_incidents)?;

        let exists: Option<Uuid> =
            sqlx::query_scalar("SELECT id FROM internships WHERE LOWER(name) = LOWER($1)")
                .bind(name)
                .fetch_optional(&self.pool)
                .await?;
        if exists.is_some() {
            return Err(AppError::Validation("Internship already exists".into()));
        }

        let item = sqlx::query_as::<_, InternshipListItem>(
            r#"
            INSERT INTO internships (
                name,
                description,
                track_standby_hours,
                track_incidents,
                standby_hours,
                standby_hours_extension,
                incidents,
                incidents_extension
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            RETURNING
                id,
                name,
                description,
                track_standby_hours,
                track_incidents,
                standby_hours,
                standby_hours_extension,
                incidents,
                incidents_extension,
                created_at,
                0::INT AS active_member_internship_count
            "#,
        )
        .bind(name)
        .bind(description)
        .bind(track_standby_hours)
        .bind(track_incidents)
        .bind(standby_hours)
        .bind(standby_hours_extension)
        .bind(incidents)
        .bind(incidents_extension)
        .fetch_one(&self.pool)
        .await?;
        Ok(item)
    }

    pub async fn update_internship(
        &self,
        internship_id: Uuid,
        fields: InternshipFields<'_>,
    ) -> AppResult<InternshipListItem> {
        let InternshipFields {
            name,
            description,
            track_standby_hours,
            track_incidents,
            standby_hours,
            standby_hours_extension,
            incidents,
            incidents_extension,
        } = fields;
        let _ = self.get_internship_by_id(internship_id).await?;
        let name = name.trim();
        if name.is_empty() {
            return Err(AppError::Validation(
                "Internship name cannot be empty".into(),
            ));
        }
        let description = description.map(str::trim).filter(|d| !d.is_empty());
        Self::validate_non_negative_i32("standbyHours", standby_hours)?;
        Self::validate_non_negative_i32("standbyHoursExtension", standby_hours_extension)?;
        Self::validate_non_negative_i32("incidents", incidents)?;
        Self::validate_non_negative_i32("incidentsExtension", incidents_extension)?;
        Self::validate_capture_tracking(track_standby_hours, track_incidents)?;

        let exists: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM internships WHERE LOWER(name) = LOWER($1) AND id != $2",
        )
        .bind(name)
        .bind(internship_id)
        .fetch_optional(&self.pool)
        .await?;
        if exists.is_some() {
            return Err(AppError::Validation("Internship already exists".into()));
        }

        let item = sqlx::query_as::<_, InternshipListItem>(
            r#"
            UPDATE internships
            SET
                name = $1,
                description = $2,
                track_standby_hours = $3,
                track_incidents = $4,
                standby_hours = $5,
                standby_hours_extension = $6,
                incidents = $7,
                incidents_extension = $8,
                updated_at = NOW()
            WHERE id = $9
            RETURNING
                id,
                name,
                description,
                track_standby_hours,
                track_incidents,
                standby_hours,
                standby_hours_extension,
                incidents,
                incidents_extension,
                created_at,
                (SELECT COUNT(*)::INT FROM member_internships mi
                 WHERE mi.internship_id = internships.id AND mi.status = 'active')
                    AS active_member_internship_count
            "#,
        )
        .bind(name)
        .bind(description)
        .bind(track_standby_hours)
        .bind(track_incidents)
        .bind(standby_hours)
        .bind(standby_hours_extension)
        .bind(incidents)
        .bind(incidents_extension)
        .bind(internship_id)
        .fetch_one(&self.pool)
        .await?;
        Ok(item)
    }

    pub async fn delete_internship(&self, internship_id: Uuid) -> AppResult<()> {
        let active_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM member_internships WHERE internship_id = $1 AND status = 'active'",
        )
        .bind(internship_id)
        .fetch_one(&self.pool)
        .await?;
        if active_count > 0 {
            return Err(AppError::Validation(
                "Praktikum hat noch aktive Praktikanten und kann nicht geloescht werden.".into(),
            ));
        }

        let rows = sqlx::query("DELETE FROM internships WHERE id = $1")
            .bind(internship_id)
            .execute(&self.pool)
            .await?;
        if rows.rows_affected() == 0 {
            return Err(AppError::NotFound("Internship not found".into()));
        }
        Ok(())
    }

    pub async fn list_evaluation_point_categories(
        &self,
    ) -> AppResult<Vec<EvaluationPointCategoryListItem>> {
        let items = sqlx::query_as::<_, EvaluationPointCategoryListItem>(
            r#"
            SELECT
                c.id,
                c.name,
                c.created_at,
                COUNT(ep.id)::INT AS evaluation_point_count
            FROM evaluation_point_categories c
            LEFT JOIN evaluation_points ep ON ep.category_id = c.id
            GROUP BY c.id, c.name, c.created_at
            ORDER BY c.name
            "#,
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(items)
    }

    pub async fn create_evaluation_point_category(
        &self,
        name: &str,
    ) -> AppResult<EvaluationPointCategoryListItem> {
        let name = name.trim();
        if name.is_empty() {
            return Err(AppError::Validation("Category name is required".into()));
        }

        let exists: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM evaluation_point_categories WHERE LOWER(name) = LOWER($1)",
        )
        .bind(name)
        .fetch_optional(&self.pool)
        .await?;
        if exists.is_some() {
            return Err(AppError::Validation("Category already exists".into()));
        }

        let item = sqlx::query_as::<_, EvaluationPointCategoryListItem>(
            r#"
            INSERT INTO evaluation_point_categories (name)
            VALUES ($1)
            RETURNING id, name, created_at, 0::INT AS evaluation_point_count
            "#,
        )
        .bind(name)
        .fetch_one(&self.pool)
        .await?;
        Ok(item)
    }

    pub async fn update_evaluation_point_category(
        &self,
        category_id: Uuid,
        name: &str,
    ) -> AppResult<EvaluationPointCategoryListItem> {
        let _ = self.get_category_by_id(category_id).await?;
        let name = name.trim();
        if name.is_empty() {
            return Err(AppError::Validation("Category name is required".into()));
        }

        let exists: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM evaluation_point_categories WHERE LOWER(name) = LOWER($1) AND id != $2",
        )
        .bind(name)
        .bind(category_id)
        .fetch_optional(&self.pool)
        .await?;
        if exists.is_some() {
            return Err(AppError::Validation("Category already exists".into()));
        }

        let item = sqlx::query_as::<_, EvaluationPointCategoryListItem>(
            r#"
            UPDATE evaluation_point_categories
            SET name = $1, updated_at = NOW()
            WHERE id = $2
            RETURNING
                id,
                name,
                created_at,
                (SELECT COUNT(*)::INT FROM evaluation_points WHERE category_id = evaluation_point_categories.id)
                    AS evaluation_point_count
            "#,
        )
        .bind(name)
        .bind(category_id)
        .fetch_one(&self.pool)
        .await?;
        Ok(item)
    }

    pub async fn delete_evaluation_point_category(&self, category_id: Uuid) -> AppResult<()> {
        let point_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM evaluation_points WHERE category_id = $1")
                .bind(category_id)
                .fetch_one(&self.pool)
                .await?;
        if point_count > 0 {
            return Err(AppError::Validation(
                "Kategorie hat noch Bewertungspunkte und kann nicht geloescht werden.".into(),
            ));
        }

        let rows = sqlx::query("DELETE FROM evaluation_point_categories WHERE id = $1")
            .bind(category_id)
            .execute(&self.pool)
            .await?;
        if rows.rows_affected() == 0 {
            return Err(AppError::NotFound("Category not found".into()));
        }
        Ok(())
    }

    pub async fn list_evaluation_points(&self) -> AppResult<Vec<EvaluationPointListItem>> {
        let items = sqlx::query_as::<_, EvaluationPointListItem>(
            r#"
            SELECT
                ep.id,
                ep.category_id,
                c.name as category_name,
                ep.name,
                ep.description,
                ep.created_at,
                (SELECT COUNT(*)::INT FROM internship_evaluation_points iep
                 WHERE iep.evaluation_point_id = ep.id) AS internship_count
            FROM evaluation_points ep
            JOIN evaluation_point_categories c ON c.id = ep.category_id
            ORDER BY c.name, ep.name
            "#,
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(items)
    }

    pub async fn create_evaluation_point(
        &self,
        category_id: Uuid,
        name: &str,
        description: Option<&str>,
    ) -> AppResult<EvaluationPointListItem> {
        let _ = self.get_category_by_id(category_id).await?;
        let name = name.trim();
        if name.is_empty() {
            return Err(AppError::Validation(
                "Evaluation point name cannot be empty".into(),
            ));
        }
        let description = description.map(str::trim).filter(|d| !d.is_empty());

        let exists: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM evaluation_points WHERE category_id = $1 AND LOWER(name) = LOWER($2)",
        )
        .bind(category_id)
        .bind(name)
        .fetch_optional(&self.pool)
        .await?;
        if exists.is_some() {
            return Err(AppError::Validation(
                "Evaluation point already exists in this category".into(),
            ));
        }

        let id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO evaluation_points (category_id, name, description)
            VALUES ($1, $2, $3)
            RETURNING id
            "#,
        )
        .bind(category_id)
        .bind(name)
        .bind(description)
        .fetch_one(&self.pool)
        .await?;
        self.get_evaluation_point_by_id(id).await
    }

    pub async fn update_evaluation_point(
        &self,
        point_id: Uuid,
        category_id: Uuid,
        name: &str,
        description: Option<&str>,
    ) -> AppResult<EvaluationPointListItem> {
        let _ = self.get_evaluation_point_by_id(point_id).await?;
        let _ = self.get_category_by_id(category_id).await?;

        let name = name.trim();
        if name.is_empty() {
            return Err(AppError::Validation(
                "Evaluation point name cannot be empty".into(),
            ));
        }
        let description = description.map(str::trim).filter(|d| !d.is_empty());

        let exists: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM evaluation_points WHERE category_id = $1 AND LOWER(name) = LOWER($2) AND id != $3",
        )
        .bind(category_id)
        .bind(name)
        .bind(point_id)
        .fetch_optional(&self.pool)
        .await?;
        if exists.is_some() {
            return Err(AppError::Validation(
                "Evaluation point already exists in this category".into(),
            ));
        }

        sqlx::query(
            r#"
            UPDATE evaluation_points
            SET category_id = $1, name = $2, description = $3, updated_at = NOW()
            WHERE id = $4
            "#,
        )
        .bind(category_id)
        .bind(name)
        .bind(description)
        .bind(point_id)
        .execute(&self.pool)
        .await?;

        self.get_evaluation_point_by_id(point_id).await
    }

    pub async fn delete_evaluation_point(&self, point_id: Uuid) -> AppResult<()> {
        let internship_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM internship_evaluation_points WHERE evaluation_point_id = $1",
        )
        .bind(point_id)
        .fetch_one(&self.pool)
        .await?;
        if internship_count > 0 {
            return Err(AppError::Validation(
                "Bewertungspunkt ist noch Praktika zugeordnet und kann nicht geloescht werden."
                    .into(),
            ));
        }

        let rows = sqlx::query("DELETE FROM evaluation_points WHERE id = $1")
            .bind(point_id)
            .execute(&self.pool)
            .await?;
        if rows.rows_affected() == 0 {
            return Err(AppError::NotFound("Evaluation point not found".into()));
        }
        Ok(())
    }

    pub async fn list_internship_evaluation_points(
        &self,
        internship_id: Uuid,
    ) -> AppResult<Vec<InternshipEvaluationPointItem>> {
        let _ = self.get_internship_by_id(internship_id).await?;
        let items = sqlx::query_as::<_, InternshipEvaluationPointItem>(
            r#"
            SELECT
                iep.internship_id,
                iep.evaluation_point_id,
                iep.is_required,
                iep.required_evaluation_count,
                ep.name as point_name,
                ep.description as point_description,
                c.id as category_id,
                c.name as category_name
            FROM internship_evaluation_points iep
            JOIN evaluation_points ep ON ep.id = iep.evaluation_point_id
            JOIN evaluation_point_categories c ON c.id = ep.category_id
            WHERE iep.internship_id = $1
            ORDER BY c.name, ep.name
            "#,
        )
        .bind(internship_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(items)
    }

    pub async fn assign_evaluation_point_to_internship(
        &self,
        internship_id: Uuid,
        evaluation_point_id: Uuid,
        is_required: bool,
        required_evaluation_count: Option<i32>,
    ) -> AppResult<()> {
        let _ = self.get_internship_by_id(internship_id).await?;
        let _ = self.get_evaluation_point_by_id(evaluation_point_id).await?;
        let required_evaluation_count =
            Self::normalize_required_evaluation_count(is_required, required_evaluation_count)?;

        sqlx::query(
            r#"
            INSERT INTO internship_evaluation_points (
                internship_id,
                evaluation_point_id,
                is_required,
                required_evaluation_count
            )
            VALUES ($1, $2, $3, $4)
            ON CONFLICT (internship_id, evaluation_point_id)
            DO UPDATE SET
                is_required = EXCLUDED.is_required,
                required_evaluation_count = EXCLUDED.required_evaluation_count,
                updated_at = NOW()
            "#,
        )
        .bind(internship_id)
        .bind(evaluation_point_id)
        .bind(is_required)
        .bind(required_evaluation_count)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn update_internship_evaluation_point(
        &self,
        internship_id: Uuid,
        evaluation_point_id: Uuid,
        is_required: bool,
        required_evaluation_count: Option<i32>,
    ) -> AppResult<()> {
        let required_evaluation_count =
            Self::normalize_required_evaluation_count(is_required, required_evaluation_count)?;
        let rows = sqlx::query(
            r#"
            UPDATE internship_evaluation_points
            SET
                is_required = $1,
                required_evaluation_count = $2,
                updated_at = NOW()
            WHERE internship_id = $3 AND evaluation_point_id = $4
            "#,
        )
        .bind(is_required)
        .bind(required_evaluation_count)
        .bind(internship_id)
        .bind(evaluation_point_id)
        .execute(&self.pool)
        .await?;
        if rows.rows_affected() == 0 {
            return Err(AppError::NotFound(
                "Assignment between internship and evaluation point not found".into(),
            ));
        }
        Ok(())
    }

    pub async fn remove_evaluation_point_from_internship(
        &self,
        internship_id: Uuid,
        evaluation_point_id: Uuid,
    ) -> AppResult<()> {
        let rows = sqlx::query(
            "DELETE FROM internship_evaluation_points WHERE internship_id = $1 AND evaluation_point_id = $2",
        )
        .bind(internship_id)
        .bind(evaluation_point_id)
        .execute(&self.pool)
        .await?;
        if rows.rows_affected() == 0 {
            return Err(AppError::NotFound(
                "Assignment between internship and evaluation point not found".into(),
            ));
        }
        Ok(())
    }

    /// Build a complete, portable snapshot of the catalog. Categories and
    /// evaluation points are emitted in full; internships carry their point
    /// assignments referenced by category + point name.
    pub async fn export_catalog(&self) -> AppResult<CatalogExport> {
        let categories = self.list_evaluation_point_categories().await?;
        let points = self.list_evaluation_points().await?;
        let internships = self.list_internships().await?;

        let export_categories = categories
            .into_iter()
            .map(|c| CatalogExportCategory { name: c.name })
            .collect();

        let export_points = points
            .into_iter()
            .map(|p| CatalogExportEvaluationPoint {
                category_name: p.category_name,
                name: p.name,
                description: p.description,
            })
            .collect();

        let mut export_internships = Vec::with_capacity(internships.len());
        for internship in internships {
            let assigned = self
                .list_internship_evaluation_points(internship.id)
                .await?;
            let evaluation_points = assigned
                .into_iter()
                .map(|a| CatalogExportInternshipPoint {
                    category_name: a.category_name,
                    point_name: a.point_name,
                    is_required: a.is_required,
                    required_evaluation_count: a.required_evaluation_count,
                })
                .collect();
            export_internships.push(CatalogExportInternship {
                name: internship.name,
                description: internship.description,
                track_standby_hours: internship.track_standby_hours,
                track_incidents: internship.track_incidents,
                standby_hours: internship.standby_hours,
                standby_hours_extension: internship.standby_hours_extension,
                incidents: internship.incidents,
                incidents_extension: internship.incidents_extension,
                evaluation_points,
            });
        }

        Ok(CatalogExport {
            version: CATALOG_EXPORT_VERSION,
            exported_at: Some(chrono::Utc::now()),
            categories: export_categories,
            evaluation_points: export_points,
            internships: export_internships,
        })
    }

    /// Import a catalog snapshot. Matching is done by (case-insensitive) name,
    /// so the operation is idempotent: existing rows are reused/updated and
    /// missing rows are created. Runs in a single transaction.
    pub async fn import_catalog(&self, data: &CatalogExport) -> AppResult<CatalogImportResult> {
        if data.version != CATALOG_EXPORT_VERSION {
            return Err(AppError::Validation(format!(
                "Unsupported export version {}; expected {}",
                data.version, CATALOG_EXPORT_VERSION
            )));
        }

        let mut result = CatalogImportResult::default();
        let mut tx = self.pool.begin().await?;

        // Categories keyed by lowercase name for later lookup.
        let mut category_ids: HashMap<String, Uuid> = HashMap::new();
        for category in &data.categories {
            let name = category.name.trim();
            if name.is_empty() {
                return Err(AppError::Validation("Category name cannot be empty".into()));
            }
            let (id, created) = Self::upsert_category_tx(&mut tx, name).await?;
            if created {
                result.categories_created += 1;
            } else {
                result.categories_skipped += 1;
            }
            category_ids.insert(name.to_lowercase(), id);
        }

        // Evaluation points keyed by (category_id, lowercase name).
        let mut point_ids: HashMap<(Uuid, String), Uuid> = HashMap::new();
        for point in &data.evaluation_points {
            let category_name = point.category_name.trim();
            let name = point.name.trim();
            if category_name.is_empty() || name.is_empty() {
                return Err(AppError::Validation(
                    "Evaluation point requires categoryName and name".into(),
                ));
            }
            let category_id = Self::resolve_category_id_tx(
                &mut tx,
                &mut category_ids,
                &mut result,
                category_name,
            )
            .await?;
            let description = point
                .description
                .as_deref()
                .map(str::trim)
                .filter(|d| !d.is_empty());
            let (id, created) =
                Self::upsert_evaluation_point_tx(&mut tx, category_id, name, description).await?;
            if created {
                result.evaluation_points_created += 1;
            } else {
                result.evaluation_points_skipped += 1;
            }
            point_ids.insert((category_id, name.to_lowercase()), id);
        }

        // Internships and their evaluation-point assignments.
        for internship in &data.internships {
            let name = internship.name.trim();
            if name.is_empty() {
                return Err(AppError::Validation(
                    "Internship name cannot be empty".into(),
                ));
            }
            Self::validate_non_negative_i32("standbyHours", internship.standby_hours)?;
            Self::validate_non_negative_i32(
                "standbyHoursExtension",
                internship.standby_hours_extension,
            )?;
            Self::validate_non_negative_i32("incidents", internship.incidents)?;
            Self::validate_non_negative_i32("incidentsExtension", internship.incidents_extension)?;
            Self::validate_capture_tracking(
                internship.track_standby_hours,
                internship.track_incidents,
            )?;
            let description = internship
                .description
                .as_deref()
                .map(str::trim)
                .filter(|d| !d.is_empty());

            let (internship_id, created) =
                Self::upsert_internship_tx(&mut tx, name, description, internship).await?;
            if created {
                result.internships_created += 1;
            } else {
                result.internships_updated += 1;
            }

            for assignment in &internship.evaluation_points {
                let category_name = assignment.category_name.trim();
                let point_name = assignment.point_name.trim();
                if category_name.is_empty() || point_name.is_empty() {
                    return Err(AppError::Validation(
                        "Internship evaluation point requires categoryName and pointName".into(),
                    ));
                }
                let category_id = Self::resolve_category_id_tx(
                    &mut tx,
                    &mut category_ids,
                    &mut result,
                    category_name,
                )
                .await?;
                let key = (category_id, point_name.to_lowercase());
                let point_id = match point_ids.get(&key) {
                    Some(id) => *id,
                    None => {
                        let (id, created) = Self::upsert_evaluation_point_tx(
                            &mut tx,
                            category_id,
                            point_name,
                            None,
                        )
                        .await?;
                        if created {
                            result.evaluation_points_created += 1;
                        }
                        point_ids.insert(key, id);
                        id
                    }
                };
                let required_count = Self::normalize_required_evaluation_count(
                    assignment.is_required,
                    assignment.required_evaluation_count,
                )?;
                sqlx::query(
                    r#"
                    INSERT INTO internship_evaluation_points (
                        internship_id,
                        evaluation_point_id,
                        is_required,
                        required_evaluation_count
                    )
                    VALUES ($1, $2, $3, $4)
                    ON CONFLICT (internship_id, evaluation_point_id)
                    DO UPDATE SET
                        is_required = EXCLUDED.is_required,
                        required_evaluation_count = EXCLUDED.required_evaluation_count,
                        updated_at = NOW()
                    "#,
                )
                .bind(internship_id)
                .bind(point_id)
                .bind(assignment.is_required)
                .bind(required_count)
                .execute(&mut *tx)
                .await?;
                result.assignments_upserted += 1;
            }
        }

        tx.commit().await?;
        Ok(result)
    }

    async fn resolve_category_id_tx(
        tx: &mut Transaction<'_, Postgres>,
        category_ids: &mut HashMap<String, Uuid>,
        result: &mut CatalogImportResult,
        name: &str,
    ) -> AppResult<Uuid> {
        if let Some(id) = category_ids.get(&name.to_lowercase()) {
            return Ok(*id);
        }
        let (id, created) = Self::upsert_category_tx(tx, name).await?;
        if created {
            result.categories_created += 1;
        }
        category_ids.insert(name.to_lowercase(), id);
        Ok(id)
    }

    async fn upsert_category_tx(
        tx: &mut Transaction<'_, Postgres>,
        name: &str,
    ) -> AppResult<(Uuid, bool)> {
        let existing: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM evaluation_point_categories WHERE LOWER(name) = LOWER($1)",
        )
        .bind(name)
        .fetch_optional(&mut **tx)
        .await?;
        if let Some(id) = existing {
            return Ok((id, false));
        }
        let id: Uuid = sqlx::query_scalar(
            "INSERT INTO evaluation_point_categories (name) VALUES ($1) RETURNING id",
        )
        .bind(name)
        .fetch_one(&mut **tx)
        .await?;
        Ok((id, true))
    }

    async fn upsert_evaluation_point_tx(
        tx: &mut Transaction<'_, Postgres>,
        category_id: Uuid,
        name: &str,
        description: Option<&str>,
    ) -> AppResult<(Uuid, bool)> {
        let existing: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM evaluation_points WHERE category_id = $1 AND LOWER(name) = LOWER($2)",
        )
        .bind(category_id)
        .bind(name)
        .fetch_optional(&mut **tx)
        .await?;
        if let Some(id) = existing {
            return Ok((id, false));
        }
        let id: Uuid = sqlx::query_scalar(
            "INSERT INTO evaluation_points (category_id, name, description) VALUES ($1, $2, $3) RETURNING id",
        )
        .bind(category_id)
        .bind(name)
        .bind(description)
        .fetch_one(&mut **tx)
        .await?;
        Ok((id, true))
    }

    async fn upsert_internship_tx(
        tx: &mut Transaction<'_, Postgres>,
        name: &str,
        description: Option<&str>,
        internship: &CatalogExportInternship,
    ) -> AppResult<(Uuid, bool)> {
        let existing: Option<Uuid> =
            sqlx::query_scalar("SELECT id FROM internships WHERE LOWER(name) = LOWER($1)")
                .bind(name)
                .fetch_optional(&mut **tx)
                .await?;

        if let Some(id) = existing {
            sqlx::query(
                r#"
                UPDATE internships
                SET
                    description = $1,
                    track_standby_hours = $2,
                    track_incidents = $3,
                    standby_hours = $4,
                    standby_hours_extension = $5,
                    incidents = $6,
                    incidents_extension = $7,
                    updated_at = NOW()
                WHERE id = $8
                "#,
            )
            .bind(description)
            .bind(internship.track_standby_hours)
            .bind(internship.track_incidents)
            .bind(internship.standby_hours)
            .bind(internship.standby_hours_extension)
            .bind(internship.incidents)
            .bind(internship.incidents_extension)
            .bind(id)
            .execute(&mut **tx)
            .await?;
            return Ok((id, false));
        }

        let id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO internships (
                name,
                description,
                track_standby_hours,
                track_incidents,
                standby_hours,
                standby_hours_extension,
                incidents,
                incidents_extension
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            RETURNING id
            "#,
        )
        .bind(name)
        .bind(description)
        .bind(internship.track_standby_hours)
        .bind(internship.track_incidents)
        .bind(internship.standby_hours)
        .bind(internship.standby_hours_extension)
        .bind(internship.incidents)
        .bind(internship.incidents_extension)
        .fetch_one(&mut **tx)
        .await?;
        Ok((id, true))
    }

    fn normalize_required_evaluation_count(
        is_required: bool,
        required_evaluation_count: Option<i32>,
    ) -> AppResult<Option<i32>> {
        if !is_required {
            return Ok(None);
        }
        let count = required_evaluation_count.unwrap_or(1);
        if count < 1 {
            return Err(AppError::Validation(
                "requiredEvaluationCount must be at least 1".into(),
            ));
        }
        Ok(Some(count))
    }

    async fn get_internship_by_id(&self, internship_id: Uuid) -> AppResult<Uuid> {
        let id: Option<Uuid> = sqlx::query_scalar("SELECT id FROM internships WHERE id = $1")
            .bind(internship_id)
            .fetch_optional(&self.pool)
            .await?;
        id.ok_or(AppError::NotFound("Internship not found".into()))
    }

    async fn validate_main_preceptor_user(
        &self,
        trainee_user_id: Uuid,
        main_preceptor_user_id: Uuid,
    ) -> AppResult<()> {
        if main_preceptor_user_id == trainee_user_id {
            return Err(AppError::Validation(
                "Main preceptor cannot be the same as the trainee".into(),
            ));
        }

        let _ = self.get_user_by_id(main_preceptor_user_id).await?;

        let ok: bool = sqlx::query_scalar(
            r#"
            SELECT EXISTS (
                SELECT 1
                FROM permissions p
                INNER JOIN role_permissions rp ON rp.permission_id = p.id
                INNER JOIN roles r ON r.id = rp.role_id
                INNER JOIN group_roles gr ON gr.role_id = r.id
                INNER JOIN user_groups ug ON ug.group_id = gr.group_id
                WHERE ug.user_id = $1 AND p.name = 'internship_preceptor'
            )
            "#,
        )
        .bind(main_preceptor_user_id)
        .fetch_one(&self.pool)
        .await?;

        if !ok {
            return Err(AppError::Validation(
                "Main preceptor must have internship_preceptor permission".into(),
            ));
        }

        Ok(())
    }

    fn validate_member_internship_status(status: &str) -> AppResult<()> {
        if !matches!(status, "active" | "completed" | "cancelled") {
            return Err(AppError::Validation(
                "Status must be one of: active, completed, cancelled".into(),
            ));
        }
        Ok(())
    }

    fn validate_member_internship_dates(
        started_at: chrono::NaiveDate,
        completed_at: Option<chrono::NaiveDate>,
    ) -> AppResult<()> {
        if let Some(completed) = completed_at {
            if completed < started_at {
                return Err(AppError::Validation(
                    "completedAt must be greater than or equal to startedAt".into(),
                ));
            }
        }
        Ok(())
    }

    fn validate_non_negative_i32(field: &str, value: Option<i32>) -> AppResult<()> {
        if let Some(v) = value {
            if v < 0 {
                return Err(AppError::Validation(format!("{field} must be >= 0")));
            }
        }
        Ok(())
    }

    fn validate_capture_tracking(
        track_standby_hours: bool,
        track_incidents: bool,
    ) -> AppResult<()> {
        if !track_standby_hours && !track_incidents {
            return Err(AppError::Validation(
                "At least one capture type (standby hours or interventions) must be enabled".into(),
            ));
        }
        Ok(())
    }

    async fn get_category_by_id(&self, category_id: Uuid) -> AppResult<Uuid> {
        let id: Option<Uuid> =
            sqlx::query_scalar("SELECT id FROM evaluation_point_categories WHERE id = $1")
                .bind(category_id)
                .fetch_optional(&self.pool)
                .await?;
        id.ok_or(AppError::NotFound("Category not found".into()))
    }

    async fn get_evaluation_point_by_id(
        &self,
        point_id: Uuid,
    ) -> AppResult<EvaluationPointListItem> {
        let item = sqlx::query_as::<_, EvaluationPointListItem>(
            r#"
            SELECT
                ep.id,
                ep.category_id,
                c.name as category_name,
                ep.name,
                ep.description,
                ep.created_at,
                (SELECT COUNT(*)::INT FROM internship_evaluation_points iep
                 WHERE iep.evaluation_point_id = ep.id) AS internship_count
            FROM evaluation_points ep
            JOIN evaluation_point_categories c ON c.id = ep.category_id
            WHERE ep.id = $1
            "#,
        )
        .bind(point_id)
        .fetch_optional(&self.pool)
        .await?;
        item.ok_or(AppError::NotFound("Evaluation point not found".into()))
    }
}
