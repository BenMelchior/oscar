//! Roster processor: parses CIS export JSON and saves to database.
//! RosterService: list rosters for API.

use chrono::{NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc};
use chrono_tz::Europe::Luxembourg;
use serde::Deserialize;
use sqlx::{PgPool, Postgres, Transaction};
use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

use serde::Serialize;
use sqlx::FromRow;

use crate::config::RosterExportConfig;
use crate::error::{AppError, AppResult};
use crate::models::{validate_handle, CreateAuditLog};
use crate::services::alarm_responses::ALARM_GROUPS_ROOT_NAME;
use crate::services::auth::AuthService;

/// Max roster export JSON size accepted from email attachments or disk (B17).
pub const MAX_ROSTER_JSON_BYTES: usize = 2 * 1024 * 1024;

/// Service for roster read operations (API).
#[derive(Clone)]
pub struct RosterService {
    pool: PgPool,
}

/// Filter for `GET /api/rosters/me/shifts` and member shifts (`?scope=`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MemberShiftListScope {
    /// Not ended yet (`end_at > now()`), ordered by start ascending.
    #[default]
    CurrentAndUpcoming,
    /// Ended within the rolling last 7 days (`end_at <= now()` and `end_at >= now() - 7d`).
    CompletedLast7Days,
}

impl MemberShiftListScope {
    pub fn from_query_param(raw: Option<&str>) -> AppResult<Self> {
        let s = raw.unwrap_or("").trim();
        if s.is_empty() || s.eq_ignore_ascii_case("current") || s.eq_ignore_ascii_case("upcoming") {
            Ok(Self::CurrentAndUpcoming)
        } else if s.eq_ignore_ascii_case("completed_7d") {
            Ok(Self::CompletedLast7Days)
        } else {
            Err(AppError::Validation(format!(
                "Invalid scope '{s}'; use 'current' (default) or 'completed_7d'"
            )))
        }
    }
}

#[derive(Debug, Serialize, FromRow)]
pub struct UnitListItem {
    pub id: uuid::Uuid,
    pub name: String,
    pub entity_name: Option<String>,
    pub vehicle_name: Option<String>,
    pub roster_type: Option<String>,
    pub current_shift_status: Option<String>,
}

impl RosterService {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// List units. Returns only units in entities the user is mapped to (user_entities).
    /// When user has rosters:view_all permission, returns all units (filtering done on frontend).
    /// Manual vehicles have no rosters and are left out.
    pub async fn list_units(
        &self,
        user_id: uuid::Uuid,
        can_view_all: bool,
    ) -> AppResult<Vec<UnitListItem>> {
        let rows = if can_view_all {
            sqlx::query_as::<_, UnitListItem>(
                r#"
                SELECT u.id, u.name, e.name AS entity_name, u.vehicle_name, u.roster_type,
                       (SELECT rs.status FROM roster_shifts rs
                        WHERE rs.unit_id = u.id AND now() BETWEEN rs.start_at AND rs.end_at
                        LIMIT 1) AS current_shift_status
                FROM units u
                LEFT JOIN entities e ON e.id = u.entity_id
                WHERE u.source = 'roster'
                ORDER BY e.name NULLS LAST, u.name
                "#,
            )
            .fetch_all(&self.pool)
            .await?
        } else {
            sqlx::query_as::<_, UnitListItem>(
                r#"
                SELECT u.id, u.name, e.name AS entity_name, u.vehicle_name, u.roster_type,
                       (SELECT rs.status FROM roster_shifts rs
                        WHERE rs.unit_id = u.id AND now() BETWEEN rs.start_at AND rs.end_at
                        LIMIT 1) AS current_shift_status
                FROM units u
                LEFT JOIN entities e ON e.id = u.entity_id
                WHERE u.source = 'roster' AND u.entity_id IN (
                    SELECT entity_id FROM user_entities WHERE user_id = $1
                )
                ORDER BY e.name NULLS LAST, u.name
                "#,
            )
            .bind(user_id)
            .fetch_all(&self.pool)
            .await?
        };

        Ok(rows)
    }

    /// Get roster for a specific unit (shifts with assignments).
    /// Returns 404 if unit not found or user has no access.
    pub async fn get_unit_roster(
        &self,
        unit_id: uuid::Uuid,
        user_id: uuid::Uuid,
        can_view_all: bool,
    ) -> AppResult<Option<UnitRosterResponse>> {
        #[derive(sqlx::FromRow)]
        struct UnitRosterRow {
            id: uuid::Uuid,
            name: String,
            entity_name: Option<String>,
            vehicle_name: Option<String>,
            roster_type: Option<String>,
        }

        let unit = if can_view_all {
            sqlx::query_as::<_, UnitRosterRow>(
                "SELECT u.id, u.name, e.name AS entity_name, u.vehicle_name, u.roster_type
                 FROM units u LEFT JOIN entities e ON e.id = u.entity_id
                 WHERE u.id = $1",
            )
            .bind(unit_id)
            .fetch_optional(&self.pool)
            .await?
        } else {
            sqlx::query_as::<_, UnitRosterRow>(
                r#"
                SELECT u.id, u.name, e.name AS entity_name, u.vehicle_name, u.roster_type
                FROM units u LEFT JOIN entities e ON e.id = u.entity_id
                WHERE u.id = $1 AND u.entity_id IN (
                    SELECT entity_id FROM user_entities WHERE user_id = $2
                )
                "#,
            )
            .bind(unit_id)
            .bind(user_id)
            .fetch_optional(&self.pool)
            .await?
        };

        let unit = match unit {
            Some(u) => UnitRosterUnit {
                id: u.id,
                name: u.name,
                entity_name: u.entity_name,
                vehicle_name: u.vehicle_name,
                roster_type: u.roster_type,
            },
            None => return Ok(None),
        };

        let shifts = sqlx::query_as::<_, RosterShiftRow>(
            r#"
            SELECT rs.id, rs.start_at, rs.end_at, rs.status
            FROM roster_shifts rs
            WHERE rs.unit_id = $1
            ORDER BY rs.start_at ASC
            "#,
        )
        .bind(unit_id)
        .fetch_all(&self.pool)
        .await?;

        let mut shift_responses = Vec::with_capacity(shifts.len());
        for shift in shifts {
            let assignments = sqlx::query_as::<_, RosterAssignmentRow>(
                r#"
                SELECT ra.position_name, ra.position_order,
                       u.id AS user_id, u.handle, u.firstname, u.name,
                       ra.as_professional, ra.is_barracked
                FROM roster_assignments ra
                LEFT JOIN users u ON u.id = ra.user_id
                WHERE ra.roster_shift_id = $1
                ORDER BY ra.position_order, ra.position_name
                "#,
            )
            .bind(shift.id)
            .fetch_all(&self.pool)
            .await?;

            shift_responses.push(RosterShiftResponse {
                id: shift.id,
                start_at: shift.start_at,
                end_at: shift.end_at,
                status: shift.status,
                assignments: assignments
                    .into_iter()
                    .map(|a| {
                        let display = match (&a.firstname, &a.name) {
                            (Some(f), Some(n)) => {
                                format!("{} {}", f.trim(), n.trim()).trim().to_string()
                            }
                            (Some(f), None) => f.clone(),
                            (None, Some(n)) => n.clone(),
                            (None, None) => a.handle.clone().unwrap_or_default(),
                        };
                        RosterAssignmentResponse {
                            position_name: a.position_name,
                            position_order: a.position_order,
                            user_id: a.user_id,
                            user_handle: a.handle,
                            user_display_name: display,
                            as_professional: a.as_professional,
                            is_barracked: a.is_barracked,
                        }
                    })
                    .collect(),
            });
        }

        Ok(Some(UnitRosterResponse {
            unit,
            shifts: shift_responses,
            last_intervention: None,
        }))
    }

