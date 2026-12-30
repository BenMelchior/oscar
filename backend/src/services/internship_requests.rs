//! Trainee → preceptor requests: roster shifts, evaluation points, extension hours on completion.

use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::{PgPool, Row};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::services::roster::{MyCurrentShiftResponse, RosterAssignmentResponse, RosterService};

/// What a trainee submits to open an internship evaluation request.
#[derive(Debug, Clone, Copy)]
pub struct NewInternshipRequest<'a> {
    pub member_internship_id: Uuid,
    pub capture_mode: &'a str,
    pub shift_ids: &'a [Uuid],
    pub alarm_ids: &'a [Uuid],
    pub preceptor_user_id: Uuid,
    pub evaluation_point_ids: &'a [Uuid],
}

#[derive(Clone)]
pub struct InternshipRequestService {
    pool: PgPool,
}

impl InternshipRequestService {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn get_active_member_internship_for_user(
        &self,
        user_id: Uuid,
    ) -> AppResult<Option<ActiveMemberInternshipSummary>> {
        let row = sqlx::query(
            r#"
            SELECT mi.id, mi.internship_id, i.name AS internship_name
            FROM member_internships mi
            JOIN internships i ON i.id = mi.internship_id
            WHERE mi.user_id = $1 AND mi.status = 'active'
            ORDER BY mi.started_at DESC
            LIMIT 1
            "#,
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(|r| ActiveMemberInternshipSummary {
            id: r.get("id"),
            internship_id: r.get("internship_id"),
            internship_name: r.get("internship_name"),
        }))
    }