    /// Roster for a unit without user/entity scoping (kiosk only). Shifts limited to a rolling window
    /// sized from the kiosk before/after settings so enough rows exist for slicing.
    pub async fn get_unit_roster_unrestricted_for_kiosk(
        &self,
        unit_id: uuid::Uuid,
        shifts_before: i32,
        shifts_after: i32,
    ) -> AppResult<Option<UnitRosterResponse>> {
        #[derive(sqlx::FromRow)]
        struct UnitRosterRow {
            id: uuid::Uuid,
            name: String,
            entity_name: Option<String>,
            vehicle_name: Option<String>,
            roster_type: Option<String>,
        }

        let unit = sqlx::query_as::<_, UnitRosterRow>(
            "SELECT u.id, u.name, e.name AS entity_name, u.vehicle_name, u.roster_type
             FROM units u LEFT JOIN entities e ON e.id = u.entity_id
             WHERE u.id = $1",
        )
        .bind(unit_id)
        .fetch_optional(&self.pool)
        .await?;

        let unit = match unit {
            Some(u) => UnitRosterUnit {
                id: u.id,
                name: u.name,
                entity_name: u.entity_name,
                vehicle_name: u.vehicle_name,
                roster_type: u.roster_type,
            },
            None => return Ok(None),
        };

        let past_days = (shifts_before.max(0) * 2 + 7).clamp(7, 30);
        let future_days = (shifts_after.max(0) * 2 + 7).clamp(7, 30);

        let shifts = sqlx::query_as::<_, RosterShiftRow>(
            r#"
            SELECT rs.id, rs.start_at, rs.end_at, rs.status
            FROM roster_shifts rs
            WHERE rs.unit_id = $1
              AND rs.end_at >= NOW() - make_interval(days => $2)
              AND rs.start_at <= NOW() + make_interval(days => $3)
            ORDER BY rs.start_at ASC
            "#,
        )
        .bind(unit_id)
        .bind(past_days)
        .bind(future_days)
        .fetch_all(&self.pool)
        .await?;

        let mut shift_responses = Vec::with_capacity(shifts.len());
        for shift in shifts {
            let assignments = sqlx::query_as::<_, RosterAssignmentRow>(
                r#"
                SELECT ra.position_name, ra.position_order,
                       u.id AS user_id, u.handle, u.firstname, u.name,
                       ra.as_professional, ra.is_barracked
                FROM roster_assignments ra
                LEFT JOIN users u ON u.id = ra.user_id
                WHERE ra.roster_shift_id = $1
                ORDER BY ra.position_order, ra.position_name
                "#,
            )
            .bind(shift.id)
            .fetch_all(&self.pool)
            .await?;

            shift_responses.push(RosterShiftResponse {
                id: shift.id,
                start_at: shift.start_at,
                end_at: shift.end_at,
                status: shift.status,
                assignments: assignments
                    .into_iter()
                    .map(|a| {
                        let display = match (&a.firstname, &a.name) {
                            (Some(f), Some(n)) => {
                                format!("{} {}", f.trim(), n.trim()).trim().to_string()
                            }
                            (Some(f), None) => f.clone(),
                            (None, Some(n)) => n.clone(),
                            (None, None) => a.handle.clone().unwrap_or_default(),
                        };
                        RosterAssignmentResponse {
                            position_name: a.position_name,
                            position_order: a.position_order,
                            user_id: a.user_id,
                            user_handle: a.handle,
                            user_display_name: display,
                            as_professional: a.as_professional,
                            is_barracked: a.is_barracked,
                        }
                    })
                    .collect(),
            });
        }

        Ok(Some(UnitRosterResponse {
            unit,
            shifts: shift_responses,
            last_intervention: None,
        }))
    }

    /// Shifts with assignments for `(shift, unit, unit name)` triples from
    /// `AlarmService::called_shift_units`, in the same order. A shift deleted in between is
    /// skipped.
    pub async fn get_called_shifts(
        &self,
        units: &[(uuid::Uuid, uuid::Uuid, String)],
    ) -> AppResult<Vec<CalledShiftResponse>> {
        let mut called = Vec::with_capacity(units.len());
        for (shift_id, unit_id, unit_name) in units {
            if let Some(shift) = self.get_roster_shift_by_id(*shift_id).await? {
                called.push(CalledShiftResponse {
                    unit_id: *unit_id,
                    unit_name: unit_name.clone(),
                    shift,
                });
            }
        }
        Ok(called)
    }

    /// Single roster shift with assignments (kiosk alarm: ensure called shift is available).
    pub async fn get_roster_shift_by_id(
        &self,
        shift_id: uuid::Uuid,
    ) -> AppResult<Option<RosterShiftResponse>> {
        let shift = sqlx::query_as::<_, RosterShiftRow>(
            r#"
            SELECT rs.id, rs.start_at, rs.end_at, rs.status
            FROM roster_shifts rs
            WHERE rs.id = $1
            "#,
        )
        .bind(shift_id)
        .fetch_optional(&self.pool)
        .await?;

        let Some(shift) = shift else {
            return Ok(None);
        };

        let assignments = sqlx::query_as::<_, RosterAssignmentRow>(
            r#"
            SELECT ra.position_name, ra.position_order,
                   u.id AS user_id, u.handle, u.firstname, u.name,
                   ra.as_professional, ra.is_barracked
            FROM roster_assignments ra
            LEFT JOIN users u ON u.id = ra.user_id
            WHERE ra.roster_shift_id = $1
            ORDER BY ra.position_order, ra.position_name
            "#,
        )
        .bind(shift.id)
        .fetch_all(&self.pool)
        .await?;

        Ok(Some(RosterShiftResponse {
            id: shift.id,
            start_at: shift.start_at,
            end_at: shift.end_at,
            status: shift.status,
            assignments: assignments
                .into_iter()
                .map(|a| {
                    let display = match (&a.firstname, &a.name) {
                        (Some(f), Some(n)) => {
                            format!("{} {}", f.trim(), n.trim()).trim().to_string()
                        }
                        (Some(f), None) => f.clone(),
                        (None, Some(n)) => n.clone(),
                        (None, None) => a.handle.clone().unwrap_or_default(),
                    };
                    RosterAssignmentResponse {
                        position_name: a.position_name,
                        position_order: a.position_order,
                        user_id: a.user_id,
                        user_handle: a.handle,
                        user_display_name: display,
                        as_professional: a.as_professional,
                        is_barracked: a.is_barracked,
                    }
                })
                .collect(),
        }))
    }

    /// Get the current shift the user is assigned to, if any.
    /// Returns unit + full shift with all assignments. Respects entity access (user_entities / view_all).
    pub async fn get_my_current_shift(
        &self,
        user_id: uuid::Uuid,
        can_view_all: bool,
    ) -> AppResult<Option<MyCurrentShiftResponse>> {
        #[derive(sqlx::FromRow)]
        struct ShiftWithUnitRow {
            shift_id: uuid::Uuid,
            start_at: chrono::DateTime<chrono::Utc>,
            end_at: chrono::DateTime<chrono::Utc>,
            status: String,
            unit_id: uuid::Uuid,
            unit_name: String,
            entity_name: Option<String>,
            vehicle_name: Option<String>,
            roster_type: Option<String>,
        }

        let shift_row = if can_view_all {
            sqlx::query_as::<_, ShiftWithUnitRow>(
                r#"
                SELECT rs.id AS shift_id, rs.start_at, rs.end_at, rs.status,
                       u.id AS unit_id, u.name AS unit_name, e.name AS entity_name,
                       u.vehicle_name, u.roster_type
                FROM roster_assignments ra
                JOIN roster_shifts rs ON rs.id = ra.roster_shift_id
                JOIN units u ON u.id = rs.unit_id
                LEFT JOIN entities e ON e.id = u.entity_id
                WHERE ra.user_id = $1
                  AND now() BETWEEN rs.start_at AND rs.end_at
                ORDER BY rs.start_at
                LIMIT 1
                "#,
            )
            .bind(user_id)
            .fetch_optional(&self.pool)
            .await?
        } else {
            sqlx::query_as::<_, ShiftWithUnitRow>(
                r#"
                SELECT rs.id AS shift_id, rs.start_at, rs.end_at, rs.status,
                       u.id AS unit_id, u.name AS unit_name, e.name AS entity_name,
                       u.vehicle_name, u.roster_type
                FROM roster_assignments ra
                JOIN roster_shifts rs ON rs.id = ra.roster_shift_id
                JOIN units u ON u.id = rs.unit_id
                LEFT JOIN entities e ON e.id = u.entity_id
                WHERE ra.user_id = $1
                  AND now() BETWEEN rs.start_at AND rs.end_at
                  AND u.entity_id IN (SELECT entity_id FROM user_entities WHERE user_id = $1)
                ORDER BY rs.start_at
                LIMIT 1
                "#,
            )
            .bind(user_id)
            .fetch_optional(&self.pool)
            .await?
        };

        let row = match shift_row {
            Some(r) => r,
            None => return Ok(None),
        };

        let assignments_resp = self.assignments_for_shift(row.shift_id).await?;

        Ok(Some(MyCurrentShiftResponse {
            unit: UnitRosterUnit {
                id: row.unit_id,
                name: row.unit_name,
                entity_name: row.entity_name,
                vehicle_name: row.vehicle_name,
                roster_type: row.roster_type,
            },
            shift: RosterShiftResponse {
                id: row.shift_id,
                start_at: row.start_at,
                end_at: row.end_at,
                status: row.status,
                assignments: assignments_resp,
            },
        }))
    }

    /// Returns whether the user is currently assigned to any active roster shift.
    pub async fn get_home_assistant_roster_status(
        &self,
        user_id: uuid::Uuid,
    ) -> AppResult<HomeAssistantRosterStatus> {
        #[derive(FromRow)]
        struct Row {
            unit_id: uuid::Uuid,
            unit_name: String,
        }

        let row = sqlx::query_as::<_, Row>(
            r#"
            SELECT u.id AS unit_id, u.name AS unit_name
            FROM roster_assignments ra
            JOIN roster_shifts rs ON rs.id = ra.roster_shift_id
            JOIN units u ON u.id = rs.unit_id
            WHERE ra.user_id = $1
              AND now() BETWEEN rs.start_at AND rs.end_at
            ORDER BY rs.start_at ASC
            LIMIT 1
            "#,
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(match row {
            Some(row) => HomeAssistantRosterStatus {
                assigned: true,
                roster_name: Some(row.unit_name),
                unit_id: Some(row.unit_id),
            },
            None => HomeAssistantRosterStatus {
                assigned: false,
                roster_name: None,
                unit_id: None,
            },
        })
    }

    async fn assignments_for_shift(
        &self,
        shift_id: uuid::Uuid,
    ) -> AppResult<Vec<RosterAssignmentResponse>> {
        let assignments = sqlx::query_as::<_, RosterAssignmentRow>(
            r#"
            SELECT ra.position_name, ra.position_order,
                   u.id AS user_id, u.handle, u.firstname, u.name,
                   ra.as_professional, ra.is_barracked
            FROM roster_assignments ra
            LEFT JOIN users u ON u.id = ra.user_id
            WHERE ra.roster_shift_id = $1
            ORDER BY ra.position_order, ra.position_name
            "#,
        )
        .bind(shift_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(assignments
            .into_iter()
            .map(|a| {
                let display = match (&a.firstname, &a.name) {
                    (Some(f), Some(n)) => format!("{} {}", f.trim(), n.trim()).trim().to_string(),
                    (Some(f), None) => f.clone(),
                    (None, Some(n)) => n.clone(),
                    (None, None) => a.handle.clone().unwrap_or_default(),
                };
                RosterAssignmentResponse {
                    position_name: a.position_name,
                    position_order: a.position_order,
                    user_id: a.user_id,
                    user_handle: a.handle,
                    user_display_name: display,
                    as_professional: a.as_professional,
                    is_barracked: a.is_barracked,
                }
            })
            .collect())
    }

    /// Member shifts: either current/upcoming or completed in the last 7 days (`scope`).
    pub async fn list_member_shifts(
        &self,
        target_user_id: uuid::Uuid,
        viewer_user_id: uuid::Uuid,
        viewer_can_view_all: bool,
        scope: MemberShiftListScope,
    ) -> AppResult<Vec<MyCurrentShiftResponse>> {
        #[derive(sqlx::FromRow)]
        struct ShiftWithUnitRow {
            shift_id: uuid::Uuid,
            start_at: chrono::DateTime<chrono::Utc>,
            end_at: chrono::DateTime<chrono::Utc>,
            status: String,
            unit_id: uuid::Uuid,
            unit_name: String,
            entity_name: Option<String>,
            vehicle_name: Option<String>,
            roster_type: Option<String>,
        }

        let rows = match (viewer_can_view_all, scope) {
            (true, MemberShiftListScope::CurrentAndUpcoming) => {
                sqlx::query_as::<_, ShiftWithUnitRow>(
                    r#"
                    SELECT rs.id AS shift_id, rs.start_at, rs.end_at, rs.status,
                           u.id AS unit_id, u.name AS unit_name, e.name AS entity_name,
                           u.vehicle_name, u.roster_type
                    FROM roster_assignments ra
                    JOIN roster_shifts rs ON rs.id = ra.roster_shift_id
                    JOIN units u ON u.id = rs.unit_id
                    LEFT JOIN entities e ON e.id = u.entity_id
                    WHERE ra.user_id = $1
                      AND rs.end_at > NOW()
                    ORDER BY rs.start_at ASC
                    LIMIT 50
                    "#,
                )
                .bind(target_user_id)
                .fetch_all(&self.pool)
                .await?
            }
            (true, MemberShiftListScope::CompletedLast7Days) => {
                sqlx::query_as::<_, ShiftWithUnitRow>(
                    r#"
                    SELECT rs.id AS shift_id, rs.start_at, rs.end_at, rs.status,
                           u.id AS unit_id, u.name AS unit_name, e.name AS entity_name,
                           u.vehicle_name, u.roster_type
                    FROM roster_assignments ra
                    JOIN roster_shifts rs ON rs.id = ra.roster_shift_id
                    JOIN units u ON u.id = rs.unit_id
                    LEFT JOIN entities e ON e.id = u.entity_id
                    WHERE ra.user_id = $1
                      AND rs.end_at <= NOW()
                      AND rs.end_at >= (NOW() - INTERVAL '7 days')
                    ORDER BY rs.start_at ASC
                    LIMIT 50
                    "#,
                )
                .bind(target_user_id)
                .fetch_all(&self.pool)
                .await?
            }
            (false, MemberShiftListScope::CurrentAndUpcoming) => {
                sqlx::query_as::<_, ShiftWithUnitRow>(
                    r#"
                    SELECT rs.id AS shift_id, rs.start_at, rs.end_at, rs.status,
                           u.id AS unit_id, u.name AS unit_name, e.name AS entity_name,
                           u.vehicle_name, u.roster_type
                    FROM roster_assignments ra
                    JOIN roster_shifts rs ON rs.id = ra.roster_shift_id
                    JOIN units u ON u.id = rs.unit_id
                    LEFT JOIN entities e ON e.id = u.entity_id
                    WHERE ra.user_id = $1
                      AND rs.end_at > NOW()
                      AND u.entity_id IN (
                          SELECT entity_id FROM user_entities WHERE user_id = $2
                      )
                    ORDER BY rs.start_at ASC
                    LIMIT 50
                    "#,
                )
                .bind(target_user_id)
                .bind(viewer_user_id)
                .fetch_all(&self.pool)
                .await?
            }
            (false, MemberShiftListScope::CompletedLast7Days) => {
                sqlx::query_as::<_, ShiftWithUnitRow>(
                    r#"
                    SELECT rs.id AS shift_id, rs.start_at, rs.end_at, rs.status,
                           u.id AS unit_id, u.name AS unit_name, e.name AS entity_name,
                           u.vehicle_name, u.roster_type
                    FROM roster_assignments ra
                    JOIN roster_shifts rs ON rs.id = ra.roster_shift_id
                    JOIN units u ON u.id = rs.unit_id
                    LEFT JOIN entities e ON e.id = u.entity_id
                    WHERE ra.user_id = $1
                      AND rs.end_at <= NOW()
                      AND rs.end_at >= (NOW() - INTERVAL '7 days')
                      AND u.entity_id IN (
                          SELECT entity_id FROM user_entities WHERE user_id = $2
                      )
                    ORDER BY rs.start_at ASC
                    LIMIT 50
                    "#,
                )
                .bind(target_user_id)
                .bind(viewer_user_id)
                .fetch_all(&self.pool)
                .await?
            }
        };

        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let assignments = self.assignments_for_shift(row.shift_id).await?;
            out.push(MyCurrentShiftResponse {
                unit: UnitRosterUnit {
                    id: row.unit_id,
                    name: row.unit_name,
                    entity_name: row.entity_name,
                    vehicle_name: row.vehicle_name,
                    roster_type: row.roster_type,
                },
                shift: RosterShiftResponse {
                    id: row.shift_id,
                    start_at: row.start_at,
                    end_at: row.end_at,
                    status: row.status,
                    assignments,
                },
            });
        }

        Ok(out)
    }

    /// Full shift payloads (unit + assignments) for explicit roster_shift ids, ordered by start time.
    pub async fn list_shifts_by_ids(
        &self,
        shift_ids: &[uuid::Uuid],
    ) -> AppResult<Vec<MyCurrentShiftResponse>> {
        if shift_ids.is_empty() {
            return Ok(Vec::new());
        }

        #[derive(sqlx::FromRow)]
        struct ShiftWithUnitRow {
            shift_id: uuid::Uuid,
            start_at: chrono::DateTime<chrono::Utc>,
            end_at: chrono::DateTime<chrono::Utc>,
            status: String,
            unit_id: uuid::Uuid,
            unit_name: String,
            entity_name: Option<String>,
            vehicle_name: Option<String>,
            roster_type: Option<String>,
        }

        let rows = sqlx::query_as::<_, ShiftWithUnitRow>(
            r#"
            SELECT rs.id AS shift_id, rs.start_at, rs.end_at, rs.status,
                   u.id AS unit_id, u.name AS unit_name, e.name AS entity_name,
                   u.vehicle_name, u.roster_type
            FROM roster_shifts rs
            JOIN units u ON u.id = rs.unit_id
            LEFT JOIN entities e ON e.id = u.entity_id
            WHERE rs.id = ANY($1)
            ORDER BY rs.start_at ASC
            "#,
        )
        .bind(shift_ids)
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let assignments = self.assignments_for_shift(row.shift_id).await?;
            out.push(MyCurrentShiftResponse {
                unit: UnitRosterUnit {
                    id: row.unit_id,
                    name: row.unit_name,
                    entity_name: row.entity_name,
                    vehicle_name: row.vehicle_name,
                    roster_type: row.roster_type,
                },
                shift: RosterShiftResponse {
                    id: row.shift_id,
                    start_at: row.start_at,
                    end_at: row.end_at,
                    status: row.status,
                    assignments,
                },
            });
        }

        Ok(out)
    }