    pub async fn get_member_internship_for_user(
        &self,
        user_id: Uuid,
        member_internship_id: Uuid,
    ) -> AppResult<ActiveMemberInternshipSummary> {
        let row = sqlx::query(
            r#"
            SELECT mi.id, mi.internship_id, i.name AS internship_name
            FROM member_internships mi
            JOIN internships i ON i.id = mi.internship_id
            WHERE mi.id = $1 AND mi.user_id = $2 AND mi.status = 'active'
            "#,
        )
        .bind(member_internship_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;

        row.map(|r| ActiveMemberInternshipSummary {
            id: r.get("id"),
            internship_id: r.get("internship_id"),
            internship_name: r.get("internship_name"),
        })
        .ok_or_else(|| AppError::Validation("Active member internship not found".into()))
    }

    pub async fn list_active_member_internships_for_user(
        &self,
        user_id: Uuid,
    ) -> AppResult<Vec<ActiveMemberInternshipListItem>> {
        let items = sqlx::query_as::<_, ActiveMemberInternshipListItem>(
            r#"
            SELECT
                mi.id,
                mi.internship_id,
                i.name AS internship_name,
                mi.started_at,
                i.track_standby_hours,
                i.track_incidents
            FROM member_internships mi
            JOIN internships i ON i.id = mi.internship_id
            WHERE mi.user_id = $1 AND mi.status = 'active'
            ORDER BY mi.started_at DESC, i.name
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(items)
    }

    pub async fn list_member_internships_for_user(
        &self,
        user_id: Uuid,
    ) -> AppResult<Vec<MemberInternshipListItem>> {
        let items = sqlx::query_as::<_, MemberInternshipListItem>(
            r#"
            SELECT
                mi.id,
                mi.internship_id,
                i.name AS internship_name,
                mi.started_at,
                mi.completed_at,
                mi.status
            FROM member_internships mi
            JOIN internships i ON i.id = mi.internship_id
            WHERE mi.user_id = $1
              AND mi.status IN ('active', 'completed')
            ORDER BY
                CASE mi.status WHEN 'active' THEN 0 ELSE 1 END,
                mi.started_at DESC,
                i.name
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(items)
    }

    pub async fn get_owned_member_internship_for_user(
        &self,
        user_id: Uuid,
        member_internship_id: Uuid,
    ) -> AppResult<MemberInternshipListItem> {
        let row = sqlx::query_as::<_, MemberInternshipListItem>(
            r#"
            SELECT
                mi.id,
                mi.internship_id,
                i.name AS internship_name,
                mi.started_at,
                mi.completed_at,
                mi.status
            FROM member_internships mi
            JOIN internships i ON i.id = mi.internship_id
            WHERE mi.id = $1
              AND mi.user_id = $2
              AND mi.status IN ('active', 'completed')
            "#,
        )
        .bind(member_internship_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;

        row.ok_or_else(|| AppError::NotFound("Member internship not found".into()))
    }

    pub async fn list_evaluation_stats_for_member_internship(
        &self,
        user_id: Uuid,
        member_internship_id: Uuid,
    ) -> AppResult<MemberInternshipEvaluationStats> {
        self.get_owned_member_internship_for_user(user_id, member_internship_id)
            .await?;
        self.list_evaluation_stats_for_member_internship_by_id(member_internship_id)
            .await
    }

    pub async fn list_evaluation_stats_for_member_internship_by_id(
        &self,
        member_internship_id: Uuid,
    ) -> AppResult<MemberInternshipEvaluationStats> {
        let head = self
            .get_member_internship_head(member_internship_id)
            .await?;

        let points = sqlx::query_as::<_, MemberInternshipEvaluationStatItem>(
            r#"
            SELECT
                iep.evaluation_point_id,
                ep.name AS point_name,
                ep.description AS point_description,
                c.id AS category_id,
                c.name AS category_name,
                iep.is_required,
                iep.required_evaluation_count,
                COUNT(ipre.evaluation_point_id)::INT AS feedback_count,
                AVG(ipre.stars)::FLOAT8 AS average_stars
            FROM member_internships mi
            JOIN internship_evaluation_points iep ON iep.internship_id = mi.internship_id
            JOIN evaluation_points ep ON ep.id = iep.evaluation_point_id
            JOIN evaluation_point_categories c ON c.id = ep.category_id
            LEFT JOIN internship_preceptor_requests ipr
                ON ipr.member_internship_id = mi.id
               AND ipr.status = 'completed'
            LEFT JOIN internship_preceptor_request_evaluations ipre
                ON ipre.request_id = ipr.id
               AND ipre.evaluation_point_id = iep.evaluation_point_id
            WHERE mi.id = $1
            GROUP BY
                iep.evaluation_point_id,
                ep.name,
                ep.description,
                c.id,
                c.name,
                iep.is_required,
                iep.required_evaluation_count
            ORDER BY c.name, ep.name
            "#,
        )
        .bind(member_internship_id)
        .fetch_all(&self.pool)
        .await?;

        let progress = sqlx::query_as::<_, MemberInternshipProgress>(
            r#"
            SELECT
                (
                    i.standby_hours + COALESCE((
                        SELECT SUM(mip.standby_hours)::INT
                        FROM member_internship_prolongations mip
                        WHERE mip.member_internship_id = mi.id
                    ), 0)
                ) AS required_standby_hours,
                COALESCE((
                    SELECT SUM(mic.standby_hours_extension)::INT
                    FROM member_internship_completions mic
                    WHERE mic.member_internship_id = mi.id
                ), 0) AS completed_standby_hours,
                (
                    i.incidents + COALESCE((
                        SELECT SUM(mip.incidents)::INT
                        FROM member_internship_prolongations mip
                        WHERE mip.member_internship_id = mi.id
                    ), 0)
                ) AS required_incidents,
                COALESCE((
                    SELECT SUM(mic.incidents_extension)::INT
                    FROM member_internship_completions mic
                    WHERE mic.member_internship_id = mi.id
                ), 0) AS completed_incidents
            FROM member_internships mi
            JOIN internships i ON i.id = mi.internship_id
            WHERE mi.id = $1
            "#,
        )
        .bind(member_internship_id)
        .fetch_one(&self.pool)
        .await?;

        Ok(MemberInternshipEvaluationStats::from_head_and_points(
            head, progress, points,
        ))
    }

    async fn get_member_internship_head(
        &self,
        member_internship_id: Uuid,
    ) -> AppResult<MemberInternshipListItem> {
        let row = sqlx::query_as::<_, MemberInternshipListItem>(
            r#"
            SELECT
                mi.id,
                mi.internship_id,
                i.name AS internship_name,
                mi.started_at,
                mi.completed_at,
                mi.status
            FROM member_internships mi
            JOIN internships i ON i.id = mi.internship_id
            WHERE mi.id = $1
            "#,
        )
        .bind(member_internship_id)
        .fetch_optional(&self.pool)
        .await?;

        row.ok_or_else(|| AppError::NotFound("Member internship not found".into()))
    }

    pub async fn list_evaluation_feedbacks_for_point(
        &self,
        user_id: Uuid,
        member_internship_id: Uuid,
        evaluation_point_id: Uuid,
    ) -> AppResult<Vec<MemberInternshipEvaluationFeedbackItem>> {
        self.get_owned_member_internship_for_user(user_id, member_internship_id)
            .await?;
        self.list_evaluation_feedbacks_for_point_by_id(member_internship_id, evaluation_point_id)
            .await
    }

    pub async fn list_evaluation_feedbacks_for_point_by_id(
        &self,
        member_internship_id: Uuid,
        evaluation_point_id: Uuid,
    ) -> AppResult<Vec<MemberInternshipEvaluationFeedbackItem>> {
        let on_template: bool = sqlx::query_scalar(
            r#"
            SELECT EXISTS (
                SELECT 1
                FROM member_internships mi
                JOIN internship_evaluation_points iep ON iep.internship_id = mi.internship_id
                WHERE mi.id = $1
                  AND iep.evaluation_point_id = $2
            )
            "#,
        )
        .bind(member_internship_id)
        .bind(evaluation_point_id)
        .fetch_one(&self.pool)
        .await?;

        if !on_template {
            return Err(AppError::NotFound(
                "Evaluation point not found for this internship".into(),
            ));
        }

        let items = sqlx::query_as::<_, MemberInternshipEvaluationFeedbackItem>(
            r#"
            SELECT
                ipr.id AS request_id,
                ipre.stars,
                ipre.comment,
                ipr.completed_at,
                pu.handle AS preceptor_handle,
                COALESCE(
                    NULLIF(TRIM(COALESCE(pu.firstname, '') || ' ' || COALESCE(pu.name, '')), ''),
                    pu.handle
                ) AS preceptor_display_name
            FROM member_internships mi
            JOIN internship_preceptor_requests ipr ON ipr.member_internship_id = mi.id
            JOIN internship_preceptor_request_evaluations ipre ON ipre.request_id = ipr.id
            JOIN users pu ON pu.id = ipr.preceptor_user_id
            WHERE mi.id = $1
              AND ipr.status = 'completed'
              AND ipre.evaluation_point_id = $2
            ORDER BY ipr.completed_at DESC NULLS LAST, ipr.created_at DESC
            "#,
        )
        .bind(member_internship_id)
        .bind(evaluation_point_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(items)
    }

    pub async fn list_template_points_for_internship(
        &self,
        internship_id: Uuid,
    ) -> AppResult<Vec<TemplateEvaluationPointItem>> {
        let items = sqlx::query_as::<_, TemplateEvaluationPointItem>(
            r#"
            SELECT
                iep.evaluation_point_id,
                iep.is_required,
                ep.name AS point_name,
                ep.description AS point_description,
                c.id AS category_id,
                c.name AS category_name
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

    pub async fn create_request(
        &self,
        trainee_user_id: Uuid,
        request: NewInternshipRequest<'_>,
    ) -> AppResult<Uuid> {
        let NewInternshipRequest {
            member_internship_id,
            capture_mode,
            shift_ids,
            alarm_ids,
            preceptor_user_id,
            evaluation_point_ids,
        } = request;
        let capture_mode = capture_mode.trim().to_lowercase();
        if capture_mode != "shifts" && capture_mode != "interventions" {
            return Err(AppError::Validation(
                "captureMode must be 'shifts' or 'interventions'".into(),
            ));
        }
        if evaluation_point_ids.is_empty() {
            return Err(AppError::Validation(
                "At least one evaluation point is required".into(),
            ));
        }

        let active = self
            .get_member_internship_for_user(trainee_user_id, member_internship_id)
            .await?;

        let internship = self.get_internship_config(active.internship_id).await?;

        let (shift_ids, alarm_ids): (Vec<Uuid>, Vec<Uuid>) = match capture_mode.as_str() {
            "shifts" => {
                if !internship.track_standby_hours {
                    return Err(AppError::Validation(
                        "This internship does not track standby hours".into(),
                    ));
                }
                if shift_ids.is_empty() {
                    return Err(AppError::Validation(
                        "At least one shift is required".into(),
                    ));
                }
                if !alarm_ids.is_empty() {
                    return Err(AppError::Validation(
                        "alarmIds must be empty for shift-based requests".into(),
                    ));
                }
                (shift_ids.to_vec(), Vec::new())
            }
            "interventions" => {
                if !internship.track_incidents {
                    return Err(AppError::Validation(
                        "This internship does not track interventions".into(),
                    ));
                }
                if alarm_ids.len() != 1 {
                    return Err(AppError::Validation(
                        "Exactly one intervention is required".into(),
                    ));
                }
                let resolved_shifts = self
                    .resolve_shift_ids_for_alarms(trainee_user_id, alarm_ids)
                    .await?;
                (resolved_shifts, alarm_ids.to_vec())
            }
            _ => unreachable!(),
        };

        if preceptor_user_id == trainee_user_id {
            return Err(AppError::Validation(
                "Preceptor cannot be the same as trainee".into(),
            ));
        }

        let internship_id = active.internship_id;
        let member_internship_id = active.id;

        self.validate_evaluation_points(internship_id, evaluation_point_ids)
            .await?;
        self.validate_shifts_for_trainee(trainee_user_id, &shift_ids)
            .await?;
        if !alarm_ids.is_empty() {
            self.validate_alarms_for_trainee(trainee_user_id, &alarm_ids)
                .await?;
            self.ensure_alarms_not_already_used(member_internship_id, &alarm_ids)
                .await?;
        }
        self.validate_preceptor_on_shifts(preceptor_user_id, &shift_ids)
            .await?;
        self.validate_preceptor_has_internship_preceptor_permission(preceptor_user_id)
            .await?;
        self.ensure_shifts_not_already_used(member_internship_id, &shift_ids)
            .await?;

        let mut tx = self.pool.begin().await?;

        let request_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO internship_preceptor_requests (
                member_internship_id, trainee_user_id, preceptor_user_id, status, capture_mode
            )
            VALUES ($1, $2, $3, 'pending', $4)
            RETURNING id
            "#,
        )
        .bind(member_internship_id)
        .bind(trainee_user_id)
        .bind(preceptor_user_id)
        .bind(&capture_mode)
        .fetch_one(&mut *tx)
        .await?;

        for sid in &shift_ids {
            sqlx::query(
                r#"
                INSERT INTO internship_preceptor_request_shifts (request_id, roster_shift_id)
                VALUES ($1, $2)
                "#,
            )
            .bind(request_id)
            .bind(sid)
            .execute(&mut *tx)
            .await?;
        }

        for aid in &alarm_ids {
            sqlx::query(
                r#"
                INSERT INTO internship_preceptor_request_interventions (request_id, alarm_id)
                VALUES ($1, $2)
                "#,
            )
            .bind(request_id)
            .bind(aid)
            .execute(&mut *tx)
            .await?;
        }

        for pid in evaluation_point_ids {
            sqlx::query(
                r#"
                INSERT INTO internship_preceptor_request_points (request_id, evaluation_point_id)
                VALUES ($1, $2)
                "#,
            )
            .bind(request_id)
            .bind(pid)
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;
        Ok(request_id)
    }

    pub async fn create_manual_training_evaluation(
        &self,
        evaluator_user_id: Uuid,
        member_internship_id: Uuid,
        evaluations: &[(Uuid, i16, Option<String>)],
    ) -> AppResult<Uuid> {
        if evaluations.is_empty() {
            return Err(AppError::Validation(
                "At least one evaluation point is required".into(),
            ));
        }

        self.validate_evaluator_can_create_manual(evaluator_user_id)
            .await?;

        let active = self
            .get_active_member_internship_by_id(member_internship_id)
            .await?;

        let point_ids: Vec<Uuid> = evaluations.iter().map(|(pid, _, _)| *pid).collect();
        self.validate_evaluation_points(active.internship_id, &point_ids)
            .await?;

        let mut seen = std::collections::HashSet::new();
        for (pid, stars, _) in evaluations {
            if *stars < 1 || *stars > 5 {
                return Err(AppError::Validation("Stars must be between 1 and 5".into()));
            }
            if !seen.insert(*pid) {
                return Err(AppError::Validation(
                    "Duplicate evaluation point in payload".into(),
                ));
            }
        }

        let mut tx = self.pool.begin().await?;

        let request_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO internship_preceptor_requests (
                member_internship_id,
                trainee_user_id,
                preceptor_user_id,
                status,
                capture_mode,
                completed_at
            )
            VALUES ($1, $2, $3, 'completed', 'training', NOW())
            RETURNING id
            "#,
        )
        .bind(member_internship_id)
        .bind(active.user_id)
        .bind(evaluator_user_id)
        .fetch_one(&mut *tx)
        .await?;

        for (pid, stars, comment) in evaluations {
            sqlx::query(
                r#"
                INSERT INTO internship_preceptor_request_points (request_id, evaluation_point_id)
                VALUES ($1, $2)
                "#,
            )
            .bind(request_id)
            .bind(pid)
            .execute(&mut *tx)
            .await?;

            sqlx::query(
                r#"
                INSERT INTO internship_preceptor_request_evaluations
                    (request_id, evaluation_point_id, stars, comment)
                VALUES ($1, $2, $3, $4)
                "#,
            )
            .bind(request_id)
            .bind(pid)
            .bind(stars)
            .bind(comment)
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;
        Ok(request_id)
    }

    async fn get_active_member_internship_by_id(
        &self,
        member_internship_id: Uuid,
    ) -> AppResult<ActiveMemberInternshipRecord> {
        let row = sqlx::query_as::<_, ActiveMemberInternshipRecord>(
            r#"
            SELECT mi.user_id, mi.internship_id
            FROM member_internships mi
            JOIN internships i ON i.id = mi.internship_id
            WHERE mi.id = $1 AND mi.status = 'active'
            "#,
        )
        .bind(member_internship_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| AppError::Validation("Active member internship not found".into()))?;

        Ok(row)
    }

    async fn validate_evaluator_can_create_manual(&self, user_id: Uuid) -> AppResult<()> {
        let ok: bool = sqlx::query_scalar(
            r#"
            SELECT EXISTS (
                SELECT 1
                FROM permissions p
                INNER JOIN role_permissions rp ON rp.permission_id = p.id
                INNER JOIN group_roles gr ON gr.role_id = rp.role_id
                INNER JOIN user_groups ug ON ug.group_id = gr.group_id
                WHERE ug.user_id = $1
                  AND p.name IN ('internship_preceptor', 'internship_shift_companion')
            )
            "#,
        )
        .bind(user_id)
        .fetch_one(&self.pool)
        .await?;

        if !ok {
            return Err(AppError::Forbidden(
                "Only preceptors or shift companions can create manual training evaluations".into(),
            ));
        }
        Ok(())
    }

    async fn validate_evaluation_points(
        &self,
        internship_id: Uuid,
        selected: &[Uuid],
    ) -> AppResult<()> {
        let allowed: Vec<Uuid> = sqlx::query_scalar(
            "SELECT evaluation_point_id FROM internship_evaluation_points WHERE internship_id = $1",
        )
        .bind(internship_id)
        .fetch_all(&self.pool)
        .await?;

        let allowed_set: std::collections::HashSet<_> = allowed.iter().copied().collect();
        for p in selected {
            if !allowed_set.contains(p) {
                return Err(AppError::Validation(
                    "Evaluation point is not part of this internship template".into(),
                ));
            }
        }

        Ok(())
    }

    async fn validate_shifts_for_trainee(
        &self,
        trainee_user_id: Uuid,
        shift_ids: &[Uuid],
    ) -> AppResult<()> {
        for sid in shift_ids {
            let ok: Option<bool> = sqlx::query_scalar(
                r#"
                SELECT true
                FROM roster_assignments ra
                JOIN roster_shifts rs ON rs.id = ra.roster_shift_id
                WHERE ra.user_id = $1 AND ra.roster_shift_id = $2
                  AND rs.end_at <= NOW()
                  AND rs.end_at >= (NOW() - INTERVAL '7 days')
                "#,
            )
            .bind(trainee_user_id)
            .bind(sid)
            .fetch_optional(&self.pool)
            .await?;

            if ok.is_none() {
                return Err(AppError::Validation(format!(
                    "Shift {sid} is not assigned to you, not completed, or outside the last 7 days"
                )));
            }
        }
        Ok(())
    }

    async fn validate_preceptor_on_shifts(
        &self,
        preceptor_user_id: Uuid,
        shift_ids: &[Uuid],
    ) -> AppResult<()> {
        let ok: bool = sqlx::query_scalar(
            r#"
            SELECT EXISTS (
                SELECT 1 FROM roster_assignments
                WHERE user_id = $1 AND roster_shift_id = ANY($2)
            )
            "#,
        )
        .bind(preceptor_user_id)
        .bind(shift_ids)
        .fetch_one(&self.pool)
        .await?;

        if !ok {
            return Err(AppError::Validation(
                "Preceptor must be assigned to at least one of the selected shifts".into(),
            ));
        }
        Ok(())
    }

    async fn validate_preceptor_has_internship_preceptor_permission(
        &self,
        preceptor_user_id: Uuid,
    ) -> AppResult<()> {
        let ok: bool = sqlx::query_scalar(
            r#"
            SELECT EXISTS (
                SELECT 1
                FROM permissions p
                INNER JOIN role_permissions rp ON rp.permission_id = p.id
                INNER JOIN group_roles gr ON gr.role_id = rp.role_id
                INNER JOIN user_groups ug ON ug.group_id = gr.group_id
                WHERE ug.user_id = $1 AND p.name = 'internship_preceptor'
            )
            "#,
        )
        .bind(preceptor_user_id)
        .fetch_one(&self.pool)
        .await?;

        if !ok {
            return Err(AppError::Validation(
                "Preceptor must have internship_preceptor permission".into(),
            ));
        }
        Ok(())
    }

    /// Coworkers on the given shifts who may receive a request (have `internship_preceptor`).
    pub async fn list_preceptor_candidates(
        &self,
        trainee_user_id: Uuid,
        shift_ids: &[Uuid],
    ) -> AppResult<Vec<PreceptorCandidate>> {
        if shift_ids.is_empty() {
            return Err(AppError::Validation(
                "At least one shift id is required".into(),
            ));
        }
        self.validate_shifts_for_trainee(trainee_user_id, shift_ids)
            .await?;

        let rows = sqlx::query_as::<_, PreceptorCandidate>(
            r#"
            SELECT DISTINCT
                u.id AS user_id,
                u.handle AS user_handle,
                COALESCE(
                    NULLIF(TRIM(COALESCE(u.firstname, '') || ' ' || COALESCE(u.name, '')), ''),
                    u.handle
                ) AS display_name
            FROM users u
            INNER JOIN roster_assignments ra ON ra.user_id = u.id
            WHERE ra.roster_shift_id = ANY($1)
              AND u.id != $2
              AND u.is_active = true
              AND EXISTS (
                SELECT 1
                FROM permissions p
                INNER JOIN role_permissions rp ON rp.permission_id = p.id
                INNER JOIN group_roles gr ON gr.role_id = rp.role_id
                INNER JOIN user_groups ug ON ug.group_id = gr.group_id
                WHERE ug.user_id = u.id AND p.name = 'internship_preceptor'
              )
            ORDER BY display_name
            "#,
        )
        .bind(shift_ids)
        .bind(trainee_user_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows)
    }

    pub async fn list_reserved_shift_ids_for_user(
        &self,
        user_id: Uuid,
        member_internship_id: Option<Uuid>,
    ) -> AppResult<Vec<Uuid>> {
        let shift_ids = sqlx::query_scalar(
            r#"
            SELECT DISTINCT iprs.roster_shift_id
            FROM internship_preceptor_request_shifts iprs
            JOIN internship_preceptor_requests ipr ON ipr.id = iprs.request_id
            JOIN member_internships mi ON mi.id = ipr.member_internship_id
            WHERE mi.user_id = $1
              AND ipr.status IN ('pending', 'completed')
              AND ($2::uuid IS NULL OR ipr.member_internship_id = $2)
            ORDER BY iprs.roster_shift_id
            "#,
        )
        .bind(user_id)
        .bind(member_internship_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(shift_ids)
    }

    pub async fn list_trainee_interventions(
        &self,
        trainee_user_id: Uuid,
    ) -> AppResult<Vec<RequestInterventionItem>> {
        let mut rows = sqlx::query_as::<_, RequestInterventionRow>(
            r#"
            SELECT DISTINCT ON (a.id)
                a.id,
                a.incident_number,
                a.keyword,
                a.description,
                a.target_locality,
                a.target_municipality,
                a.resource_called,
                a.alarm_datetime,
                rs.id AS roster_shift_id,
                u.name AS unit_name
            FROM roster_assignments ra
            JOIN roster_shifts rs ON rs.id = ra.roster_shift_id
            JOIN units u ON u.id = rs.unit_id
            JOIN alarms a ON (
                a.roster_id = rs.id
                OR (
                    a.alarm_datetime IS NOT NULL
                    AND a.alarm_datetime >= rs.start_at
                    AND a.alarm_datetime <= rs.end_at
                    AND upper(u.name) = ANY(alarm_resource_units(a.resource_called))
                )
            )
            WHERE ra.user_id = $1
              AND rs.end_at <= NOW()
              AND rs.end_at >= (NOW() - INTERVAL '7 days')
            ORDER BY a.id, a.alarm_datetime ASC NULLS LAST, rs.start_at ASC
            "#,
        )
        .bind(trainee_user_id)
        .fetch_all(&self.pool)
        .await?;

        rows.sort_by(|a, b| {
            a.alarm_datetime
                .cmp(&b.alarm_datetime)
                .then_with(|| a.incident_number.cmp(&b.incident_number))
        });

        self.enrich_interventions_with_shift_members(rows).await
    }

    pub async fn list_reserved_alarm_ids_for_user(
        &self,
        user_id: Uuid,
        member_internship_id: Option<Uuid>,
    ) -> AppResult<Vec<Uuid>> {
        let alarm_ids = sqlx::query_scalar(
            r#"
            SELECT DISTINCT ipri.alarm_id
            FROM internship_preceptor_request_interventions ipri
            JOIN internship_preceptor_requests ipr ON ipr.id = ipri.request_id
            JOIN member_internships mi ON mi.id = ipr.member_internship_id
            WHERE mi.user_id = $1
              AND ipr.status IN ('pending', 'completed')
              AND ($2::uuid IS NULL OR ipr.member_internship_id = $2)
            ORDER BY ipri.alarm_id
            "#,
        )
        .bind(user_id)
        .bind(member_internship_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(alarm_ids)
    }

    async fn get_internship_config(
        &self,
        internship_id: Uuid,
    ) -> AppResult<InternshipCaptureConfig> {
        sqlx::query_as::<_, InternshipCaptureConfig>(
            r#"
            SELECT track_standby_hours, track_incidents
            FROM internships
            WHERE id = $1
            "#,
        )
        .bind(internship_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Internship not found".into()))
    }

    async fn resolve_shift_ids_for_alarms(
        &self,
        trainee_user_id: Uuid,
        alarm_ids: &[Uuid],
    ) -> AppResult<Vec<Uuid>> {
        let shift_ids = sqlx::query_scalar(
            r#"
            SELECT DISTINCT rs.id
            FROM alarms a
            JOIN roster_shifts rs ON (
                a.roster_id = rs.id
                OR (
                    a.alarm_datetime IS NOT NULL
                    AND a.alarm_datetime >= rs.start_at
                    AND a.alarm_datetime <= rs.end_at
                    AND upper((
                        SELECT u.name FROM units u WHERE u.id = rs.unit_id
                    )) = ANY(alarm_resource_units(a.resource_called))
                )
            )
            JOIN roster_assignments ra ON ra.roster_shift_id = rs.id AND ra.user_id = $2
            WHERE a.id = ANY($1)
              AND rs.end_at <= NOW()
              AND rs.end_at >= (NOW() - INTERVAL '7 days')
            "#,
        )
        .bind(alarm_ids)
        .bind(trainee_user_id)
        .fetch_all(&self.pool)
        .await?;

        if shift_ids.len() != alarm_ids.len() && shift_ids.is_empty() {
            return Err(AppError::Validation(
                "Could not resolve shifts for the selected interventions".into(),
            ));
        }
        if shift_ids.is_empty() {
            return Err(AppError::Validation(
                "Selected interventions are not on your completed shifts from the last 7 days"
                    .into(),
            ));
        }
        Ok(shift_ids)
    }

    async fn validate_alarms_for_trainee(
        &self,
        trainee_user_id: Uuid,
        alarm_ids: &[Uuid],
    ) -> AppResult<()> {
        for aid in alarm_ids {
            let ok: Option<bool> = sqlx::query_scalar(
                r#"
                SELECT true
                FROM alarms a
                JOIN roster_shifts rs ON (
                    a.roster_id = rs.id
                    OR (
                        a.alarm_datetime IS NOT NULL
                        AND a.alarm_datetime >= rs.start_at
                        AND a.alarm_datetime <= rs.end_at
                        AND upper((
                            SELECT u.name FROM units u WHERE u.id = rs.unit_id
                        )) = ANY(alarm_resource_units(a.resource_called))
                    )
                )
                JOIN roster_assignments ra ON ra.roster_shift_id = rs.id AND ra.user_id = $2
                WHERE a.id = $1
                  AND rs.end_at <= NOW()
                  AND rs.end_at >= (NOW() - INTERVAL '7 days')
                "#,
            )
            .bind(aid)
            .bind(trainee_user_id)
            .fetch_optional(&self.pool)
            .await?;

            if ok.is_none() {
                return Err(AppError::Validation(format!(
                    "Intervention {aid} is not on your completed shifts from the last 7 days"
                )));
            }
        }
        Ok(())
    }

    async fn ensure_alarms_not_already_used(
        &self,
        member_internship_id: Uuid,
        alarm_ids: &[Uuid],
    ) -> AppResult<()> {
        let conflict: Option<Uuid> = sqlx::query_scalar(
            r#"
            SELECT ipri.alarm_id
            FROM internship_preceptor_request_interventions ipri
            JOIN internship_preceptor_requests ipr ON ipr.id = ipri.request_id
            WHERE ipr.member_internship_id = $1
              AND ipr.status IN ('pending', 'completed')
              AND ipri.alarm_id = ANY($2)
            LIMIT 1
            "#,
        )
        .bind(member_internship_id)
        .bind(alarm_ids)
        .fetch_optional(&self.pool)
        .await?;

        if let Some(aid) = conflict {
            return Err(AppError::Validation(format!(
                "Intervention {aid} is already part of another pending or completed request"
            )));
        }
        Ok(())
    }

    async fn ensure_shifts_not_already_used(
        &self,
        member_internship_id: Uuid,
        shift_ids: &[Uuid],
    ) -> AppResult<()> {
        let conflict: Option<Uuid> = sqlx::query_scalar(
            r#"
            SELECT iprs.roster_shift_id
            FROM internship_preceptor_request_shifts iprs
            JOIN internship_preceptor_requests ipr ON ipr.id = iprs.request_id
            WHERE ipr.member_internship_id = $1
              AND ipr.status IN ('pending', 'completed')
              AND iprs.roster_shift_id = ANY($2)
            LIMIT 1
            "#,
        )
        .bind(member_internship_id)
        .bind(shift_ids)
        .fetch_optional(&self.pool)
        .await?;

        if let Some(sid) = conflict {
            return Err(AppError::Validation(format!(
                "Shift {sid} is already part of another pending or completed request"
            )));
        }
        Ok(())
    }

    pub async fn list_for_trainee(&self, trainee_user_id: Uuid) -> AppResult<Vec<RequestListItem>> {
        sqlx::query_as::<_, RequestListItem>(
            r#"
            SELECT
                ipr.id,
                ipr.status,
                ipr.capture_mode,
                ipr.created_at,
                ipr.completed_at,
                ipr.member_internship_id,
                i.id AS internship_id,
                i.name AS internship_name,
                ipr.trainee_user_id,
                tu.handle AS trainee_handle,
                COALESCE(NULLIF(TRIM(COALESCE(tu.firstname, '') || ' ' || COALESCE(tu.name, '')), ''), tu.handle) AS trainee_display_name,
                ipr.preceptor_user_id,
                pu.handle AS preceptor_handle,
                COALESCE(NULLIF(TRIM(COALESCE(pu.firstname, '') || ' ' || COALESCE(pu.name, '')), ''), pu.handle) AS preceptor_display_name,
                (
                    SELECT COALESCE(
                        SUM(
                            GREATEST(
                                0,
                                EXTRACT(EPOCH FROM (rs.end_at - rs.start_at)) / 60
                            )
                        ),
                        0
                    )::INT
                    FROM internship_preceptor_request_shifts s
                    JOIN roster_shifts rs ON rs.id = s.roster_shift_id
                    WHERE s.request_id = ipr.id
                ) AS shift_total_minutes,
                (SELECT COUNT(*)::INT FROM internship_preceptor_request_points p WHERE p.request_id = ipr.id) AS point_count
            FROM internship_preceptor_requests ipr
            JOIN member_internships mi ON mi.id = ipr.member_internship_id
            JOIN internships i ON i.id = mi.internship_id
            JOIN users tu ON tu.id = ipr.trainee_user_id
            JOIN users pu ON pu.id = ipr.preceptor_user_id
            WHERE ipr.trainee_user_id = $1
            ORDER BY ipr.created_at DESC
            LIMIT 100
            "#,
        )
        .bind(trainee_user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    pub async fn list_for_preceptor(
        &self,
        preceptor_user_id: Uuid,
    ) -> AppResult<Vec<RequestListItem>> {
        sqlx::query_as::<_, RequestListItem>(
            r#"
            SELECT
                ipr.id,
                ipr.status,
                ipr.capture_mode,
                ipr.created_at,
                ipr.completed_at,
                ipr.member_internship_id,
                i.id AS internship_id,
                i.name AS internship_name,
                ipr.trainee_user_id,
                tu.handle AS trainee_handle,
                COALESCE(NULLIF(TRIM(COALESCE(tu.firstname, '') || ' ' || COALESCE(tu.name, '')), ''), tu.handle) AS trainee_display_name,
                ipr.preceptor_user_id,
                pu.handle AS preceptor_handle,
                COALESCE(NULLIF(TRIM(COALESCE(pu.firstname, '') || ' ' || COALESCE(pu.name, '')), ''), pu.handle) AS preceptor_display_name,
                (
                    SELECT COALESCE(
                        SUM(
                            GREATEST(
                                0,
                                EXTRACT(EPOCH FROM (rs.end_at - rs.start_at)) / 60
                            )
                        ),
                        0
                    )::INT
                    FROM internship_preceptor_request_shifts s
                    JOIN roster_shifts rs ON rs.id = s.roster_shift_id
                    WHERE s.request_id = ipr.id
                ) AS shift_total_minutes,
                (SELECT COUNT(*)::INT FROM internship_preceptor_request_points p WHERE p.request_id = ipr.id) AS point_count
            FROM internship_preceptor_requests ipr
            JOIN member_internships mi ON mi.id = ipr.member_internship_id
            JOIN internships i ON i.id = mi.internship_id
            JOIN users tu ON tu.id = ipr.trainee_user_id
            JOIN users pu ON pu.id = ipr.preceptor_user_id
            WHERE ipr.preceptor_user_id = $1
            ORDER BY ipr.created_at DESC
            LIMIT 100
            "#,
        )
        .bind(preceptor_user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    pub async fn list_all(&self) -> AppResult<Vec<RequestListItem>> {
        sqlx::query_as::<_, RequestListItem>(
            r#"
            SELECT
                ipr.id,
                ipr.status,
                ipr.capture_mode,
                ipr.created_at,
                ipr.completed_at,
                ipr.member_internship_id,
                i.id AS internship_id,
                i.name AS internship_name,
                ipr.trainee_user_id,
                tu.handle AS trainee_handle,
                COALESCE(NULLIF(TRIM(COALESCE(tu.firstname, '') || ' ' || COALESCE(tu.name, '')), ''), tu.handle) AS trainee_display_name,
                ipr.preceptor_user_id,
                pu.handle AS preceptor_handle,
                COALESCE(NULLIF(TRIM(COALESCE(pu.firstname, '') || ' ' || COALESCE(pu.name, '')), ''), pu.handle) AS preceptor_display_name,
                (
                    SELECT COALESCE(
                        SUM(
                            GREATEST(
                                0,
                                EXTRACT(EPOCH FROM (rs.end_at - rs.start_at)) / 60
                            )
                        ),
                        0
                    )::INT
                    FROM internship_preceptor_request_shifts s
                    JOIN roster_shifts rs ON rs.id = s.roster_shift_id
                    WHERE s.request_id = ipr.id
                ) AS shift_total_minutes,
                (SELECT COUNT(*)::INT FROM internship_preceptor_request_points p WHERE p.request_id = ipr.id) AS point_count
            FROM internship_preceptor_requests ipr
            JOIN member_internships mi ON mi.id = ipr.member_internship_id
            JOIN internships i ON i.id = mi.internship_id
            JOIN users tu ON tu.id = ipr.trainee_user_id
            JOIN users pu ON pu.id = ipr.preceptor_user_id
            ORDER BY ipr.created_at DESC
            LIMIT 500
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    pub async fn list_in_created_range(
        &self,
        preceptor_user_id: Option<Uuid>,
        created_after: DateTime<Utc>,
        created_before: Option<DateTime<Utc>>,
    ) -> AppResult<Vec<RequestListItem>> {
        sqlx::query_as::<_, RequestListItem>(
            r#"
            SELECT
                ipr.id,
                ipr.status,
                ipr.capture_mode,
                ipr.created_at,
                ipr.completed_at,
                ipr.member_internship_id,
                i.id AS internship_id,
                i.name AS internship_name,
                ipr.trainee_user_id,
                tu.handle AS trainee_handle,
                COALESCE(NULLIF(TRIM(COALESCE(tu.firstname, '') || ' ' || COALESCE(tu.name, '')), ''), tu.handle) AS trainee_display_name,
                ipr.preceptor_user_id,
                pu.handle AS preceptor_handle,
                COALESCE(NULLIF(TRIM(COALESCE(pu.firstname, '') || ' ' || COALESCE(pu.name, '')), ''), pu.handle) AS preceptor_display_name,
                (
                    SELECT COALESCE(
                        SUM(
                            GREATEST(
                                0,
                                EXTRACT(EPOCH FROM (rs.end_at - rs.start_at)) / 60
                            )
                        ),
                        0
                    )::INT
                    FROM internship_preceptor_request_shifts s
                    JOIN roster_shifts rs ON rs.id = s.roster_shift_id
                    WHERE s.request_id = ipr.id
                ) AS shift_total_minutes,
                (SELECT COUNT(*)::INT FROM internship_preceptor_request_points p WHERE p.request_id = ipr.id) AS point_count
            FROM internship_preceptor_requests ipr
            JOIN member_internships mi ON mi.id = ipr.member_internship_id
            JOIN internships i ON i.id = mi.internship_id
            JOIN users tu ON tu.id = ipr.trainee_user_id
            JOIN users pu ON pu.id = ipr.preceptor_user_id
            WHERE ($1::uuid IS NULL OR ipr.preceptor_user_id = $1)
              AND ipr.created_at >= $2
              AND ($3::timestamptz IS NULL OR ipr.created_at < $3)
            ORDER BY ipr.created_at DESC
            "#,
        )
        .bind(preceptor_user_id)
        .bind(created_after)
        .bind(created_before)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    pub async fn list_before_cursor(
        &self,
        preceptor_user_id: Option<Uuid>,
        before: DateTime<Utc>,
        limit: i64,
    ) -> AppResult<Vec<RequestListItem>> {
        sqlx::query_as::<_, RequestListItem>(
            r#"
            SELECT
                ipr.id,
                ipr.status,
                ipr.capture_mode,
                ipr.created_at,
                ipr.completed_at,
                ipr.member_internship_id,
                i.id AS internship_id,
                i.name AS internship_name,
                ipr.trainee_user_id,
                tu.handle AS trainee_handle,
                COALESCE(NULLIF(TRIM(COALESCE(tu.firstname, '') || ' ' || COALESCE(tu.name, '')), ''), tu.handle) AS trainee_display_name,
                ipr.preceptor_user_id,
                pu.handle AS preceptor_handle,
                COALESCE(NULLIF(TRIM(COALESCE(pu.firstname, '') || ' ' || COALESCE(pu.name, '')), ''), pu.handle) AS preceptor_display_name,
                (
                    SELECT COALESCE(
                        SUM(
                            GREATEST(
                                0,
                                EXTRACT(EPOCH FROM (rs.end_at - rs.start_at)) / 60
                            )
                        ),
                        0
                    )::INT
                    FROM internship_preceptor_request_shifts s
                    JOIN roster_shifts rs ON rs.id = s.roster_shift_id
                    WHERE s.request_id = ipr.id
                ) AS shift_total_minutes,
                (SELECT COUNT(*)::INT FROM internship_preceptor_request_points p WHERE p.request_id = ipr.id) AS point_count
            FROM internship_preceptor_requests ipr
            JOIN member_internships mi ON mi.id = ipr.member_internship_id
            JOIN internships i ON i.id = mi.internship_id
            JOIN users tu ON tu.id = ipr.trainee_user_id
            JOIN users pu ON pu.id = ipr.preceptor_user_id
            WHERE ($1::uuid IS NULL OR ipr.preceptor_user_id = $1)
              AND ipr.created_at < $2
            ORDER BY ipr.created_at DESC
            LIMIT $3
            "#,
        )
        .bind(preceptor_user_id)
        .bind(before)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    pub async fn has_requests_before(
        &self,
        preceptor_user_id: Option<Uuid>,
        before: DateTime<Utc>,
    ) -> AppResult<bool> {
        let exists = sqlx::query_scalar::<_, bool>(
            r#"
            SELECT EXISTS(
                SELECT 1
                FROM internship_preceptor_requests ipr
                WHERE ($1::uuid IS NULL OR ipr.preceptor_user_id = $1)
                  AND ipr.created_at < $2
            )
            "#,
        )
        .bind(preceptor_user_id)
        .bind(before)
        .fetch_one(&self.pool)
        .await?;
        Ok(exists)
    }

    pub async fn get_detail(
        &self,
        request_id: Uuid,
        roster_service: &RosterService,
    ) -> AppResult<RequestDetail> {
        let head = sqlx::query_as::<_, RequestDetailHead>(
            r#"
            SELECT
                ipr.id,
                ipr.status,
                ipr.rejection_reason,
                ipr.capture_mode,
                ipr.created_at,
                ipr.completed_at,
                ipr.member_internship_id,
                ipr.trainee_user_id,
                tu.handle AS trainee_handle,
                COALESCE(NULLIF(TRIM(COALESCE(tu.firstname, '') || ' ' || COALESCE(tu.name, '')), ''), tu.handle) AS trainee_display_name,
                ipr.preceptor_user_id,
                pu.handle AS preceptor_handle,
                COALESCE(NULLIF(TRIM(COALESCE(pu.firstname, '') || ' ' || COALESCE(pu.name, '')), ''), pu.handle) AS preceptor_display_name,
                i.id AS internship_id,
                i.name AS internship_name
            FROM internship_preceptor_requests ipr
            JOIN member_internships mi ON mi.id = ipr.member_internship_id
            JOIN internships i ON i.id = mi.internship_id
            JOIN users tu ON tu.id = ipr.trainee_user_id
            JOIN users pu ON pu.id = ipr.preceptor_user_id
            WHERE ipr.id = $1
            "#,
        )
        .bind(request_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Request not found".into()))?;

        let shift_ids = sqlx::query_scalar::<_, Uuid>(
            r#"
            SELECT iprs.roster_shift_id
            FROM internship_preceptor_request_shifts iprs
            JOIN roster_shifts rs ON rs.id = iprs.roster_shift_id
            WHERE iprs.request_id = $1
            ORDER BY rs.start_at ASC
            "#,
        )
        .bind(request_id)
        .fetch_all(&self.pool)
        .await?;

        let shifts = roster_service.list_shifts_by_ids(&shift_ids).await?;

        let points = sqlx::query_as::<_, RequestPointItem>(
            r#"
            SELECT
                ipp.evaluation_point_id,
                ep.name AS point_name,
                c.name AS category_name
            FROM internship_preceptor_request_points ipp
            JOIN evaluation_points ep ON ep.id = ipp.evaluation_point_id
            JOIN evaluation_point_categories c ON c.id = ep.category_id
            WHERE ipp.request_id = $1
            ORDER BY c.name, ep.name
            "#,
        )
        .bind(request_id)
        .fetch_all(&self.pool)
        .await?;

        let evaluations = if head.status == "completed" {
            sqlx::query_as::<_, RequestEvaluationItem>(
                r#"
                SELECT evaluation_point_id, stars, comment
                FROM internship_preceptor_request_evaluations
                WHERE request_id = $1
                "#,
            )
            .bind(request_id)
            .fetch_all(&self.pool)
            .await?
        } else {
            Vec::new()
        };

        let mut intervention_rows = if head.capture_mode == "interventions" {
            sqlx::query_as::<_, RequestInterventionRow>(
                r#"
                SELECT
                    a.id,
                    a.incident_number,
                    a.keyword,
                    a.description,
                    a.target_locality,
                    a.target_municipality,
                    a.resource_called,
                    a.alarm_datetime,
                    rs.id AS roster_shift_id,
                    u.name AS unit_name
                FROM internship_preceptor_request_interventions ipri
                JOIN alarms a ON a.id = ipri.alarm_id
                JOIN roster_shifts rs ON (
                    a.roster_id = rs.id
                    OR (
                        a.alarm_datetime IS NOT NULL
                        AND a.alarm_datetime >= rs.start_at
                        AND a.alarm_datetime <= rs.end_at
                        AND upper((
                            SELECT un.name FROM units un WHERE un.id = rs.unit_id
                        )) = ANY(alarm_resource_units(a.resource_called))
                    )
                )
                JOIN internship_preceptor_request_shifts iprs
                    ON iprs.request_id = ipri.request_id AND iprs.roster_shift_id = rs.id
                JOIN units u ON u.id = rs.unit_id
                WHERE ipri.request_id = $1
                ORDER BY a.alarm_datetime ASC NULLS LAST, a.incident_number ASC
                "#,
            )
            .bind(request_id)
            .fetch_all(&self.pool)
            .await?
        } else {
            sqlx::query_as::<_, RequestInterventionRow>(
                r#"
                SELECT DISTINCT ON (a.incident_number)
                    a.id,
                    a.incident_number,
                    a.keyword,
                    a.description,
                    a.target_locality,
                    a.target_municipality,
                    a.resource_called,
                    a.alarm_datetime,
                    rs.id AS roster_shift_id,
                    u.name AS unit_name
                FROM internship_preceptor_request_shifts iprs
                JOIN roster_shifts rs ON rs.id = iprs.roster_shift_id
                JOIN units u ON u.id = rs.unit_id
                JOIN alarms a ON (
                    a.roster_id = rs.id
                    OR (
                        a.alarm_datetime IS NOT NULL
                        AND a.alarm_datetime >= rs.start_at
                        AND a.alarm_datetime <= rs.end_at
                        AND upper(u.name) = ANY(alarm_resource_units(a.resource_called))
                    )
                )
                WHERE iprs.request_id = $1
                ORDER BY a.incident_number, a.alarm_datetime ASC NULLS LAST, rs.start_at ASC
                "#,
            )
            .bind(request_id)
            .fetch_all(&self.pool)
            .await?
        };

        intervention_rows.sort_by(|a, b| {
            a.alarm_datetime
                .cmp(&b.alarm_datetime)
                .then_with(|| a.incident_number.cmp(&b.incident_number))
        });

        let interventions = self
            .enrich_interventions_with_shift_members(intervention_rows)
            .await?;

        Ok(RequestDetail {
            head,
            shifts,
            points,
            evaluations,
            interventions,
        })
    }

    pub async fn reject_request(
        &self,
        request_id: Uuid,
        preceptor_user_id: Uuid,
        reason: Option<&str>,
    ) -> AppResult<()> {
        let rows = sqlx::query(
            r#"
            UPDATE internship_preceptor_requests
            SET status = 'rejected',
                rejection_reason = $2,
                updated_at = NOW(),
                completed_at = NOW()
            WHERE id = $1 AND preceptor_user_id = $3 AND status = 'pending'
            "#,
        )
        .bind(request_id)
        .bind(reason)
        .bind(preceptor_user_id)
        .execute(&self.pool)
        .await?;

        if rows.rows_affected() == 0 {
            return Err(AppError::Validation(
                "Request not found, not pending, or you are not the preceptor".into(),
            ));
        }
        Ok(())
    }

    pub async fn complete_request(
        &self,
        request_id: Uuid,
        preceptor_user_id: Uuid,
        evaluations: &[(Uuid, i16, Option<String>)],
        roster_service: &RosterService,
    ) -> AppResult<()> {
        let detail = self.get_detail(request_id, roster_service).await?;
        if detail.head.status != "pending" {
            return Err(AppError::Validation("Request is not pending".into()));
        }
        if detail.head.preceptor_user_id != preceptor_user_id {
            return Err(AppError::Forbidden(
                "Only the assigned preceptor can complete this request".into(),
            ));
        }

        let expected: std::collections::HashSet<Uuid> = detail
            .points
            .iter()
            .map(|p| p.evaluation_point_id)
            .collect();
        if evaluations.len() != expected.len() {
            return Err(AppError::Validation(
                "Evaluations must cover every requested evaluation point exactly once".into(),
            ));
        }

        let mut got = std::collections::HashSet::new();
        for (pid, stars, _) in evaluations {
            if !expected.contains(pid) {
                return Err(AppError::Validation(
                    "Unknown evaluation point in payload".into(),
                ));
            }
            if *stars < 1 || *stars > 5 {
                return Err(AppError::Validation("Stars must be between 1 and 5".into()));
            }
            if !got.insert(*pid) {
                return Err(AppError::Validation(
                    "Duplicate evaluation point in payload".into(),
                ));
            }
        }

        let total_secs: i64 = detail
            .shifts
            .iter()
            .map(|s| (s.shift.end_at - s.shift.start_at).num_seconds())
            .sum();
        let standby_hours = ((total_secs + 3599) / 3600).max(0) as i32;
        let incidents_count = detail.interventions.len() as i32;

        let mut tx = self.pool.begin().await?;

        for (pid, stars, comment) in evaluations {
            sqlx::query(
                r#"
                INSERT INTO internship_preceptor_request_evaluations
                    (request_id, evaluation_point_id, stars, comment)
                VALUES ($1, $2, $3, $4)
                "#,
            )
            .bind(request_id)
            .bind(pid)
            .bind(stars)
            .bind(comment)
            .execute(&mut *tx)
            .await?;
        }

        sqlx::query(
            r#"
            UPDATE internship_preceptor_requests
            SET status = 'completed', updated_at = NOW(), completed_at = NOW()
            WHERE id = $1
            "#,
        )
        .bind(request_id)
        .execute(&mut *tx)
        .await?;

        if detail.head.capture_mode == "interventions" {
            if incidents_count > 0 {
                sqlx::query(
                    r#"
                    INSERT INTO member_internship_completions (
                        member_internship_id, standby_hours_extension, incidents_extension
                    )
                    VALUES ($1, 0, $2)
                    "#,
                )
                .bind(detail.head.member_internship_id)
                .bind(incidents_count)
                .execute(&mut *tx)
                .await?;
            }
        } else if detail.head.capture_mode == "shifts" && standby_hours > 0 {
            sqlx::query(
                r#"
                INSERT INTO member_internship_completions (
                    member_internship_id, standby_hours_extension, incidents_extension
                )
                VALUES ($1, $2, 0)
                "#,
            )
            .bind(detail.head.member_internship_id)
            .bind(standby_hours)
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;
        Ok(())
    }

    async fn enrich_interventions_with_shift_members(
        &self,
        rows: Vec<RequestInterventionRow>,
    ) -> AppResult<Vec<RequestInterventionItem>> {
        let shift_ids: Vec<Uuid> = rows
            .iter()
            .map(|row| row.roster_shift_id)
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        let members_by_shift = self.fetch_assignments_by_shift_ids(&shift_ids).await?;
        Ok(rows
            .into_iter()
            .map(|row| RequestInterventionItem {
                shift_members: members_by_shift
                    .get(&row.roster_shift_id)
                    .cloned()
                    .unwrap_or_default(),
                id: row.id,
                incident_number: row.incident_number,
                keyword: row.keyword,
                description: row.description,
                target_locality: row.target_locality,
                target_municipality: row.target_municipality,
                resource_called: row.resource_called,
                alarm_datetime: row.alarm_datetime,
                roster_shift_id: row.roster_shift_id,
                unit_name: row.unit_name,
            })
            .collect())
    }

    async fn fetch_assignments_by_shift_ids(
        &self,
        shift_ids: &[Uuid],
    ) -> AppResult<HashMap<Uuid, Vec<RosterAssignmentResponse>>> {
        if shift_ids.is_empty() {
            return Ok(HashMap::new());
        }

        let rows = sqlx::query_as::<_, ShiftAssignmentFetchRow>(
            r#"
            SELECT ra.roster_shift_id,
                   ra.position_name, ra.position_order,
                   u.id AS user_id, u.handle, u.firstname, u.name,
                   ra.as_professional, ra.is_barracked
            FROM roster_assignments ra
            LEFT JOIN users u ON u.id = ra.user_id
            WHERE ra.roster_shift_id = ANY($1)
            ORDER BY ra.roster_shift_id, ra.position_order, ra.position_name
            "#,
        )
        .bind(shift_ids)
        .fetch_all(&self.pool)
        .await?;

        let mut map: HashMap<Uuid, Vec<RosterAssignmentResponse>> = HashMap::new();
        for row in rows {
            let display = match (&row.firstname, &row.name) {
                (Some(f), Some(n)) => format!("{} {}", f.trim(), n.trim()).trim().to_string(),
                (Some(f), None) => f.clone(),
                (None, Some(n)) => n.clone(),
                (None, None) => row.handle.clone().unwrap_or_default(),
            };
            map.entry(row.roster_shift_id)
                .or_default()
                .push(RosterAssignmentResponse {
                    position_name: row.position_name,
                    position_order: row.position_order,
                    user_id: row.user_id,
                    user_handle: row.handle,
                    user_display_name: display,
                    as_professional: row.as_professional,
                    is_barracked: row.is_barracked,
                });
        }
        Ok(map)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveMemberInternshipSummary {
    pub id: Uuid,
    pub internship_id: Uuid,
    pub internship_name: String,
}

#[derive(Debug, Clone, sqlx::FromRow)]
struct ActiveMemberInternshipRecord {
    user_id: Uuid,
    internship_id: Uuid,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct ActiveMemberInternshipListItem {
    pub id: Uuid,
    pub internship_id: Uuid,
    pub internship_name: String,
    pub started_at: chrono::NaiveDate,
    pub track_standby_hours: bool,
    pub track_incidents: bool,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct MemberInternshipListItem {
    pub id: Uuid,
    pub internship_id: Uuid,
    pub internship_name: String,
    pub started_at: chrono::NaiveDate,
    pub completed_at: Option<chrono::NaiveDate>,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct MemberInternshipEvaluationStatItem {
    pub evaluation_point_id: Uuid,
    pub point_name: String,
    pub point_description: Option<String>,
    pub category_id: Uuid,
    pub category_name: String,
    pub is_required: bool,
    pub required_evaluation_count: Option<i32>,
    pub feedback_count: i32,
    pub average_stars: Option<f64>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct MemberInternshipEvaluationFeedbackItem {
    pub request_id: Uuid,
    pub stars: i16,
    pub comment: Option<String>,
    pub completed_at: Option<DateTime<Utc>>,
    pub preceptor_handle: String,
    pub preceptor_display_name: String,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct MemberInternshipProgress {
    pub required_standby_hours: Option<i32>,
    pub completed_standby_hours: i32,
    pub required_incidents: Option<i32>,
    pub completed_incidents: i32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberInternshipEvaluationStats {
    pub id: Uuid,
    pub internship_id: Uuid,
    pub internship_name: String,
    pub started_at: chrono::NaiveDate,
    pub completed_at: Option<chrono::NaiveDate>,
    pub status: String,
    pub required_standby_hours: Option<i32>,
    pub completed_standby_hours: i32,
    pub required_incidents: Option<i32>,
    pub completed_incidents: i32,
    pub points: Vec<MemberInternshipEvaluationStatItem>,
}

impl MemberInternshipEvaluationStats {
    pub fn from_head_and_points(
        head: MemberInternshipListItem,
        progress: MemberInternshipProgress,
        points: Vec<MemberInternshipEvaluationStatItem>,
    ) -> Self {
        Self {
            id: head.id,
            internship_id: head.internship_id,
            internship_name: head.internship_name,
            started_at: head.started_at,
            completed_at: head.completed_at,
            status: head.status,
            required_standby_hours: progress.required_standby_hours,
            completed_standby_hours: progress.completed_standby_hours,
            required_incidents: progress.required_incidents,
            completed_incidents: progress.completed_incidents,
            points,
        }
    }
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct PreceptorCandidate {
    pub user_id: Uuid,
    pub user_handle: String,
    pub display_name: String,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct TemplateEvaluationPointItem {
    pub evaluation_point_id: Uuid,
    pub is_required: bool,
    pub point_name: String,
    pub point_description: Option<String>,
    pub category_id: Uuid,
    pub category_name: String,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct RequestListItem {
    pub id: Uuid,
    pub status: String,
    pub capture_mode: String,
    pub created_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
    pub member_internship_id: Uuid,
    pub internship_id: Uuid,
    pub internship_name: String,
    pub trainee_user_id: Uuid,
    pub trainee_handle: String,
    pub trainee_display_name: String,
    pub preceptor_user_id: Uuid,
    pub preceptor_handle: String,
    pub preceptor_display_name: String,
    pub shift_total_minutes: i32,
    pub point_count: i32,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct RequestDetailHead {
    pub id: Uuid,
    pub status: String,
    pub rejection_reason: Option<String>,
    pub capture_mode: String,
    pub created_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
    pub member_internship_id: Uuid,
    pub trainee_user_id: Uuid,
    pub trainee_handle: String,
    pub trainee_display_name: String,
    pub preceptor_user_id: Uuid,
    pub preceptor_handle: String,
    pub preceptor_display_name: String,
    pub internship_id: Uuid,
    pub internship_name: String,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct RequestPointItem {
    pub evaluation_point_id: Uuid,
    pub point_name: String,
    pub category_name: String,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct RequestEvaluationItem {
    pub evaluation_point_id: Uuid,
    pub stars: i16,
    pub comment: Option<String>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
struct RequestInterventionRow {
    id: Uuid,
    incident_number: String,
    keyword: Option<String>,
    description: Option<String>,
    target_locality: Option<String>,
    target_municipality: Option<String>,
    resource_called: Option<String>,
    alarm_datetime: Option<DateTime<Utc>>,
    roster_shift_id: Uuid,
    unit_name: String,
}

#[derive(Debug, Clone, sqlx::FromRow)]
struct ShiftAssignmentFetchRow {
    roster_shift_id: Uuid,
    position_name: String,
    position_order: i16,
    user_id: Option<Uuid>,
    handle: Option<String>,
    firstname: Option<String>,
    name: Option<String>,
    as_professional: Option<bool>,
    is_barracked: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestInterventionItem {
    pub id: Uuid,
    pub incident_number: String,
    pub keyword: Option<String>,
    pub description: Option<String>,
    pub target_locality: Option<String>,
    pub target_municipality: Option<String>,
    pub resource_called: Option<String>,
    pub alarm_datetime: Option<DateTime<Utc>>,
    pub roster_shift_id: Uuid,
    pub unit_name: String,
    pub shift_members: Vec<RosterAssignmentResponse>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestDetail {
    #[serde(flatten)]
    pub head: RequestDetailHead,
    pub shifts: Vec<MyCurrentShiftResponse>,
    pub points: Vec<RequestPointItem>,
    pub evaluations: Vec<RequestEvaluationItem>,
    pub interventions: Vec<RequestInterventionItem>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
struct InternshipCaptureConfig {
    pub track_standby_hours: bool,
    pub track_incidents: bool,
}