    /// Search members by name/handle (includes inactive users); scoped to shared entities unless viewer has rosters:view_all.
    pub async fn search_roster_members(
        &self,
        viewer_user_id: uuid::Uuid,
        viewer_can_view_all: bool,
        query: &str,
    ) -> AppResult<Vec<RosterMemberSearchItem>> {
        let q = query.trim();
        if q.len() < 2 {
            return Ok(Vec::new());
        }
        let pattern = format!("%{q}%");

        #[derive(sqlx::FromRow)]
        struct UserSearchRow {
            id: uuid::Uuid,
            handle: String,
            firstname: Option<String>,
            name: Option<String>,
            is_active: bool,
        }

        let rows = if viewer_can_view_all {
            sqlx::query_as::<_, UserSearchRow>(
                r#"
                SELECT u.id, u.handle, u.firstname, u.name, u.is_active
                FROM users u
                WHERE (
                    u.handle ILIKE $1
                    OR COALESCE(u.firstname, '') ILIKE $1
                    OR COALESCE(u.name, '') ILIKE $1
                    OR trim(concat_ws(' ', u.firstname, u.name)) ILIKE $1
                  )
                ORDER BY u.is_active DESC, u.handle
                LIMIT 20
                "#,
            )
            .bind(&pattern)
            .fetch_all(&self.pool)
            .await?
        } else {
            sqlx::query_as::<_, UserSearchRow>(
                r#"
                SELECT DISTINCT u.id, u.handle, u.firstname, u.name, u.is_active
                FROM users u
                WHERE u.id IN (
                      SELECT ue2.user_id FROM user_entities ue1
                      INNER JOIN user_entities ue2 ON ue2.entity_id = ue1.entity_id
                      WHERE ue1.user_id = $2
                  )
                  AND (
                    u.handle ILIKE $1
                    OR COALESCE(u.firstname, '') ILIKE $1
                    OR COALESCE(u.name, '') ILIKE $1
                    OR trim(concat_ws(' ', u.firstname, u.name)) ILIKE $1
                  )
                ORDER BY u.is_active DESC, u.handle
                LIMIT 20
                "#,
            )
            .bind(&pattern)
            .bind(viewer_user_id)
            .fetch_all(&self.pool)
            .await?
        };

        Ok(rows
            .into_iter()
            .map(|u| {
                let display_name = match (&u.firstname, &u.name) {
                    (Some(f), Some(n)) => format!("{} {}", f.trim(), n.trim()).trim().to_string(),
                    (Some(f), None) => f.clone(),
                    (None, Some(n)) => n.clone(),
                    (None, None) => u.handle.clone(),
                };
                RosterMemberSearchItem {
                    id: u.id,
                    handle: u.handle,
                    display_name,
                    is_active: u.is_active,
                }
            })
            .collect())
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct MyCurrentShiftResponse {
    pub unit: UnitRosterUnit,
    pub shift: RosterShiftResponse,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeAssistantRosterStatus {
    pub assigned: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roster_name: Option<String>,
    #[serde(skip)]
    pub unit_id: Option<uuid::Uuid>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RosterMemberSearchItem {
    pub id: uuid::Uuid,
    pub handle: String,
    pub display_name: String,
    pub is_active: bool,
}

#[derive(Debug, sqlx::FromRow)]
struct RosterShiftRow {
    id: uuid::Uuid,
    start_at: chrono::DateTime<chrono::Utc>,
    end_at: chrono::DateTime<chrono::Utc>,
    status: String,
}

#[derive(Debug, sqlx::FromRow)]
struct RosterAssignmentRow {
    position_name: String,
    position_order: i16,
    user_id: Option<uuid::Uuid>,
    handle: Option<String>,
    firstname: Option<String>,
    name: Option<String>,
    as_professional: Option<bool>,
    is_barracked: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct UnitRosterUnit {
    pub id: uuid::Uuid,
    pub name: String,
    pub entity_name: Option<String>,
    pub vehicle_name: Option<String>,
    pub roster_type: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct UnitRosterResponse {
    pub unit: UnitRosterUnit,
    pub shifts: Vec<RosterShiftResponse>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_intervention: Option<crate::services::alarm::LastInterventionSummary>,
}

/// One roster an alarm called, labelled with its unit. `shift` keeps the snake_case shape of
/// [`RosterShiftResponse`].
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalledShiftResponse {
    pub unit_id: uuid::Uuid,
    pub unit_name: String,
    pub shift: RosterShiftResponse,
}

#[derive(Debug, Clone, Serialize)]
pub struct RosterShiftResponse {
    pub id: uuid::Uuid,
    pub start_at: chrono::DateTime<chrono::Utc>,
    pub end_at: chrono::DateTime<chrono::Utc>,
    pub status: String,
    pub assignments: Vec<RosterAssignmentResponse>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RosterAssignmentResponse {
    pub position_name: String,
    pub position_order: i16,
    pub user_id: Option<uuid::Uuid>,
    pub user_handle: Option<String>,
    pub user_display_name: String,
    pub as_professional: Option<bool>,
    pub is_barracked: Option<bool>,
}

/// Slice shifts for kiosk: anchor = current shift, else first upcoming, else last shift.
pub fn apply_kiosk_shift_window(
    mut roster: UnitRosterResponse,
    now: chrono::DateTime<chrono::Utc>,
    before: i32,
    after: i32,
) -> UnitRosterResponse {
    let shifts = std::mem::take(&mut roster.shifts);
    if shifts.is_empty() {
        return roster;
    }
    let anchor = kiosk_shift_anchor_index(&shifts, now);
    let b = before.max(0) as usize;
    let a = after.max(0) as usize;
    let start = anchor.saturating_sub(b);
    let end = (anchor + a).min(shifts.len() - 1);
    roster.shifts = shifts[start..=end].to_vec();
    roster
}

fn kiosk_shift_anchor_index(
    shifts: &[RosterShiftResponse],
    now: chrono::DateTime<chrono::Utc>,
) -> usize {
    if let Some(i) = shifts
        .iter()
        .position(|s| s.start_at <= now && now <= s.end_at)
    {
        return i;
    }
    if let Some(i) = shifts.iter().position(|s| s.start_at > now) {
        return i;
    }
    shifts.len().saturating_sub(1)
}

#[cfg(test)]
mod kiosk_window_tests {
    use super::*;
    use chrono::TimeZone;

    fn shift_block(day: u32, start_h: u32, end_h: u32) -> RosterShiftResponse {
        let base = chrono::Utc.with_ymd_and_hms(2026, 5, day, 0, 0, 0).unwrap();
        RosterShiftResponse {
            id: uuid::Uuid::new_v4(),
            start_at: base + chrono::Duration::hours(start_h as i64),
            end_at: base + chrono::Duration::hours(end_h as i64),
            status: "active".into(),
            assignments: vec![],
        }
    }

    fn unit_roster(shifts: Vec<RosterShiftResponse>) -> UnitRosterResponse {
        UnitRosterResponse {
            unit: UnitRosterUnit {
                id: uuid::Uuid::new_v4(),
                name: "RTW1".into(),
                entity_name: None,
                vehicle_name: None,
                roster_type: None,
            },
            shifts,
            last_intervention: None,
        }
    }

    #[test]
    fn anchor_prefers_current_then_upcoming_then_last() {
        let shifts = vec![
            shift_block(13, 6, 14),
            shift_block(14, 6, 14),
            shift_block(15, 6, 14),
        ];
        let during = chrono::Utc.with_ymd_and_hms(2026, 5, 14, 10, 0, 0).unwrap();
        assert_eq!(kiosk_shift_anchor_index(&shifts, during), 1);

        let between = chrono::Utc.with_ymd_and_hms(2026, 5, 14, 20, 0, 0).unwrap();
        assert_eq!(kiosk_shift_anchor_index(&shifts, between), 2);

        let after_all = chrono::Utc.with_ymd_and_hms(2026, 5, 16, 10, 0, 0).unwrap();
        assert_eq!(kiosk_shift_anchor_index(&shifts, after_all), 2);
    }

    #[test]
    fn window_includes_before_current_and_after_rows() {
        let shifts: Vec<_> = (0..6).map(|i| shift_block(10 + i, 6, 14)).collect();
        let now = chrono::Utc.with_ymd_and_hms(2026, 5, 13, 10, 0, 0).unwrap();
        let out = apply_kiosk_shift_window(unit_roster(shifts), now, 1, 2);
        assert_eq!(out.shifts.len(), 4);
    }

    #[test]
    fn window_clamps_at_start_and_end() {
        let shifts: Vec<_> = (0..4).map(|i| shift_block(10 + i, 6, 14)).collect();
        let now = chrono::Utc.with_ymd_and_hms(2026, 5, 10, 10, 0, 0).unwrap();
        let out = apply_kiosk_shift_window(unit_roster(shifts), now, 3, 3);
        assert_eq!(out.shifts.len(), 4);
    }
}

// RosterProcessor continues below.

#[derive(Debug, Deserialize)]
struct RosterExportJson {
    name: String,
    #[serde(rename = "entityName")]
    entity_name: String,
    #[serde(rename = "type")]
    roster_type: Option<String>,
    exclusif: Option<bool>,
    #[serde(rename = "optionalGroup")]
    optional_group: Option<String>,
    #[serde(rename = "backupGroup")]
    backup_group: Option<String>,
    #[serde(rename = "useBackupWhen")]
    use_backup_when: Option<Vec<String>>,
    vehicle: Option<VehicleJson>,
    shifts: Vec<ShiftJson>,
}

#[derive(Debug, Deserialize)]
struct VehicleJson {
    name: Option<String>,
    #[serde(rename = "registrationNmber")]
    registration_number: Option<String>,
    #[serde(rename = "portalName")]
    portal_name: Option<String>,
    #[serde(rename = "type")]
    vehicle_type: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ShiftJson {
    #[serde(rename = "startDate")]
    start_date: String,
    #[serde(rename = "startTime")]
    start_time: String,
    #[serde(rename = "endDate")]
    end_date: String,
    #[serde(rename = "endTime")]
    end_time: String,
    status: String,
    positions: Vec<PositionJson>,
}

#[derive(Debug, Deserialize)]
struct PositionJson {
    #[serde(rename = "positionName")]
    position_name: String,
    #[serde(rename = "matriculeCGDIS")]
    matricule_cgdis: Option<String>,
    #[serde(rename = "firstName")]
    first_name: Option<String>,
    #[serde(rename = "name")]
    name: Option<String>,
    #[serde(rename = "asProfessional")]
    as_professional: Option<bool>,
    #[serde(rename = "isBarracked")]
    is_barracked: Option<bool>,
}

#[derive(Clone)]
pub struct RosterProcessor {
    pool: PgPool,
    config: RosterExportConfig,
    ignore_shift_date: bool,
}

impl RosterProcessor {
    pub fn new(pool: PgPool, config: RosterExportConfig) -> Self {
        Self {
            pool,
            config,
            ignore_shift_date: false,
        }
    }

    /// Replay mode: replace shifts even when the roster does not start today. Shifts from the
    /// roster's earliest shift onward are replaced (instead of from today), so replaying files
    /// in order leaves each unit with its newest roster. Development/testing only — deleting
    /// past shifts unlinks alarms and drops evaluation-request shift links.
    pub fn with_ignore_shift_date(mut self, ignore: bool) -> Self {
        self.ignore_shift_date = ignore;
        self
    }

    pub fn config(&self) -> &RosterExportConfig {
        &self.config
    }

    /// Root system group for export-driven alarm groups; created once if missing.
    async fn ensure_alarm_groups_root(tx: &mut Transaction<'_, Postgres>) -> AppResult<uuid::Uuid> {
        let inserted = sqlx::query_scalar::<_, uuid::Uuid>(
            r#"
            INSERT INTO groups (parent_id, name, description, is_system)
            VALUES (NULL, $1, 'Alarmgruppen aus dem Dienstplan-Export (optionalGroup / backupGroup)', true)
            ON CONFLICT (LOWER(name)) WHERE parent_id IS NULL DO NOTHING
            RETURNING id
            "#,
        )
        .bind(ALARM_GROUPS_ROOT_NAME)
        .fetch_optional(&mut **tx)
        .await?;
        if let Some(id) = inserted {
            tracing::info!("Created system group {}", ALARM_GROUPS_ROOT_NAME);
            return Ok(id);
        }
        Ok(sqlx::query_scalar::<_, uuid::Uuid>(
            "SELECT id FROM groups WHERE parent_id IS NULL AND LOWER(name) = LOWER($1)",
        )
        .bind(ALARM_GROUPS_ROOT_NAME)
        .fetch_one(&mut **tx)
        .await?)
    }

    /// Child of `Alarmgruppen` named after a unit's optionalGroup / backupGroup. Trimmed and
    /// case-insensitive; `None` for an empty or missing name. New groups are audited
    /// (`alarm_group_created`, no user) inside the import transaction.
    async fn ensure_alarm_group(
        tx: &mut Transaction<'_, Postgres>,
        parent_id: uuid::Uuid,
        name: Option<&str>,
        unit_name: &str,
    ) -> AppResult<Option<uuid::Uuid>> {
        let Some(name) = name.map(str::trim).filter(|n| !n.is_empty()) else {
            return Ok(None);
        };
        let inserted = sqlx::query_scalar::<_, uuid::Uuid>(
            r#"
            INSERT INTO groups (parent_id, name, is_system) VALUES ($1, $2, false)
            ON CONFLICT (parent_id, LOWER(name)) WHERE parent_id IS NOT NULL DO NOTHING
            RETURNING id
            "#,
        )
        .bind(parent_id)
        .bind(name)
        .fetch_optional(&mut **tx)
        .await?;
        if let Some(id) = inserted {
            tracing::info!(group = %name, unit = %unit_name, "Created alarm group");
            AuthService::create_audit_log_in_tx(
                tx,
                CreateAuditLog::new("alarm_group_created")
                    .with_resource("group", id)
                    .with_details(
                        serde_json::json!({ "name": name, "unit": unit_name, "parentId": parent_id }),
                    ),
            )
            .await?;
            return Ok(Some(id));
        }
        Ok(Some(
            sqlx::query_scalar::<_, uuid::Uuid>(
                "SELECT id FROM groups WHERE parent_id = $1 AND LOWER(name) = LOWER($2)",
            )
            .bind(parent_id)
            .bind(name)
            .fetch_one(&mut **tx)
            .await?,
        ))
    }

    /// Process a single roster JSON file. The caller deletes it on success and moves it to failures otherwise.
    pub async fn process_file(&self, path: &Path) -> AppResult<()> {
        let metadata = fs::metadata(path)
            .map_err(|e| AppError::Internal(format!("Failed to read file metadata: {e}")))?;
        if metadata.len() as usize > MAX_ROSTER_JSON_BYTES {
            return Err(AppError::Validation(format!(
                "Roster JSON exceeds {MAX_ROSTER_JSON_BYTES} byte limit"
            )));
        }

        let contents = fs::read_to_string(path)
            .map_err(|e| AppError::Internal(format!("Failed to read file: {e}")))?;

        let data: RosterExportJson = serde_json::from_str(&contents)
            .map_err(|e| AppError::Internal(format!("Invalid roster JSON: {e}")))?;

        let mut tx = self.pool.begin().await?;

        // Entity: insert if not exists (ON CONFLICT handles concurrent inserts of same entity)
        let entity_id: uuid::Uuid = match sqlx::query_scalar::<_, uuid::Uuid>(
            r#"
            INSERT INTO entities (name) VALUES ($1)
            ON CONFLICT (name) DO NOTHING
            RETURNING id
            "#,
        )
        .bind(&data.entity_name)
        .fetch_optional(&mut *tx)
        .await?
        {
            Some(id) => {
                tracing::info!("Created entity: {}", data.entity_name);
                id
            }
            None => {
                sqlx::query_scalar::<_, uuid::Uuid>("SELECT id FROM entities WHERE name = $1")
                    .bind(&data.entity_name)
                    .fetch_one(&mut *tx)
                    .await?
            }
        };

        // Alarm groups: optionalGroup / backupGroup from the export become children of the
        // system group "Alarmgruppen" and are linked to the unit by id.
        let alarm_groups_root_id = Self::ensure_alarm_groups_root(&mut tx).await?;
        let optional_group_id = Self::ensure_alarm_group(
            &mut tx,
            alarm_groups_root_id,
            data.optional_group.as_deref(),
            &data.name,
        )
        .await?;
        let backup_group_id = Self::ensure_alarm_group(
            &mut tx,
            alarm_groups_root_id,
            data.backup_group.as_deref(),
            &data.name,
        )
        .await?;

        // Unit: check if exists, create or update
        let use_backup_json = data
            .use_backup_when
            .as_ref()
            .map(|v| serde_json::to_value(v).unwrap());
        let vehicle_name = data.vehicle.as_ref().and_then(|v| v.name.as_ref());
        let vehicle_reg = data
            .vehicle
            .as_ref()
            .and_then(|v| v.registration_number.as_ref());
        let vehicle_portal = data.vehicle.as_ref().and_then(|v| v.portal_name.as_ref());
        let vehicle_type = data.vehicle.as_ref().and_then(|v| v.vehicle_type.as_ref());
        let exclusif = data.exclusif.unwrap_or(false);

        let unit_id: uuid::Uuid = {
            #[derive(sqlx::FromRow)]
            struct UnitRow {
                id: uuid::Uuid,
                // NULL for a manual vehicle without an entity, or after its entity was deleted.
                entity_id: Option<uuid::Uuid>,
                roster_type: Option<String>,
                exclusif: bool,
                optional_group: Option<String>,
                backup_group: Option<String>,
                use_backup_when: Option<serde_json::Value>,
                vehicle_name: Option<String>,
                vehicle_registration: Option<String>,
                vehicle_portal_name: Option<String>,
                vehicle_type: Option<String>,
                name: String,
                source: String,
                backup_group_id: Option<uuid::Uuid>,
            }

            // A manual vehicle of the same name (any case) is adopted: it becomes a roster unit
            // whose fields come from the export, and keeps its id and intervention history.
            let existing: Option<UnitRow> = sqlx::query_as(
                "SELECT id, entity_id, roster_type, exclusif, optional_group, backup_group, \
                 use_backup_when, vehicle_name, vehicle_registration, vehicle_portal_name, vehicle_type, \
                 name, source, backup_group_id \
                 FROM units WHERE name = $1 OR (source = 'manual' AND upper(name) = upper($1)) \
                 ORDER BY (name = $1) DESC LIMIT 1",
            )
            .bind(&data.name)
            .fetch_optional(&mut *tx)
            .await?;

            match existing {
                None => {
                    let id = sqlx::query_scalar::<_, uuid::Uuid>(
                        r#"
                        INSERT INTO units (
                            entity_id, name, roster_type, exclusif, optional_group, backup_group,
                            use_backup_when, vehicle_name, vehicle_registration, vehicle_portal_name, vehicle_type,
                            optional_group_id, backup_group_id
                        ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
                        RETURNING id
                        "#,
                    )
                    .bind(entity_id)
                    .bind(&data.name)
                    .bind(&data.roster_type)
                    .bind(exclusif)
                    .bind(&data.optional_group)
                    .bind(&data.backup_group)
                    .bind(&use_backup_json)
                    .bind(vehicle_name)
                    .bind(vehicle_reg)
                    .bind(vehicle_portal)
                    .bind(vehicle_type)
                    .bind(optional_group_id)
                    .bind(backup_group_id)
                    .fetch_one(&mut *tx)
                    .await?;
                    tracing::info!("Created unit: {}", data.name);
                    id
                }
                Some(row) => {
                    let adopted = row.source == "manual";
                    let entity_changed = row.entity_id != Some(entity_id);
                    let roster_changed = row.roster_type != data.roster_type;
                    let exclusif_changed = row.exclusif != exclusif;
                    let opt_grp_changed = row.optional_group != data.optional_group;
                    let backup_grp_changed = row.backup_group != data.backup_group;
                    let use_backup_changed = row.use_backup_when != use_backup_json;
                    let v_name_changed =
                        row.vehicle_name.as_deref() != vehicle_name.map(|s| s.as_str());
                    let v_reg_changed =
                        row.vehicle_registration.as_deref() != vehicle_reg.map(|s| s.as_str());
                    let v_portal_changed =
                        row.vehicle_portal_name.as_deref() != vehicle_portal.map(|s| s.as_str());
                    let v_type_changed =
                        row.vehicle_type.as_deref() != vehicle_type.map(|s| s.as_str());

                    if adopted
                        || entity_changed
                        || roster_changed
                        || exclusif_changed
                        || opt_grp_changed
                        || backup_grp_changed
                        || use_backup_changed
                        || v_name_changed
                        || v_reg_changed
                        || v_portal_changed
                        || v_type_changed
                    {
                        let mut changes = Vec::new();
                        if adopted {
                            changes.push("source");
                        }
                        if row.name != data.name {
                            changes.push("name");
                        }
                        if entity_changed {
                            changes.push("entity_id");
                        }
                        if roster_changed {
                            changes.push("roster_type");
                        }
                        if exclusif_changed {
                            changes.push("exclusif");
                        }
                        if opt_grp_changed {
                            changes.push("optional_group");
                        }
                        if backup_grp_changed {
                            changes.push("backup_group");
                        }
                        if use_backup_changed {
                            changes.push("use_backup_when");
                        }
                        if v_name_changed {
                            changes.push("vehicle_name");
                        }
                        if v_reg_changed {
                            changes.push("vehicle_registration");
                        }
                        if v_portal_changed {
                            changes.push("vehicle_portal_name");
                        }
                        if v_type_changed {
                            changes.push("vehicle_type");
                        }

                        sqlx::query(
                            r#"
                            UPDATE units SET
                                entity_id = $1, roster_type = $2, exclusif = $3,
                                optional_group = $4, backup_group = $5, use_backup_when = $6,
                                vehicle_name = $7, vehicle_registration = $8,
                                vehicle_portal_name = $9, vehicle_type = $10, name = $12,
                                source = 'roster', updated_at = NOW()
                            WHERE id = $11
                            "#,
                        )
                        .bind(entity_id)
                        .bind(&data.roster_type)
                        .bind(exclusif)
                        .bind(&data.optional_group)
                        .bind(&data.backup_group)
                        .bind(&use_backup_json)
                        .bind(vehicle_name)
                        .bind(vehicle_reg)
                        .bind(vehicle_portal)
                        .bind(vehicle_type)
                        .bind(row.id)
                        .bind(&data.name)
                        .execute(&mut *tx)
                        .await?;

                        tracing::info!("Updated unit: {} - changes: {:?}", data.name, changes);
                    }

                    if adopted {
                        tracing::info!(unit = %data.name, "Roster export adopted manual vehicle");
                        AuthService::create_audit_log_in_tx(
                            &mut tx,
                            CreateAuditLog::new("vehicle_adopted_by_roster")
                                .with_resource("vehicle", row.id)
                                .with_details(serde_json::json!({
                                    "name": data.name,
                                    "previousName": row.name,
                                    "entityId": entity_id,
                                    "previousBackupGroupId": row.backup_group_id,
                                    "backupGroupId": backup_group_id,
                                    "optionalGroupId": optional_group_id,
                                })),
                        )
                        .await?;
                    }

                    // Relink the alarm groups whenever the resolved ids differ (renamed or
                    // deleted group, first import after the migration).
                    let relinked = sqlx::query(
                        r#"
                        UPDATE units SET optional_group_id = $1, backup_group_id = $2, updated_at = NOW()
                        WHERE id = $3
                          AND (optional_group_id IS DISTINCT FROM $1 OR backup_group_id IS DISTINCT FROM $2)
                        "#,
                    )
                    .bind(optional_group_id)
                    .bind(backup_group_id)
                    .bind(row.id)
                    .execute(&mut *tx)
                    .await?
                    .rows_affected();
                    if relinked > 0 {
                        tracing::info!(
                            unit = %data.name,
                            optional_group_id = ?optional_group_id,
                            backup_group_id = ?backup_group_id,
                            "Linked alarm groups for unit"
                        );
                    }

                    row.id
                }
            }
        };

        // Only replace future shifts when the roster's earliest shift START DATE (calendar day in
        // Europe/Luxembourg, matching CIS export dates) is today. Otherwise keep DB shifts unchanged
        // so early / partial exports do not wipe the live schedule.
        let now = Utc::now();
        let today_lux = now.with_timezone(&Luxembourg).date_naive();
        let mut earliest_shift_date: Option<NaiveDate> = None;
        for s in &data.shifts {
            let d = NaiveDate::parse_from_str(&s.start_date, "%Y-%m-%d").map_err(|_| {
                AppError::Internal(format!("Invalid shift startDate: {}", s.start_date))
            })?;
            earliest_shift_date = Some(earliest_shift_date.map_or(d, |m| m.min(d)));
        }

        let skip_shift_replace = match earliest_shift_date {
            None => {
                tracing::warn!(
                    "Skipping roster shift update for unit {}: file contains no shifts",
                    data.name
                );
                true
            }
            Some(d) if d != today_lux && !self.ignore_shift_date => {
                tracing::warn!(
                    "Skipping roster shift update for unit {}: earliest shift date {} is not today ({}) in Europe/Luxembourg",
                    data.name,
                    d,
                    today_lux
                );
                true
            }
            Some(_) => false,
        };

        let mut shift_count = 0i32;

        if !skip_shift_replace {
            // Delete only shifts that end after local midnight (keep historical data). The
            // comparison is strict: yesterday's last shift ends exactly at midnight.
            let start_of_today = lux_day_start_utc(now)?;
            let replace_from = if self.ignore_shift_date {
                let mut earliest_start = start_of_today;
                for s in &data.shifts {
                    earliest_start =
                        earliest_start.min(parse_datetime(&s.start_date, &s.start_time)?);
                }
                earliest_start
            } else {
                start_of_today
            };
            // Alarms called on a shift about to be replaced. The FK is ON DELETE SET NULL, so
            // without re-linking below every re-import would drop the called shift from the
            // intervention (detail page, response round crew, `alarms:see_own`).
            let linked_alarm_ids: Vec<uuid::Uuid> = sqlx::query_scalar(
                r#"
                SELECT a.id
                FROM alarms a
                JOIN roster_shifts rs ON rs.id = a.roster_id
                WHERE rs.unit_id = $1 AND rs.end_at > $2
                "#,
            )
            .bind(unit_id)
            .bind(replace_from)
            .fetch_all(&mut *tx)
            .await?;

            sqlx::query("DELETE FROM roster_shifts WHERE unit_id = $1 AND end_at > $2")
                .bind(unit_id)
                .bind(replace_from)
                .execute(&mut *tx)
                .await?;

            for shift in &data.shifts {
                let start_at = parse_datetime(&shift.start_date, &shift.start_time)?;
                let end_at = parse_datetime(&shift.end_date, &shift.end_time)?;

                // Insert shift; on conflict (past shift we kept) skip - don't overwrite historical data
                let roster_shift_id: Option<uuid::Uuid> = sqlx::query_scalar(
                    r#"
                    INSERT INTO roster_shifts (unit_id, start_at, end_at, status)
                    VALUES ($1, $2, $3, $4)
                    ON CONFLICT (unit_id, start_at, end_at) DO NOTHING
                    RETURNING id
                    "#,
                )
                .bind(unit_id)
                .bind(start_at)
                .bind(end_at)
                .bind(&shift.status)
                .fetch_optional(&mut *tx)
                .await?;

                // Skip assignments for past shifts (we kept existing data)
                let roster_shift_id = match roster_shift_id {
                    Some(id) => id,
                    None => continue,
                };

                shift_count += 1;

                for (order, pos) in shift.positions.iter().enumerate() {
                    let user_id = match &pos.matricule_cgdis {
                        Some(m) if !m.is_empty() => {
                            let existing = sqlx::query_scalar::<_, Option<uuid::Uuid>>(
                                "SELECT id FROM users WHERE handle = $1",
                            )
                            .bind(m)
                            .fetch_optional(&mut *tx)
                            .await?
                            .flatten();

                            match existing {
                                Some(id) => {
                                    // Update firstname/name if null and roster has values
                                    if pos.first_name.is_some() || pos.name.is_some() {
                                        sqlx::query(
                                            r#"
                                            UPDATE users SET
                                                firstname = COALESCE(firstname, $1),
                                                name = COALESCE(name, $2),
                                                updated_at = NOW()
                                            WHERE id = $3 AND (firstname IS NULL OR name IS NULL)
                                            "#,
                                        )
                                        .bind(&pos.first_name)
                                        .bind(&pos.name)
                                        .bind(id)
                                        .execute(&mut *tx)
                                        .await?;
                                    }
                                    Some(id)
                                }
                                None if validate_handle(m) => {
                                    let user_id = sqlx::query_scalar::<_, uuid::Uuid>(
                                        r#"
                                        INSERT INTO users (firstname, name, handle, is_active)
                                        VALUES ($1, $2, $3, false)
                                        RETURNING id
                                        "#,
                                    )
                                    .bind(&pos.first_name)
                                    .bind(&pos.name)
                                    .bind(m)
                                    .fetch_one(&mut *tx)
                                    .await?;

                                    sqlx::query(
                                        r#"
                                        INSERT INTO user_groups (user_id, group_id)
                                        SELECT $1, g.id FROM groups g
                                        WHERE g.name = 'Mitglieder' AND g.is_system = true
                                        ON CONFLICT (user_id, group_id) DO NOTHING
                                        "#,
                                    )
                                    .bind(user_id)
                                    .execute(&mut *tx)
                                    .await?;

                                    let user_display = pos
                                        .first_name
                                        .as_ref()
                                        .and_then(|f| pos.name.as_ref().map(|n| format!("{f} {n}")))
                                        .unwrap_or_else(|| m.clone());
                                    tracing::info!("Created user: {} ({})", m, user_display);

                                    Some(user_id)
                                }
                                None => None,
                            }
                        }
                        _ => None,
                    };

                    // Map user to entity when user appears on a unit's roster
                    if let Some(uid) = user_id {
                        sqlx::query(
                            r#"
                            INSERT INTO user_entities (user_id, entity_id)
                            VALUES ($1, $2)
                            ON CONFLICT (user_id, entity_id) DO NOTHING
                            "#,
                        )
                        .bind(uid)
                        .bind(entity_id)
                        .execute(&mut *tx)
                        .await?;
                    }

                    sqlx::query(
                        r#"
                        INSERT INTO roster_assignments (roster_shift_id, position_name, position_order, user_id, as_professional, is_barracked)
                        VALUES ($1, $2, $3, $4, $5, $6)
                        "#,
                    )
                    .bind(roster_shift_id)
                    .bind(&pos.position_name)
                    .bind(order as i16)
                    .bind(user_id)
                    .bind(pos.as_professional)
                    .bind(pos.is_barracked)
                    .execute(&mut *tx)
                    .await?;
                }
            }

            if !linked_alarm_ids.is_empty() {
                // Same rule as the ingest lookup: the unit's shift covering the alarm time.
                // An alarm whose shift is gone from the new roster stays unlinked.
                sqlx::query(
                    r#"
                    UPDATE alarms a
                    SET roster_id = (
                        SELECT rs.id
                        FROM roster_shifts rs
                        WHERE rs.unit_id = $2
                          AND rs.start_at <= COALESCE(a.alarm_datetime, a.created_at)
                          AND rs.end_at >= COALESCE(a.alarm_datetime, a.created_at)
                        ORDER BY rs.start_at DESC
                        LIMIT 1
                    )
                    WHERE a.id = ANY($1) AND a.roster_id IS NULL
                    "#,
                )
                .bind(&linked_alarm_ids)
                .bind(unit_id)
                .execute(&mut *tx)
                .await?;
            }
        }

        // Record import
        let filename = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown");

        let import_status = if skip_shift_replace {
            "skipped"
        } else {
            "success"
        };

        sqlx::query(
            r#"
            INSERT INTO roster_imports (source_filename, unit_id, shift_count, status)
            VALUES ($1, $2, $3, $4)
            "#,
        )
        .bind(filename)
        .bind(unit_id)
        .bind(shift_count)
        .bind(import_status)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;

        if skip_shift_replace {
            tracing::info!(
                "Processed roster {}: unit {} — shifts skipped (status={})",
                filename,
                data.name,
                import_status
            );
        } else {
            tracing::info!(
                "Processed roster {}: {} shifts for unit {}",
                filename,
                shift_count,
                data.name
            );
        }

        Ok(())
    }

    /// Delete a processed file (its content is in the database), or keep a failed one
    /// under `failures/` for debugging until [`Self::cleanup_files_older_than`] removes it.
    pub fn move_after_processing(
        config: &RosterExportConfig,
        path: &Path,
        success: bool,
    ) -> AppResult<()> {
        if success {
            fs::remove_file(path)?;
            return Ok(());
        }
        let filename = path
            .file_name()
            .ok_or_else(|| AppError::Internal("Invalid path".into()))?;
        let dest_dir = config.tmp_base_path.join("failures");
        fs::create_dir_all(&dest_dir)?;
        let dest = dest_dir.join(filename);
        fs::rename(path, dest)?;
        Ok(())
    }

    /// Removes regular files under `folder` (`failures`, or the `archive` of earlier
    /// versions) whose modification time is older than `max_age`. Skips subdirectories.
    pub fn cleanup_files_older_than(
        config: &RosterExportConfig,
        folder: &str,
        max_age: Duration,
    ) -> AppResult<usize> {
        let dir = config.tmp_base_path.join(folder);
        if !dir.is_dir() {
            return Ok(0);
        }

        let cutoff = SystemTime::now()
            .checked_sub(max_age)
            .ok_or_else(|| AppError::Internal("System time before retention window".into()))?;

        let entries = fs::read_dir(&dir)
            .map_err(|e| AppError::Internal(format!("Failed to read {folder} dir: {e}")))?;

        let mut removed = 0usize;
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let modified = entry
                .metadata()
                .map_err(|e| AppError::Internal(format!("stat {path:?}: {e}")))?
                .modified()
                .map_err(|e| AppError::Internal(format!("mtime {path:?}: {e}")))?;

            if modified <= cutoff {
                fs::remove_file(&path).map_err(|e| {
                    AppError::Internal(format!("Failed to remove old roster file {path:?}: {e}"))
                })?;
                removed += 1;
                tracing::debug!(path = ?path, "Removed roster file past retention");
            }
        }

        Ok(removed)
    }

    /// Process all files in a folder (pending or failures)
    pub async fn process_folder(&self, folder: &str) -> AppResult<(usize, usize)> {
        let dir = self.config.tmp_base_path.join(folder);
        if !dir.exists() {
            return Ok((0, 0));
        }

        let entries = fs::read_dir(&dir)
            .map_err(|e| AppError::Internal(format!("Failed to read {folder}: {e}")))?;

        let mut success = 0;
        let mut failed = 0;

        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|e| e == "json") {
                match self.process_file(&path).await {
                    Ok(_) => {
                        Self::move_after_processing(&self.config, &path, true)?;
                        success += 1;
                    }
                    Err(e) => {
                        tracing::error!("Failed to process {:?}: {}", path, e);
                        if let Err(move_e) = Self::move_after_processing(&self.config, &path, false)
                        {
                            tracing::error!("Failed to move to failures: {}", move_e);
                        }
                        failed += 1;
                    }
                }
            }
        }

        Ok((success, failed))
    }
}

fn parse_datetime(date_str: &str, time_str: &str) -> AppResult<chrono::DateTime<chrono::Utc>> {
    let date = NaiveDate::parse_from_str(date_str, "%Y-%m-%d")
        .map_err(|_| AppError::Internal(format!("Invalid date: {date_str}")))?;
    let time = NaiveTime::parse_from_str(time_str, "%H:%M")
        .map_err(|_| AppError::Internal(format!("Invalid time: {time_str}")))?;
    let naive = NaiveDateTime::new(date, time);
    let dt_lux = Luxembourg
        .from_local_datetime(&naive)
        .earliest()
        .ok_or_else(|| AppError::Internal("Invalid datetime".to_string()))?;
    Ok(dt_lux.with_timezone(&chrono::Utc))
}

/// Start of `now`'s Europe/Luxembourg day, in UTC. Shifts ending after this are replaced by an import.
fn lux_day_start_utc(now: chrono::DateTime<Utc>) -> AppResult<chrono::DateTime<Utc>> {
    let midnight = now
        .with_timezone(&Luxembourg)
        .date_naive()
        .and_time(NaiveTime::MIN);
    let dt_lux = Luxembourg
        .from_local_datetime(&midnight)
        .earliest()
        .ok_or_else(|| AppError::Internal("Invalid local midnight".to_string()))?;
    Ok(dt_lux.with_timezone(&Utc))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Processed roster files hold names and handles and are not kept; failed ones are kept
    /// for debugging and removed once they are past the retention.
    #[test]
    fn processed_file_is_deleted_and_failures_expire() {
        let base = std::env::temp_dir().join(crate::test_support::unique_name("roster-files"));
        let pending = base.join("pending");
        fs::create_dir_all(&pending).unwrap();
        let mut config = crate::test_support::config().roster_export;
        config.tmp_base_path = base.clone();

        let ok = pending.join("ok.json");
        let bad = pending.join("bad.json");
        fs::write(&ok, b"{}").unwrap();
        fs::write(&bad, b"{}").unwrap();

        RosterProcessor::move_after_processing(&config, &ok, true).unwrap();
        assert!(!ok.exists());
        assert!(!base.join("archive").exists());

        RosterProcessor::move_after_processing(&config, &bad, false).unwrap();
        let failed = base.join("failures").join("bad.json");
        assert!(failed.exists());

        let day = Duration::from_secs(24 * 60 * 60);
        assert_eq!(
            RosterProcessor::cleanup_files_older_than(&config, "failures", day).unwrap(),
            0
        );
        assert!(failed.exists());
        assert_eq!(
            RosterProcessor::cleanup_files_older_than(&config, "failures", Duration::ZERO).unwrap(),
            1
        );
        assert!(!failed.exists());

        fs::remove_dir_all(&base).unwrap();
    }
    use crate::test_support;

    #[test]
    fn parse_datetime_takes_the_earliest_reading_of_an_ambiguous_time() {
        let dt = parse_datetime("2026-10-25", "02:30").expect("ambiguous time should parse");
        assert_eq!(dt.to_rfc3339(), "2026-10-25T00:30:00+00:00");
    }

    fn utc(s: &str) -> chrono::DateTime<Utc> {
        chrono::DateTime::parse_from_rfc3339(s)
            .unwrap()
            .with_timezone(&Utc)
    }

    #[test]
    fn lux_day_start_is_local_midnight_in_summer_time() {
        let start = lux_day_start_utc(utc("2026-10-14T22:30:00Z")).unwrap();
        assert_eq!(start, utc("2026-10-14T22:00:00Z"));
    }

    #[test]
    fn lux_day_start_is_local_midnight_in_winter_time() {
        let start = lux_day_start_utc(utc("2026-10-26T23:30:00Z")).unwrap();
        assert_eq!(start, utc("2026-10-26T23:00:00Z"));
    }

    #[test]
    fn lux_day_start_on_dst_change_day() {
        let start = lux_day_start_utc(utc("2026-10-25T12:00:00Z")).unwrap();
        assert_eq!(start, utc("2026-10-24T22:00:00Z"));
    }

    #[tokio::test]
    async fn import_keeps_shifts_that_ended_before_today() {
        let Some(pool) = test_support::pool().await else {
            return;
        };
        let name = test_support::unique_name("Test-RTW");
        let entity_name = test_support::unique_name("Test-Entity");
        let unit_id: uuid::Uuid =
            sqlx::query_scalar("INSERT INTO units (name) VALUES ($1) RETURNING id")
                .bind(&name)
                .fetch_one(&pool)
                .await
                .unwrap();

        let today = Utc::now().with_timezone(&Luxembourg).date_naive();
        let yesterday = today.pred_opt().unwrap();
        let (today, yesterday) = (today.to_string(), yesterday.to_string());
        let yesterday_shifts = [
            (
                parse_datetime(&yesterday, "10:00").unwrap(),
                parse_datetime(&yesterday, "12:00").unwrap(),
            ),
            (
                parse_datetime(&yesterday, "22:00").unwrap(),
                parse_datetime(&today, "00:00").unwrap(),
            ),
        ];
        for (start_at, end_at) in yesterday_shifts {
            sqlx::query(
                "INSERT INTO roster_shifts (unit_id, start_at, end_at, status) \
                 VALUES ($1, $2, $3, 'COMPLETE')",
            )
            .bind(unit_id)
            .bind(start_at)
            .bind(end_at)
            .execute(&pool)
            .await
            .unwrap();
        }

        let dir = std::env::temp_dir().join(test_support::unique_name("roster-import"));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("export.json");
        let shift = |start: &str, end: &str| {
            serde_json::json!({
                "startDate": today, "startTime": start,
                "endDate": today, "endTime": end,
                "status": "COMPLETE", "positions": [],
            })
        };
        let export = serde_json::json!({
            "name": name,
            "entityName": entity_name,
            "shifts": [shift("00:00", "06:00"), shift("06:00", "12:00")],
        });
        fs::write(&path, export.to_string()).unwrap();
        let config = RosterExportConfig {
            subject: String::new(),
            sender: String::new(),
            tmp_base_path: dir.clone(),
        };
        RosterProcessor::new(pool.clone(), config)
            .process_file(&path)
            .await
            .unwrap();

        let stored: Vec<(chrono::DateTime<Utc>, chrono::DateTime<Utc>)> = sqlx::query_as(
            "SELECT start_at, end_at FROM roster_shifts WHERE unit_id = $1 ORDER BY start_at",
        )
        .bind(unit_id)
        .fetch_all(&pool)
        .await
        .unwrap();
        let expected = vec![
            yesterday_shifts[0],
            yesterday_shifts[1],
            (
                parse_datetime(&today, "00:00").unwrap(),
                parse_datetime(&today, "06:00").unwrap(),
            ),
            (
                parse_datetime(&today, "06:00").unwrap(),
                parse_datetime(&today, "12:00").unwrap(),
            ),
        ];
        assert_eq!(stored, expected, "yesterday kept, today inserted");

        let entity_id: Option<uuid::Uuid> =
            sqlx::query_scalar("SELECT entity_id FROM units WHERE id = $1")
                .bind(unit_id)
                .fetch_one(&pool)
                .await
                .unwrap();
        test_support::delete_unit(&pool, unit_id).await;
        let _ = sqlx::query("DELETE FROM entities WHERE id = $1")
            .bind(entity_id)
            .execute(&pool)
            .await;
        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn import_adopts_manual_vehicle_of_the_same_name() {
        let Some(pool) = test_support::pool().await else {
            return;
        };
        let name = test_support::unique_name("Test-MTW");
        let entity_name = test_support::unique_name("Test-Entity");
        let backup_group = test_support::unique_name("Test-Backup");
        let (old_group_id, member) = test_support::group_with_member(&pool).await;
        let unit_id: uuid::Uuid = sqlx::query_scalar(
            "INSERT INTO units (name, source, vehicle_name, backup_group_id) \
             VALUES ($1, 'manual', 'Handmade', $2) RETURNING id",
        )
        .bind(name.to_lowercase())
        .bind(old_group_id)
        .fetch_one(&pool)
        .await
        .unwrap();

        let dir = std::env::temp_dir().join(test_support::unique_name("roster-import"));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("export.json");
        let export = serde_json::json!({
            "name": name,
            "entityName": entity_name,
            "type": "AMBULANCE",
            "backupGroup": backup_group,
            "vehicle": { "name": "MTW 1", "registrationNmber": "LU 1234", "type": "MTW" },
            "shifts": [],
        });
        fs::write(&path, export.to_string()).unwrap();
        let config = RosterExportConfig {
            subject: String::new(),
            sender: String::new(),
            tmp_base_path: dir.clone(),
        };
        RosterProcessor::new(pool.clone(), config)
            .process_file(&path)
            .await
            .unwrap();

        #[derive(sqlx::FromRow)]
        struct Adopted {
            id: uuid::Uuid,
            name: String,
            source: String,
            vehicle_name: Option<String>,
            vehicle_registration: Option<String>,
            backup_group_id: Option<uuid::Uuid>,
            entity_id: Option<uuid::Uuid>,
        }
        let rows: Vec<Adopted> = sqlx::query_as(
            "SELECT id, name, source, vehicle_name, vehicle_registration, backup_group_id, entity_id \
             FROM units WHERE upper(name) = upper($1)",
        )
        .bind(&name)
        .fetch_all(&pool)
        .await
        .unwrap();
        assert_eq!(rows.len(), 1, "adopted, not duplicated");
        let unit = &rows[0];
        assert_eq!(unit.id, unit_id);
        assert_eq!(unit.name, name);
        assert_eq!(unit.source, "roster");
        assert_eq!(unit.vehicle_name.as_deref(), Some("MTW 1"));
        assert_eq!(unit.vehicle_registration.as_deref(), Some("LU 1234"));
        assert!(unit.backup_group_id.is_some());
        assert_ne!(unit.backup_group_id, Some(old_group_id));
        let audits: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM audit_logs \
             WHERE action = 'vehicle_adopted_by_roster' AND resource_id = $1",
        )
        .bind(unit_id)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(audits, 1);

        let new_group_id = unit.backup_group_id;
        let entity_id = unit.entity_id;
        test_support::delete_unit(&pool, unit_id).await;
        let _ = sqlx::query(
            "DELETE FROM audit_logs WHERE action = 'alarm_group_created' AND resource_id = $1",
        )
        .bind(new_group_id)
        .execute(&pool)
        .await;
        let _ = sqlx::query("DELETE FROM groups WHERE id = $1")
            .bind(new_group_id)
            .execute(&pool)
            .await;
        let _ = sqlx::query("DELETE FROM entities WHERE id = $1")
            .bind(entity_id)
            .execute(&pool)
            .await;
        test_support::delete_group_with_member(&pool, old_group_id, member).await;
        let _ = fs::remove_dir_all(&dir);
    }
}
