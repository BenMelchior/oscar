use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use chrono::{Duration, Utc};
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use rand::Rng;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::{
    config::Config,
    db,
    error::{AppError, AppResult},
    models::{
        validate_handle, AuthToken, CreateAuditLog, CreateUser, Entity, Group, RefreshToken, User,
        UserWithPermissions,
    },
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserListItem {
    pub id: Uuid,
    pub firstname: Option<String>,
    pub name: Option<String>,
    pub email: Option<String>,
    pub handle: String,
    pub display_name: String,
    pub is_active: bool,
    pub roles: Vec<String>,
    pub entity_names: Vec<String>,
    pub group_names: Vec<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateUser {
    pub firstname: Option<String>,
    pub name: Option<String>,
    pub email: Option<String>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleListItem {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub is_system: bool,
    pub permissions: Vec<String>,
    /// Groups that have this role assigned via group_roles
    #[serde(rename = "groupCount")]
    pub group_count: i32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionListItem {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntityListItem {
    pub id: Uuid,
    pub name: String,
    pub is_primary: bool,
    pub user_count: i32,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupListItem {
    pub id: Uuid,
    pub parent_id: Option<Uuid>,
    pub parent_name: Option<String>,
    pub name: String,
    pub description: Option<String>,
    #[serde(rename = "isSystem")]
    pub is_system: bool,
    pub roles: Vec<String>,
    pub user_count: i32,
    pub child_count: i32,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, Default)]
pub struct AuditLogFilter {
    pub user_id: Option<Uuid>,
    /// Only entries without a user (system events). Ignored when `user_id` is set.
    pub system_only: bool,
    pub action: Option<String>,
    pub resource_type: Option<String>,
    pub resource_id: Option<Uuid>,
    /// Prefix match on the client IP, e.g. `192.168.` or a full address.
    pub ip_address: Option<String>,
    /// Case-insensitive substring over action, resource, details, IP and user name/handle.
    pub search: Option<String>,
    pub from: Option<chrono::DateTime<chrono::Utc>>,
    pub to: Option<chrono::DateTime<chrono::Utc>>,
    pub limit: i64,
    pub offset: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditLogFacetValue {
    pub value: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditLogFacetUser {
    pub id: Uuid,
    pub handle: Option<String>,
    pub display_name: Option<String>,
    pub count: i64,
}

/// Distinct values present in `audit_logs`, for the filter dropdowns.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditLogFacets {
    pub actions: Vec<AuditLogFacetValue>,
    pub resource_types: Vec<AuditLogFacetValue>,
    pub users: Vec<AuditLogFacetUser>,
    pub system_count: i64,
}

/// Escapes `%`, `_` and `\` so user input matches literally inside a LIKE pattern.
fn escape_like(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for c in input.chars() {
        if matches!(c, '%' | '_' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// WHERE clause shared by the audit log list, count and export queries. A macro so it can be
/// spliced with `concat!` at compile time; parameters are bound by `bind_audit_log_filter!`.
macro_rules! audit_log_where {
    () => {
        r#"
        WHERE ($1::uuid IS NULL OR al.user_id = $1)
          AND ($2::bool IS NOT TRUE OR $1::uuid IS NOT NULL OR al.user_id IS NULL)
          AND ($3::text IS NULL OR al.action = $3)
          AND ($4::text IS NULL OR al.resource_type = $4)
          AND ($5::uuid IS NULL OR al.resource_id = $5)
          AND ($6::text IS NULL OR host(al.ip_address) LIKE $6)
          AND ($7::text IS NULL OR (
                al.action ILIKE $7
                OR al.resource_type ILIKE $7
                OR al.resource_id::text ILIKE $7
                OR al.details::text ILIKE $7
                OR host(al.ip_address) ILIKE $7
                OR u.handle ILIKE $7
                OR CONCAT_WS(' ', u.firstname, u.name) ILIKE $7
              ))
          AND ($8::timestamptz IS NULL OR al.created_at >= $8)
          AND ($9::timestamptz IS NULL OR al.created_at <= $9)
        "#
    };
}

macro_rules! bind_audit_log_filter {
    ($query:expr, $filter:expr) => {
        $query
            .bind($filter.user_id)
            .bind($filter.system_only)
            .bind($filter.action.as_deref())
            .bind($filter.resource_type.as_deref())
            .bind($filter.resource_id)
            .bind(
                $filter
                    .ip_address
                    .as_deref()
                    .map(|ip| format!("{}%", escape_like(ip))),
            )
            .bind(
                $filter
                    .search
                    .as_deref()
                    .map(|s| format!("%{}%", escape_like(s))),
            )
            .bind($filter.from)
            .bind($filter.to)
    };
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditLogListItem {
    pub id: Uuid,
    pub user_id: Option<Uuid>,
    pub user_handle: Option<String>,
    pub user_display_name: Option<String>,
    pub action: String,
    pub resource_type: Option<String>,
    pub resource_id: Option<Uuid>,
    pub details: Option<serde_json::Value>,
    pub ip_address: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

/// One entry of a user's own audit trail. Deliberately without `details`: those can name other
/// people (admin actions on a target account) and are for administrators only.
#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct OwnAuditLogItem {
    pub id: Uuid,
    pub action: String,
    pub resource_type: Option<String>,
    pub ip_address: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

/// Seeded system group names (see migrations).
pub const MEMBERS_GROUP_NAME: &str = "Mitglieder";
pub const ADMINISTRATORS_GROUP_NAME: &str = "Administratoren";

/// Stored avatar row for streaming to the client.
pub struct UserAvatar {
    pub content_type: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    pub sub: Uuid, // user id
    pub email: String,
    pub exp: i64, // expiration timestamp
    pub iat: i64, // issued at timestamp
    /// Unique token id, used for the logout denylist. Optional so tokens
    /// issued before this field existed remain valid until they expire.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jti: Option<Uuid>,
}

pub struct AuthService {
    pub(crate) pool: PgPool,
    pub(crate) config: Config,
}

impl AuthService {
    pub fn new(pool: PgPool, config: Config) -> Self {
        Self { pool, config }
    }

    // User management
    pub async fn create_user(&self, mut create_user: CreateUser) -> AppResult<User> {
        create_user.email = crate::validation::normalize_email(&create_user.email);
        // Validate handle format
        if !validate_handle(&create_user.handle) {
            return Err(AppError::InvalidHandleFormat);
        }

        if !crate::validation::is_valid_email(&create_user.email) {
            return Err(AppError::Validation(
                "Ungueltige E-Mail-Adresse.".to_string(),
            ));
        }

        // Check if user already exists
        let existing: Option<User> =
            sqlx::query_as("SELECT * FROM users WHERE email = $1 OR handle = $2")
                .bind(&create_user.email)
                .bind(&create_user.handle)
                .fetch_optional(&self.pool)
                .await?;

        if existing.is_some() {
            return Err(AppError::UserAlreadyExists);
        }

        let user: User = sqlx::query_as(
            r#"
            INSERT INTO users (firstname, name, email, handle, is_active)
            VALUES ($1, $2, $3, $4, false)
            RETURNING *
            "#,
        )
        .bind(&create_user.firstname)
        .bind(&create_user.name)
        .bind(&create_user.email)
        .bind(&create_user.handle)
        .fetch_one(&self.pool)
        .await?;

        // Add to default Mitglieder group (inherits `user` role via group_roles)
        sqlx::query(
            r#"
            INSERT INTO user_groups (user_id, group_id)
            SELECT $1, g.id FROM groups g WHERE g.name = $2 AND g.is_system = true
            ON CONFLICT (user_id, group_id) DO NOTHING
            "#,
        )
        .bind(user.id)
        .bind(MEMBERS_GROUP_NAME)
        .execute(&self.pool)
        .await?;

        Ok(user)
    }

    pub async fn create_admin(&self, mut create_user: CreateUser) -> AppResult<User> {
        create_user.email = crate::validation::normalize_email(&create_user.email);
        // Validate handle format
        if !validate_handle(&create_user.handle) {
            return Err(AppError::InvalidHandleFormat);
        }

        if !crate::validation::is_valid_email(&create_user.email) {
            return Err(AppError::Validation(
                "Ungueltige E-Mail-Adresse.".to_string(),
            ));
        }

        // Check if user with this handle already exists
        let existing: Option<User> = sqlx::query_as("SELECT * FROM users WHERE handle = $1")
            .bind(&create_user.handle)
            .fetch_optional(&self.pool)
            .await?;

        let user = match existing {
            Some(u) => {
                // Update email and activate (handle already in DB, e.g. from roster import)
                sqlx::query(
                    "UPDATE users SET email = $1, is_active = true, updated_at = NOW() WHERE id = $2",
                )
                .bind(&create_user.email)
                .bind(u.id)
                .execute(&self.pool)
                .await?;

                let mut updated = u;
                updated.email = Some(create_user.email);
                updated.is_active = true;
                updated
            }
            None => {
                // Create new user (admin CLI users are active by default)
                sqlx::query_as(
                    r#"
                    INSERT INTO users (firstname, name, email, handle, is_active)
                    VALUES ($1, $2, $3, $4, true)
                    RETURNING *
                    "#,
                )
                .bind(&create_user.firstname)
                .bind(&create_user.name)
                .bind(&create_user.email)
                .bind(&create_user.handle)
                .fetch_one(&self.pool)
                .await?
            }
        };

        // Add to Administratoren group (inherits `admin` role via group_roles)
        sqlx::query(
            r#"
            INSERT INTO user_groups (user_id, group_id)
            SELECT $1, g.id FROM groups g WHERE g.name = $2 AND g.is_system = true
            ON CONFLICT (user_id, group_id) DO NOTHING
            "#,
        )
        .bind(user.id)
        .bind(ADMINISTRATORS_GROUP_NAME)
        .execute(&self.pool)
        .await?;

        Ok(user)
    }

    /// Check database connectivity (for health endpoint).
    pub async fn health_check(&self) -> AppResult<()> {
        db::health_check(&self.pool).await
    }

    pub async fn get_user_by_id(&self, id: Uuid) -> AppResult<User> {
        sqlx::query_as("SELECT * FROM users WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or(AppError::UserNotFound)
    }

    pub async fn get_user_by_email(&self, email: &str) -> AppResult<User> {
        let normalized = crate::validation::normalize_email(email);
        sqlx::query_as("SELECT * FROM users WHERE email IS NOT NULL AND LOWER(email) = $1")
            .bind(normalized)
            .fetch_optional(&self.pool)
            .await?
            .ok_or(AppError::UserNotFound)
    }

    /// Get user with all their roles and permissions
    pub async fn get_user_with_permissions(&self, user_id: Uuid) -> AppResult<UserWithPermissions> {
        let user = self.get_user_by_id(user_id).await?;

        // Roles inherited from all groups the user belongs to
        let roles: Vec<String> = sqlx::query_scalar(
            r#"
            SELECT DISTINCT r.name
            FROM roles r
            INNER JOIN group_roles gr ON gr.role_id = r.id
            INNER JOIN user_groups ug ON ug.group_id = gr.group_id
            WHERE ug.user_id = $1
            ORDER BY r.name
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;

        // Permissions from those roles
        let permissions: Vec<String> = sqlx::query_scalar(
            r#"
            SELECT DISTINCT p.name
            FROM permissions p
            INNER JOIN role_permissions rp ON rp.permission_id = p.id
            INNER JOIN group_roles gr ON gr.role_id = rp.role_id
            INNER JOIN user_groups ug ON ug.group_id = gr.group_id
            WHERE ug.user_id = $1
            ORDER BY p.name
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;

        // Get user's entity names (from user_entities, for frontend roster filtering)
        let entity_names: Vec<String> = sqlx::query_scalar(
            r#"
            SELECT e.name
            FROM user_entities ue
            INNER JOIN entities e ON e.id = ue.entity_id
            WHERE ue.user_id = $1
            ORDER BY e.name
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(UserWithPermissions {
            id: user.id,
            firstname: user.firstname,
            name: user.name,
            email: user.email.clone(),
            handle: user.handle,
            is_active: user.is_active,
            roles,
            permissions,
            entity_names,
            created_at: user.created_at,
            updated_at: user.updated_at,
        })
    }

    /// Assign a role to a group
    pub async fn assign_role_to_group(&self, group_id: Uuid, role_name: &str) -> AppResult<()> {
        let _ = self.get_group_by_id(group_id).await?;
        sqlx::query(
            r#"
            INSERT INTO group_roles (group_id, role_id)
            SELECT $1, id FROM roles WHERE name = $2
            ON CONFLICT (group_id, role_id) DO NOTHING
            "#,
        )
        .bind(group_id)
        .bind(role_name)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    /// Remove a role from a group
    pub async fn remove_role_from_group(&self, group_id: Uuid, role_name: &str) -> AppResult<()> {
        let g = self.get_group_by_id(group_id).await?;
        if g.is_system {
            if g.name == ADMINISTRATORS_GROUP_NAME && role_name == "admin" {
                return Err(AppError::Validation(
                    "Cannot remove admin role from Administratoren group".into(),
                ));
            }
            if g.name == MEMBERS_GROUP_NAME && role_name == "user" {
                return Err(AppError::Validation(
                    "Cannot remove user role from Mitglieder group".into(),
                ));
            }
        }

        sqlx::query(
            r#"
            DELETE FROM group_roles
            WHERE group_id = $1 AND role_id = (SELECT id FROM roles WHERE name = $2)
            "#,
        )
        .bind(group_id)
        .bind(role_name)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    /// List all users with roles and entity names (for admin)
    pub async fn list_users(&self) -> AppResult<Vec<UserListItem>> {
        self.list_users_filtered(false).await
    }

    /// List users in the Mitglieder group (for account activation workflows).
    pub async fn list_mitglieder_users(&self) -> AppResult<Vec<UserListItem>> {
        self.list_users_filtered(true).await
    }

    pub async fn user_is_mitglieder_member(&self, user_id: Uuid) -> AppResult<bool> {
        let ok: bool = sqlx::query_scalar(
            r#"
            SELECT EXISTS (
                SELECT 1
                FROM user_groups ug
                INNER JOIN groups g ON g.id = ug.group_id
                WHERE ug.user_id = $1 AND g.name = 'Mitglieder'
            )
            "#,
        )
        .bind(user_id)
        .fetch_one(&self.pool)
        .await?;
        Ok(ok)
    }

    async fn list_users_filtered(&self, only_mitglieder: bool) -> AppResult<Vec<UserListItem>> {
        #[derive(sqlx::FromRow)]
        struct UserRow {
            id: Uuid,
            firstname: Option<String>,
            name: Option<String>,
            email: Option<String>,
            handle: String,
            is_active: bool,
            created_at: chrono::DateTime<chrono::Utc>,
        }

        let users: Vec<UserRow> = if only_mitglieder {
            sqlx::query_as(
                r#"
                SELECT DISTINCT u.id, u.firstname, u.name, u.email, u.handle, u.is_active, u.created_at
                FROM users u
                INNER JOIN user_groups ug ON ug.user_id = u.id
                INNER JOIN groups g ON g.id = ug.group_id
                WHERE g.name = 'Mitglieder' AND u.deleted_at IS NULL
                ORDER BY u.handle
                "#,
            )
            .fetch_all(&self.pool)
            .await?
        } else {
            sqlx::query_as(
                "SELECT id, firstname, name, email, handle, is_active, created_at FROM users WHERE deleted_at IS NULL ORDER BY handle",
            )
            .fetch_all(&self.pool)
            .await?
        };

        let mut result = Vec::with_capacity(users.len());
        for u in users {
            let roles: Vec<String> = sqlx::query_scalar(
                r#"
                SELECT DISTINCT r.name
                FROM roles r
                INNER JOIN group_roles gr ON gr.role_id = r.id
                INNER JOIN user_groups ug ON ug.group_id = gr.group_id
                WHERE ug.user_id = $1
                ORDER BY r.name
                "#,
            )
            .bind(u.id)
            .fetch_all(&self.pool)
            .await?;

            let entity_names: Vec<String> = sqlx::query_scalar(
                r#"
                SELECT e.name FROM entities e
                INNER JOIN user_entities ue ON ue.entity_id = e.id
                WHERE ue.user_id = $1
                ORDER BY e.name
                "#,
            )
            .bind(u.id)
            .fetch_all(&self.pool)
            .await?;

            let group_names: Vec<String> = sqlx::query_scalar(
                "SELECT g.name FROM groups g INNER JOIN user_groups ug ON ug.group_id = g.id WHERE ug.user_id = $1 ORDER BY g.name",
            )
            .bind(u.id)
            .fetch_all(&self.pool)
            .await?;

            let display_name = match (&u.firstname, &u.name) {
                (Some(f), Some(n)) => format!("{} {}", f.trim(), n.trim()).trim().to_string(),
                (Some(f), None) => f.clone(),
                (None, Some(n)) => n.clone(),
                (None, None) => u.handle.clone(),
            };

            result.push(UserListItem {
                id: u.id,
                firstname: u.firstname,
                name: u.name,
                email: u.email,
                handle: u.handle,
                display_name,
                is_active: u.is_active,
                roles,
                entity_names,
                group_names,
                created_at: u.created_at,
            });
        }

        Ok(result)
    }

    /// Update user (firstname, name, email, is_active)
    pub async fn update_user(&self, user_id: Uuid, update: &UpdateUser) -> AppResult<User> {
        let existing = self.get_user_by_id(user_id).await?;

        let firstname = update.firstname.clone().or(existing.firstname);
        let name = update.name.clone().or(existing.name);
        let email = update
            .email
            .as_deref()
            .map(crate::validation::normalize_email)
            .or(existing.email);
        let is_active = update.is_active.unwrap_or(existing.is_active);

        sqlx::query(
            r#"
            UPDATE users SET firstname = $1, name = $2, email = $3, is_active = $4, updated_at = NOW()
            WHERE id = $5
            "#,
        )
        .bind(&firstname)
        .bind(&name)
        .bind(&email)
        .bind(is_active)
        .bind(user_id)
        .execute(&self.pool)
        .await?;

        self.get_user_by_id(user_id).await
    }

    /// Assign user to entity
    pub async fn assign_user_to_entity(&self, user_id: Uuid, entity_id: Uuid) -> AppResult<()> {
        sqlx::query(
            "INSERT INTO user_entities (user_id, entity_id) VALUES ($1, $2) ON CONFLICT (user_id, entity_id) DO NOTHING",
        )
        .bind(user_id)
        .bind(entity_id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Remove user from entity
    pub async fn remove_user_from_entity(&self, user_id: Uuid, entity_id: Uuid) -> AppResult<()> {
        sqlx::query("DELETE FROM user_entities WHERE user_id = $1 AND entity_id = $2")
            .bind(user_id)
            .bind(entity_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// List all entities with user count (for admin)
    pub async fn list_entities(&self) -> AppResult<Vec<EntityListItem>> {
        #[derive(sqlx::FromRow)]
        struct EntityRow {
            id: Uuid,
            name: String,
            is_primary: bool,
            created_at: chrono::DateTime<chrono::Utc>,
        }

        let entities: Vec<EntityRow> =
            sqlx::query_as("SELECT id, name, is_primary, created_at FROM entities ORDER BY name")
                .fetch_all(&self.pool)
                .await?;

        let mut result = Vec::with_capacity(entities.len());
        for e in entities {
            let user_count: i64 =
                sqlx::query_scalar("SELECT COUNT(*) FROM user_entities WHERE entity_id = $1")
                    .bind(e.id)
                    .fetch_one(&self.pool)
                    .await?;

            result.push(EntityListItem {
                id: e.id,
                name: e.name,
                is_primary: e.is_primary,
                user_count: user_count as i32,
                created_at: e.created_at,
            });
        }

        Ok(result)
    }

    /// Set entity as primary (unsets any other primary)
    pub async fn set_primary_entity(&self, entity_id: Uuid) -> AppResult<Entity> {
        let _ = self.get_entity_by_id(entity_id).await?;

        let mut tx = self.pool.begin().await?;

        sqlx::query("UPDATE entities SET is_primary = false WHERE is_primary = true")
            .execute(&mut *tx)
            .await?;

        sqlx::query("UPDATE entities SET is_primary = true, updated_at = NOW() WHERE id = $1")
            .bind(entity_id)
            .execute(&mut *tx)
            .await?;

        tx.commit().await?;

        self.get_entity_by_id(entity_id).await
    }

    /// Update entity name
    pub async fn update_entity(&self, entity_id: Uuid, name: &str) -> AppResult<Entity> {
        let name = name.trim();
        if name.is_empty() {
            return Err(AppError::Validation("Entity name cannot be empty".into()));
        }

        let _ = self.get_entity_by_id(entity_id).await?;

        let other = sqlx::query_scalar::<_, Option<Uuid>>(
            "SELECT id FROM entities WHERE LOWER(name) = LOWER($1) AND id != $2",
        )
        .bind(name)
        .bind(entity_id)
        .fetch_optional(&self.pool)
        .await?;

        if other.is_some() {
            return Err(AppError::EntityAlreadyExists);
        }

        sqlx::query("UPDATE entities SET name = $1, updated_at = NOW() WHERE id = $2")
            .bind(name)
            .bind(entity_id)
            .execute(&self.pool)
            .await?;

        self.get_entity_by_id(entity_id).await
    }

    /// Delete entity (removes user_entities links via CASCADE)
    pub async fn delete_entity(&self, entity_id: Uuid) -> AppResult<()> {
        let rows = sqlx::query("DELETE FROM entities WHERE id = $1")
            .bind(entity_id)
            .execute(&self.pool)
            .await?;

        if rows.rows_affected() == 0 {
            return Err(AppError::EntityNotFound);
        }

        Ok(())
    }

    /// List all roles with permissions (for admin UI)
    pub async fn list_roles(&self) -> AppResult<Vec<RoleListItem>> {
        use crate::models::Role;

        let roles: Vec<Role> = sqlx::query_as(
            "SELECT id, name, description, is_system, created_at, updated_at FROM roles ORDER BY name",
        )
        .fetch_all(&self.pool)
        .await?;

        let mut result = Vec::with_capacity(roles.len());
        for r in roles {
            let permissions: Vec<String> = sqlx::query_scalar(
                "SELECT p.name FROM permissions p INNER JOIN role_permissions rp ON rp.permission_id = p.id WHERE rp.role_id = $1 ORDER BY p.name",
            )
            .bind(r.id)
            .fetch_all(&self.pool)
            .await?;

            let group_count: i32 =
                sqlx::query_scalar("SELECT COUNT(*)::int FROM group_roles WHERE role_id = $1")
                    .bind(r.id)
                    .fetch_one(&self.pool)
                    .await?;

            result.push(RoleListItem {
                id: r.id,
                name: r.name,
                description: r.description,
                is_system: r.is_system,
                permissions,
                group_count,
            });
        }

        Ok(result)
    }

    /// List all permissions (for admin UI)
    pub async fn list_permissions(&self) -> AppResult<Vec<PermissionListItem>> {
        #[derive(sqlx::FromRow)]
        struct PermRow {
            id: Uuid,
            name: String,
            description: Option<String>,
        }
        let perms: Vec<PermRow> =
            sqlx::query_as("SELECT id, name, description FROM permissions ORDER BY name")
                .fetch_all(&self.pool)
                .await?;
        Ok(perms
            .into_iter()
            .map(|p| PermissionListItem {
                id: p.id,
                name: p.name,
                description: p.description,
            })
            .collect())
    }

    /// Create a new role
    pub async fn create_role(
        &self,
        name: &str,
        description: Option<&str>,
    ) -> AppResult<RoleListItem> {
        let name = name.trim();
        if name.is_empty() {
            return Err(AppError::Validation("Role name is required".into()));
        }
        let exists: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM roles WHERE name = $1")
            .bind(name)
            .fetch_optional(&self.pool)
            .await?;
        if exists.is_some() {
            return Err(AppError::RoleAlreadyExists);
        }
        let id = sqlx::query_scalar(
            "INSERT INTO roles (name, description, is_system) VALUES ($1, $2, false) RETURNING id",
        )
        .bind(name)
        .bind(description.map(|s| s.to_string()))
        .fetch_one(&self.pool)
        .await?;
        self.get_role_by_id(id).await
    }

    /// Get role by id
    pub async fn get_role_by_id(&self, role_id: Uuid) -> AppResult<RoleListItem> {
        let role: Option<(Uuid, String, Option<String>, bool)> =
            sqlx::query_as("SELECT id, name, description, is_system FROM roles WHERE id = $1")
                .bind(role_id)
                .fetch_optional(&self.pool)
                .await?;
        let (id, name, description, is_system) = role.ok_or(AppError::RoleNotFound)?;
        let permissions: Vec<String> = sqlx::query_scalar(
            "SELECT p.name FROM permissions p INNER JOIN role_permissions rp ON rp.permission_id = p.id WHERE rp.role_id = $1 ORDER BY p.name",
        )
        .bind(id)
        .fetch_all(&self.pool)
        .await?;
        let group_count: i32 =
            sqlx::query_scalar("SELECT COUNT(*)::int FROM group_roles WHERE role_id = $1")
                .bind(id)
                .fetch_one(&self.pool)
                .await?;
        Ok(RoleListItem {
            id,
            name,
            description,
            is_system,
            permissions,
            group_count,
        })
    }

    /// Update a role
    /// When allow_system_modification is true (e.g. caller is admin), system roles can be modified.
    pub async fn update_role(
        &self,
        role_id: Uuid,
        name: Option<&str>,
        description: Option<&str>,
        allow_system_modification: bool,
    ) -> AppResult<RoleListItem> {
        let current: Option<(String, bool)> =
            sqlx::query_as("SELECT name, is_system FROM roles WHERE id = $1")
                .bind(role_id)
                .fetch_optional(&self.pool)
                .await?;
        let (current_name, is_system) = current.ok_or(AppError::RoleNotFound)?;
        if is_system && !allow_system_modification {
            return Err(AppError::Validation("Cannot modify system roles".into()));
        }
        let name = name.map(|s| s.trim()).unwrap_or(&current_name);
        if name.is_empty() {
            return Err(AppError::Validation("Role name is required".into()));
        }
        if name != current_name {
            let exists: Option<(Uuid,)> =
                sqlx::query_as("SELECT id FROM roles WHERE name = $1 AND id != $2")
                    .bind(name)
                    .bind(role_id)
                    .fetch_optional(&self.pool)
                    .await?;
            if exists.is_some() {
                return Err(AppError::RoleAlreadyExists);
            }
        }
        sqlx::query(
            "UPDATE roles SET name = $1, description = $2, updated_at = NOW() WHERE id = $3",
        )
        .bind(name)
        .bind(description.map(|s| s.to_string()))
        .bind(role_id)
        .execute(&self.pool)
        .await?;
        self.get_role_by_id(role_id).await
    }

    /// Delete a role
    /// When allow_system_modification is true, system roles can be deleted.
    pub async fn delete_role(
        &self,
        role_id: Uuid,
        allow_system_modification: bool,
    ) -> AppResult<()> {
        let is_system: Option<bool> =
            sqlx::query_scalar("SELECT is_system FROM roles WHERE id = $1")
                .bind(role_id)
                .fetch_optional(&self.pool)
                .await?;
        match is_system {
            None => Err(AppError::RoleNotFound),
            Some(true) if !allow_system_modification => {
                Err(AppError::Validation("Cannot delete system roles".into()))
            }
            Some(_) => {
                sqlx::query("DELETE FROM roles WHERE id = $1")
                    .bind(role_id)
                    .execute(&self.pool)
                    .await?;
                Ok(())
            }
        }
    }

    /// Add permission to role
    /// When allow_system_modification is true, system role permissions can be modified.
    pub async fn add_role_permission(
        &self,
        role_id: Uuid,
        permission_name: &str,
        allow_system_modification: bool,
    ) -> AppResult<()> {
        let is_system: Option<bool> =
            sqlx::query_scalar("SELECT is_system FROM roles WHERE id = $1")
                .bind(role_id)
                .fetch_optional(&self.pool)
                .await?;
        if matches!(is_system, Some(true)) && !allow_system_modification {
            return Err(AppError::Validation(
                "Cannot modify system role permissions".into(),
            ));
        }
        let perm_id: Option<Uuid> =
            sqlx::query_scalar("SELECT id FROM permissions WHERE name = $1")
                .bind(permission_name)
                .fetch_optional(&self.pool)
                .await?;
        let perm_id = perm_id.ok_or(AppError::PermissionNotFound)?;
        sqlx::query(
            "INSERT INTO role_permissions (role_id, permission_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
        )
        .bind(role_id)
        .bind(perm_id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Remove permission from role
    /// When allow_system_modification is true, system role permissions can be modified.
    pub async fn remove_role_permission(
        &self,
        role_id: Uuid,
        permission_name: &str,
        allow_system_modification: bool,
    ) -> AppResult<()> {
        let is_system: Option<bool> =
            sqlx::query_scalar("SELECT is_system FROM roles WHERE id = $1")
                .bind(role_id)
                .fetch_optional(&self.pool)
                .await?;
        if matches!(is_system, Some(true)) && !allow_system_modification {
            return Err(AppError::Validation(
                "Cannot modify system role permissions".into(),
            ));
        }
        let perm_id: Option<Uuid> =
            sqlx::query_scalar("SELECT id FROM permissions WHERE name = $1")
                .bind(permission_name)
                .fetch_optional(&self.pool)
                .await?;
        let perm_id = perm_id.ok_or(AppError::PermissionNotFound)?;
        sqlx::query("DELETE FROM role_permissions WHERE role_id = $1 AND permission_id = $2")
            .bind(role_id)
            .bind(perm_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Get entity by id
    pub async fn get_entity_by_id(&self, entity_id: Uuid) -> AppResult<Entity> {
        sqlx::query_as("SELECT * FROM entities WHERE id = $1")
            .bind(entity_id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or(AppError::EntityNotFound)
    }

    /// List users in an entity
    pub async fn list_entity_users(&self, entity_id: Uuid) -> AppResult<Vec<UserListItem>> {
        let users: Vec<(Uuid,)> =
            sqlx::query_as("SELECT user_id FROM user_entities WHERE entity_id = $1")
                .bind(entity_id)
                .fetch_all(&self.pool)
                .await?;

        let mut result = Vec::new();
        for (user_id,) in users {
            let up = self.get_user_with_permissions(user_id).await?;
            let group_names: Vec<String> = sqlx::query_scalar(
                "SELECT g.name FROM groups g INNER JOIN user_groups ug ON ug.group_id = g.id WHERE ug.user_id = $1 ORDER BY g.name",
            )
            .bind(user_id)
            .fetch_all(&self.pool)
            .await?;
            let display_name = up.display_name();
            result.push(UserListItem {
                id: up.id,
                firstname: up.firstname,
                name: up.name,
                email: up.email,
                handle: up.handle,
                display_name,
                is_active: up.is_active,
                roles: up.roles,
                entity_names: up.entity_names,
                group_names,
                created_at: up.created_at,
            });
        }

        result.sort_by(|a, b| a.handle.cmp(&b.handle));
        Ok(result)
    }

    // ---- Groups ----

    /// List all groups with user count (for admin)
    pub async fn list_groups(&self) -> AppResult<Vec<GroupListItem>> {
        #[derive(sqlx::FromRow)]
        struct GroupListRow {
            id: Uuid,
            parent_id: Option<Uuid>,
            name: String,
            description: Option<String>,
            is_system: bool,
            created_at: chrono::DateTime<chrono::Utc>,
            parent_name: Option<String>,
            child_count: i32,
        }

        let groups: Vec<GroupListRow> = sqlx::query_as(
            r#"
            SELECT
                g.id,
                g.parent_id,
                g.name,
                g.description,
                g.is_system,
                g.created_at,
                p.name AS parent_name,
                COALESCE(
                    (SELECT COUNT(*)::int FROM groups c WHERE c.parent_id = g.id),
                    0
                ) AS child_count
            FROM groups g
            LEFT JOIN groups p ON p.id = g.parent_id
            ORDER BY g.name
            "#,
        )
        .fetch_all(&self.pool)
        .await?;

        let mut result = Vec::with_capacity(groups.len());
        for g in groups {
            let user_count: i64 =
                sqlx::query_scalar("SELECT COUNT(*) FROM user_groups WHERE group_id = $1")
                    .bind(g.id)
                    .fetch_one(&self.pool)
                    .await?;

            let roles: Vec<String> = sqlx::query_scalar(
                r#"
                SELECT r.name FROM roles r
                INNER JOIN group_roles gr ON gr.role_id = r.id
                WHERE gr.group_id = $1
                ORDER BY r.name
                "#,
            )
            .bind(g.id)
            .fetch_all(&self.pool)
            .await?;

            result.push(GroupListItem {
                id: g.id,
                parent_id: g.parent_id,
                parent_name: g.parent_name,
                name: g.name,
                description: g.description,
                is_system: g.is_system,
                roles,
                user_count: user_count as i32,
                child_count: g.child_count,
                created_at: g.created_at,
            });
        }

        Ok(result)
    }

    /// Single group row for admin detail responses (same shape as list).
    pub async fn get_group_list_item(&self, group_id: Uuid) -> AppResult<GroupListItem> {
        #[derive(sqlx::FromRow)]
        struct GroupListRow {
            id: Uuid,
            parent_id: Option<Uuid>,
            name: String,
            description: Option<String>,
            is_system: bool,
            created_at: chrono::DateTime<chrono::Utc>,
            parent_name: Option<String>,
            child_count: i32,
        }

        let g: GroupListRow = sqlx::query_as(
            r#"
            SELECT
                g.id,
                g.parent_id,
                g.name,
                g.description,
                g.is_system,
                g.created_at,
                p.name AS parent_name,
                COALESCE(
                    (SELECT COUNT(*)::int FROM groups c WHERE c.parent_id = g.id),
                    0
                ) AS child_count
            FROM groups g
            LEFT JOIN groups p ON p.id = g.parent_id
            WHERE g.id = $1
            "#,
        )
        .bind(group_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or(AppError::GroupNotFound)?;

        let user_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM user_groups WHERE group_id = $1")
                .bind(g.id)
                .fetch_one(&self.pool)
                .await?;

        let roles: Vec<String> = sqlx::query_scalar(
            r#"
            SELECT r.name FROM roles r
            INNER JOIN group_roles gr ON gr.role_id = r.id
            WHERE gr.group_id = $1
            ORDER BY r.name
            "#,
        )
        .bind(g.id)
        .fetch_all(&self.pool)
        .await?;

        Ok(GroupListItem {
            id: g.id,
            parent_id: g.parent_id,
            parent_name: g.parent_name,
            name: g.name,
            description: g.description,
            is_system: g.is_system,
            roles,
            user_count: user_count as i32,
            child_count: g.child_count,
            created_at: g.created_at,
        })
    }

    /// True if `node` is a strict descendant of `ancestor_id` (walk up from `node` until root; if we see `ancestor_id`, it is).
    async fn group_is_under_ancestor(&self, mut node: Uuid, ancestor_id: Uuid) -> AppResult<bool> {
        for _ in 0..1000 {
            let parent: Option<Uuid> =
                sqlx::query_scalar("SELECT parent_id FROM groups WHERE id = $1")
                    .bind(node)
                    .fetch_one(&self.pool)
                    .await?;
            let Some(p) = parent else {
                return Ok(false);
            };
            if p == ancestor_id {
                return Ok(true);
            }
            node = p;
        }
        Err(AppError::Validation("Group hierarchy too deep".into()))
    }

    async fn group_name_taken_under_parent(
        &self,
        name: &str,
        parent_id: Option<Uuid>,
        exclude_group_id: Option<Uuid>,
    ) -> AppResult<bool> {
        let dup: Option<Uuid> = sqlx::query_scalar(
            r#"
            SELECT id FROM groups
            WHERE LOWER(name) = LOWER($1)
              AND (parent_id IS NOT DISTINCT FROM $2)
              AND ($3::uuid IS NULL OR id <> $3)
            "#,
        )
        .bind(name)
        .bind(parent_id)
        .bind(exclude_group_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(dup.is_some())
    }

    /// Create group (optional `parent_id` = subgroup)
    pub async fn create_group(
        &self,
        name: &str,
        description: Option<&str>,
        parent_id: Option<Uuid>,
    ) -> AppResult<Group> {
        let name = name.trim();
        if name.is_empty() {
            return Err(AppError::Validation("Group name cannot be empty".into()));
        }

        if let Some(pid) = parent_id {
            let _ = self.get_group_by_id(pid).await?;
        }

        if self
            .group_name_taken_under_parent(name, parent_id, None)
            .await?
        {
            return Err(AppError::GroupAlreadyExists);
        }

        let desc: Option<&str> = description.map(|s| s.trim()).filter(|s| !s.is_empty());
        let group: Group = sqlx::query_as(
            "INSERT INTO groups (name, description, parent_id) VALUES ($1, $2, $3) RETURNING *",
        )
        .bind(name)
        .bind(desc)
        .bind(parent_id)
        .fetch_one(&self.pool)
        .await?;

        Ok(group)
    }

    /// Update group. `parent_id_update`: `None` = leave parent unchanged; `Some(None)` = root; `Some(Some(id))` = new parent.
    pub async fn update_group(
        &self,
        group_id: Uuid,
        name: &str,
        description: Option<&str>,
        parent_id_update: Option<Option<Uuid>>,
    ) -> AppResult<Group> {
        let name = name.trim();
        if name.is_empty() {
            return Err(AppError::Validation("Group name cannot be empty".into()));
        }

        let existing = self.get_group_by_id(group_id).await?;
        if existing.is_system {
            return Err(AppError::Validation(
                "Cannot rename or change system groups".into(),
            ));
        }

        let new_parent_id = match parent_id_update {
            None => existing.parent_id,
            Some(p) => p,
        };

        if let Some(pid) = new_parent_id {
            let _ = self.get_group_by_id(pid).await?;
            if pid == group_id {
                return Err(AppError::Validation(
                    "Group cannot be its own parent".into(),
                ));
            }
            if self.group_is_under_ancestor(pid, group_id).await? {
                return Err(AppError::Validation(
                    "Cannot set parent to a subgroup of this group".into(),
                ));
            }
        }

        if self
            .group_name_taken_under_parent(name, new_parent_id, Some(group_id))
            .await?
        {
            return Err(AppError::GroupAlreadyExists);
        }

        let desc: Option<&str> = description.map(|s| s.trim()).filter(|s| !s.is_empty());
        sqlx::query(
            "UPDATE groups SET name = $1, description = $2, parent_id = $3, updated_at = NOW() WHERE id = $4",
        )
        .bind(name)
        .bind(desc)
        .bind(new_parent_id)
        .bind(group_id)
        .execute(&self.pool)
        .await?;

        self.get_group_by_id(group_id).await
    }

    /// Delete group
    pub async fn delete_group(&self, group_id: Uuid) -> AppResult<()> {
        let g = self.get_group_by_id(group_id).await?;
        if g.is_system {
            return Err(AppError::Validation("Cannot delete system groups".into()));
        }

        let child_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM groups WHERE parent_id = $1")
                .bind(group_id)
                .fetch_one(&self.pool)
                .await?;

        if child_count > 0 {
            return Err(AppError::Validation(
                "Cannot delete a group that has subgroups; delete or move them first.".into(),
            ));
        }

        // activities.group_id is ON DELETE RESTRICT: attendance records must not vanish with
        // the group. Say so instead of surfacing the FK violation as a 500.
        let activity_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM activities WHERE group_id = $1")
                .bind(group_id)
                .fetch_one(&self.pool)
                .await?;
        if activity_count > 0 {
            return Err(AppError::Conflict(
                "Gruppe wird von Aktivitäten verwendet und kann nicht gelöscht werden.".into(),
            ));
        }

        let rows = sqlx::query("DELETE FROM groups WHERE id = $1")
            .bind(group_id)
            .execute(&self.pool)
            .await?;

        if rows.rows_affected() == 0 {
            return Err(AppError::GroupNotFound);
        }

        Ok(())
    }

    /// Get group by id
    pub async fn get_group_by_id(&self, group_id: Uuid) -> AppResult<Group> {
        sqlx::query_as("SELECT * FROM groups WHERE id = $1")
            .bind(group_id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or(AppError::GroupNotFound)
    }

    /// Add user to group
    pub async fn add_user_to_group(&self, user_id: Uuid, group_id: Uuid) -> AppResult<()> {
        sqlx::query(
            "INSERT INTO user_groups (user_id, group_id) VALUES ($1, $2) ON CONFLICT (user_id, group_id) DO NOTHING",
        )
        .bind(user_id)
        .bind(group_id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Whether `user_id` is the only member of `Administratoren`.
    pub async fn is_last_administrator(&self, user_id: Uuid) -> AppResult<bool> {
        let last = sqlx::query_scalar(
            r#"
            SELECT EXISTS (
                SELECT 1 FROM user_groups ug
                INNER JOIN groups g ON g.id = ug.group_id
                WHERE ug.user_id = $1 AND g.is_system AND g.name = $2
                  AND (SELECT COUNT(*) FROM user_groups x WHERE x.group_id = g.id) = 1
            )
            "#,
        )
        .bind(user_id)
        .bind(ADMINISTRATORS_GROUP_NAME)
        .fetch_one(&self.pool)
        .await?;
        Ok(last)
    }

    /// Whether the account is an erased placeholder (migration 023).
    pub async fn user_is_erased(&self, user_id: Uuid) -> AppResult<bool> {
        let erased = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM users WHERE id = $1 AND deleted_at IS NOT NULL)",
        )
        .bind(user_id)
        .fetch_one(&self.pool)
        .await?;
        Ok(erased)
    }

    /// Permissions a group confers on its members through its roles.
    pub async fn group_permission_names(&self, group_id: Uuid) -> AppResult<Vec<String>> {
        let names = sqlx::query_scalar(
            r#"
            SELECT DISTINCT p.name
            FROM permissions p
            INNER JOIN role_permissions rp ON rp.permission_id = p.id
            INNER JOIN group_roles gr ON gr.role_id = rp.role_id
            WHERE gr.group_id = $1
            ORDER BY p.name
            "#,
        )
        .bind(group_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(names)
    }

    /// Permissions of a role, by role name. Empty for an unknown role.
    pub async fn role_permission_names(&self, role_name: &str) -> AppResult<Vec<String>> {
        let names = sqlx::query_scalar(
            r#"
            SELECT DISTINCT p.name
            FROM permissions p
            INNER JOIN role_permissions rp ON rp.permission_id = p.id
            INNER JOIN roles r ON r.id = rp.role_id
            WHERE r.name = $1
            ORDER BY p.name
            "#,
        )
        .bind(role_name)
        .fetch_all(&self.pool)
        .await?;
        Ok(names)
    }

    /// Permissions a user holds through their groups.
    pub async fn user_permission_names(&self, user_id: Uuid) -> AppResult<Vec<String>> {
        let names = sqlx::query_scalar(
            r#"
            SELECT DISTINCT p.name
            FROM permissions p
            INNER JOIN role_permissions rp ON rp.permission_id = p.id
            INNER JOIN group_roles gr ON gr.role_id = rp.role_id
            INNER JOIN user_groups ug ON ug.group_id = gr.group_id
            WHERE ug.user_id = $1
            ORDER BY p.name
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(names)
    }

    /// Remove user from group. Refuses to remove the last member of `Administratoren`:
    /// admin has no implicit bypass, so an empty group would lock everyone out.
    pub async fn remove_user_from_group(&self, user_id: Uuid, group_id: Uuid) -> AppResult<()> {
        let is_last_admin: bool = sqlx::query_scalar(
            r#"
            SELECT EXISTS (
                SELECT 1 FROM groups g
                INNER JOIN user_groups ug ON ug.group_id = g.id
                WHERE g.id = $2 AND g.is_system AND g.name = $3 AND ug.user_id = $1
            ) AND (SELECT COUNT(*) FROM user_groups WHERE group_id = $2) = 1
            "#,
        )
        .bind(user_id)
        .bind(group_id)
        .bind(ADMINISTRATORS_GROUP_NAME)
        .fetch_one(&self.pool)
        .await?;
        if is_last_admin {
            return Err(AppError::Validation(
                "Cannot remove the last member of the Administratoren group".into(),
            ));
        }

        sqlx::query("DELETE FROM user_groups WHERE user_id = $1 AND group_id = $2")
            .bind(user_id)
            .bind(group_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// List users in a group
    pub async fn list_group_users(&self, group_id: Uuid) -> AppResult<Vec<UserListItem>> {
        let _ = self.get_group_by_id(group_id).await?;

        let users: Vec<(Uuid,)> =
            sqlx::query_as("SELECT user_id FROM user_groups WHERE group_id = $1")
                .bind(group_id)
                .fetch_all(&self.pool)
                .await?;

        let mut result = Vec::new();
        for (user_id,) in users {
            let up = self.get_user_with_permissions(user_id).await?;
            let group_names: Vec<String> = sqlx::query_scalar(
                "SELECT g.name FROM groups g INNER JOIN user_groups ug ON ug.group_id = g.id WHERE ug.user_id = $1 ORDER BY g.name",
            )
            .bind(user_id)
            .fetch_all(&self.pool)
            .await?;
            let display_name = up.display_name();
            result.push(UserListItem {
                id: up.id,
                firstname: up.firstname,
                name: up.name,
                email: up.email,
                handle: up.handle,
                display_name,
                is_active: up.is_active,
                roles: up.roles,
                entity_names: up.entity_names,
                group_names,
                created_at: up.created_at,
            });
        }

        result.sort_by(|a, b| a.handle.cmp(&b.handle));
        Ok(result)
    }

    // Token generation
    pub fn generate_magic_link_token(&self) -> String {
        Uuid::new_v4().to_string()
    }

    pub fn generate_code(&self) -> String {
        let code: u32 = rand::thread_rng().gen_range(100000..1000000);
        code.to_string()
    }

    pub(crate) fn hash_token(&self, token: &str) -> AppResult<String> {
        let salt = SaltString::generate(&mut OsRng);
        let argon2 = Argon2::default();
        argon2
            .hash_password(token.as_bytes(), &salt)
            .map(|hash| hash.to_string())
            .map_err(|e| AppError::Internal(format!("Failed to hash token: {e}")))
    }

    pub(crate) fn hash_token_lookup(&self, token: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(token.as_bytes());
        format!("{:x}", hasher.finalize())
    }

    pub(crate) fn verify_token_hash(&self, token: &str, hash: &str) -> bool {
        let parsed_hash = match PasswordHash::new(hash) {
            Ok(h) => h,
            Err(_) => return false,
        };
        Argon2::default()
            .verify_password(token.as_bytes(), &parsed_hash)
            .is_ok()
    }

    pub async fn create_auth_tokens(&self, user_id: Uuid) -> AppResult<(String, String)> {
        let magic_link_token = self.generate_magic_link_token();
        let code = self.generate_code();

        let magic_link_hash = self.hash_token(&magic_link_token)?;
        let code_hash = self.hash_token(&code)?;
        let magic_link_lookup = self.hash_token_lookup(&magic_link_token);
        let code_lookup = self.hash_token_lookup(&code);

        let expires_at = Utc::now() + Duration::minutes(15);

        // Earlier unused tokens stay valid: invalidating them would let anyone who knows an
        // address lock its owner out by requesting links. The per-address email throttle caps
        // the pending codes at three, and a successful login revokes all of them.
        // Store magic link token
        sqlx::query(
            r#"
            INSERT INTO auth_tokens (user_id, token_hash, token_lookup, token_type, expires_at)
            VALUES ($1, $2, $3, 'magic_link', $4)
            "#,
        )
        .bind(user_id)
        .bind(&magic_link_hash)
        .bind(&magic_link_lookup)
        .bind(expires_at)
        .execute(&self.pool)
        .await?;

        // Store code token
        sqlx::query(
            r#"
            INSERT INTO auth_tokens (user_id, token_hash, token_lookup, token_type, expires_at)
            VALUES ($1, $2, $3, 'code', $4)
            "#,
        )
        .bind(user_id)
        .bind(&code_hash)
        .bind(&code_lookup)
        .bind(expires_at)
        .execute(&self.pool)
        .await?;

        Ok((magic_link_token, code))
    }

    pub fn generate_refresh_token(&self) -> String {
        format!(
            "{}{}",
            Uuid::new_v4().as_simple(),
            Uuid::new_v4().as_simple()
        )
    }

    fn hash_refresh_token(&self, token: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(token.as_bytes());
        format!("{:x}", hasher.finalize())
    }

    pub async fn create_refresh_token(&self, user_id: Uuid) -> AppResult<String> {
        let token = self.generate_refresh_token();
        let hash = self.hash_refresh_token(&token);
        let expires_at = Utc::now() + Duration::days(self.config.refresh_token_expiry_days);

        sqlx::query(
            r#"
            INSERT INTO refresh_tokens (user_id, token_hash, expires_at)
            VALUES ($1, $2, $3)
            "#,
        )
        .bind(user_id)
        .bind(hash)
        .bind(expires_at)
        .execute(&self.pool)
        .await?;

        Ok(token)
    }

    pub async fn rotate_refresh_token(&self, token: &str) -> AppResult<(User, String)> {
        let token_hash = self.hash_refresh_token(token);

        let mut tx = self.pool.begin().await?;
        let refresh_row: Option<RefreshToken> = sqlx::query_as(
            r#"
            SELECT * FROM refresh_tokens
            WHERE token_hash = $1
              AND expires_at > NOW()
              AND revoked_at IS NULL
            FOR UPDATE
            "#,
        )
        .bind(&token_hash)
        .fetch_optional(&mut *tx)
        .await?;

        let refresh_row = refresh_row.ok_or(AppError::InvalidToken)?;

        if let Some(used_at) = refresh_row.used_at {
            // A rotated token shown again means a copy exists. Seconds apart it is two tabs
            // racing; later it is theft, so every session of the user ends.
            if Utc::now() - used_at > Duration::seconds(10) {
                sqlx::query(
                    "UPDATE refresh_tokens SET revoked_at = NOW() WHERE user_id = $1 AND revoked_at IS NULL",
                )
                .bind(refresh_row.user_id)
                .execute(&mut *tx)
                .await?;
                tx.commit().await?;
            }
            return Err(AppError::InvalidToken);
        }

        sqlx::query("UPDATE refresh_tokens SET used_at = NOW() WHERE id = $1")
            .bind(refresh_row.id)
            .execute(&mut *tx)
            .await?;

        let next_token = self.generate_refresh_token();
        let next_hash = self.hash_refresh_token(&next_token);
        let next_expires_at = Utc::now() + Duration::days(self.config.refresh_token_expiry_days);
        sqlx::query(
            r#"
            INSERT INTO refresh_tokens (user_id, token_hash, expires_at)
            VALUES ($1, $2, $3)
            "#,
        )
        .bind(refresh_row.user_id)
        .bind(next_hash)
        .bind(next_expires_at)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;

        let user = self.get_user_by_id(refresh_row.user_id).await?;
        Ok((user, next_token))
    }

    pub async fn revoke_refresh_tokens_for_user(&self, user_id: Uuid) -> AppResult<()> {
        sqlx::query(
            "UPDATE refresh_tokens SET revoked_at = NOW() WHERE user_id = $1 AND revoked_at IS NULL",
        )
        .bind(user_id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Denylists the given access token so it stops working immediately
    /// (instead of remaining valid until `exp`). Tokens issued before the
    /// `jti` claim existed cannot be denylisted and are skipped.
    pub async fn revoke_jwt(&self, claims: &Claims) -> AppResult<()> {
        let Some(jti) = claims.jti else {
            return Ok(());
        };
        let expires_at =
            chrono::DateTime::<Utc>::from_timestamp(claims.exp, 0).unwrap_or_else(Utc::now);

        // Opportunistic cleanup: rows for already-expired tokens are dead weight.
        sqlx::query("DELETE FROM revoked_jwts WHERE expires_at < NOW()")
            .execute(&self.pool)
            .await?;

        sqlx::query(
            r#"
            INSERT INTO revoked_jwts (jti, user_id, expires_at)
            VALUES ($1, $2, $3)
            ON CONFLICT (jti) DO NOTHING
            "#,
        )
        .bind(jti)
        .bind(claims.sub)
        .bind(expires_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// True when this token was denylisted via logout. Legacy tokens without
    /// a jti can never be on the denylist.
    pub async fn is_jwt_revoked(&self, claims: &Claims) -> AppResult<bool> {
        let Some(jti) = claims.jti else {
            return Ok(false);
        };
        let revoked: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM revoked_jwts WHERE jti = $1)")
                .bind(jti)
                .fetch_one(&self.pool)
                .await?;
        Ok(revoked)
    }

    pub async fn verify_magic_link(&self, token: &str) -> AppResult<User> {
        self.verify_auth_token(token, "magic_link").await
    }

    /// Max magic-link emails per address within `THROTTLE_WINDOW_MINUTES` (anti email-bombing).
    const MAX_LOGIN_EMAILS_PER_WINDOW: i32 = 3;
    /// Failed code verifications per address before lockout. Codes expire after
    /// 15 minutes, so this caps guesses at ~5 per code lifetime (~5 in 900,000).
    const MAX_VERIFY_FAILURES: i32 = 5;
    const THROTTLE_WINDOW_MINUTES: i32 = 15;

    /// Counts a login email request for this address (whether or not an account
    /// exists, so the 429 leaks nothing). Returns false when over the limit.
    pub async fn allow_login_email(&self, email: &str) -> AppResult<bool> {
        let key = crate::validation::normalize_email(email);

        // Opportunistic cleanup keeps the table from accumulating scanned addresses.
        sqlx::query("DELETE FROM auth_rate_limits WHERE updated_at < NOW() - INTERVAL '2 days'")
            .execute(&self.pool)
            .await?;

        let sent: i32 = sqlx::query_scalar(
            r#"
            INSERT INTO auth_rate_limits (email_lower, login_emails_sent, login_window_started_at)
            VALUES ($1, 1, NOW())
            ON CONFLICT (email_lower) DO UPDATE SET
                login_emails_sent = CASE
                    WHEN auth_rate_limits.login_window_started_at IS NULL
                      OR auth_rate_limits.login_window_started_at < NOW() - ($2 * INTERVAL '1 minute')
                    THEN 1
                    ELSE auth_rate_limits.login_emails_sent + 1
                END,
                login_window_started_at = CASE
                    WHEN auth_rate_limits.login_window_started_at IS NULL
                      OR auth_rate_limits.login_window_started_at < NOW() - ($2 * INTERVAL '1 minute')
                    THEN NOW()
                    ELSE auth_rate_limits.login_window_started_at
                END,
                updated_at = NOW()
            RETURNING login_emails_sent
            "#,
        )
        .bind(&key)
        .bind(Self::THROTTLE_WINDOW_MINUTES)
        .fetch_one(&self.pool)
        .await?;

        Ok(sent <= Self::MAX_LOGIN_EMAILS_PER_WINDOW)
    }

    async fn is_verify_locked(&self, email_key: &str) -> AppResult<bool> {
        let locked: Option<bool> = sqlx::query_scalar(
            "SELECT COALESCE(verify_locked_until > NOW(), FALSE) FROM auth_rate_limits WHERE email_lower = $1",
        )
        .bind(email_key)
        .fetch_optional(&self.pool)
        .await?;
        Ok(locked.unwrap_or(false))
    }

    async fn record_verify_failure(&self, email_key: &str) -> AppResult<()> {
        sqlx::query(
            r#"
            INSERT INTO auth_rate_limits (email_lower, failed_verify_attempts, first_failed_at)
            VALUES ($1, 1, NOW())
            ON CONFLICT (email_lower) DO UPDATE SET
                failed_verify_attempts = CASE
                    WHEN auth_rate_limits.first_failed_at IS NULL
                      OR auth_rate_limits.first_failed_at < NOW() - ($2 * INTERVAL '1 minute')
                    THEN 1
                    ELSE auth_rate_limits.failed_verify_attempts + 1
                END,
                first_failed_at = CASE
                    WHEN auth_rate_limits.first_failed_at IS NULL
                      OR auth_rate_limits.first_failed_at < NOW() - ($2 * INTERVAL '1 minute')
                    THEN NOW()
                    ELSE auth_rate_limits.first_failed_at
                END,
                verify_locked_until = CASE
                    WHEN (CASE
                        WHEN auth_rate_limits.first_failed_at IS NULL
                          OR auth_rate_limits.first_failed_at < NOW() - ($2 * INTERVAL '1 minute')
                        THEN 1
                        ELSE auth_rate_limits.failed_verify_attempts + 1
                    END) >= $3
                    THEN NOW() + ($2 * INTERVAL '1 minute')
                    ELSE auth_rate_limits.verify_locked_until
                END,
                updated_at = NOW()
            "#,
        )
        .bind(email_key)
        .bind(Self::THROTTLE_WINDOW_MINUTES)
        .bind(Self::MAX_VERIFY_FAILURES)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn clear_verify_failures(&self, email_key: &str) -> AppResult<()> {
        sqlx::query(
            r#"
            UPDATE auth_rate_limits
            SET failed_verify_attempts = 0, first_failed_at = NULL,
                verify_locked_until = NULL, updated_at = NOW()
            WHERE email_lower = $1
            "#,
        )
        .bind(email_key)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Burns roughly the same CPU as a real code comparison so the unknown-email
    /// path is not distinguishable from a wrong-code path by response time.
    fn dummy_code_verification(&self) {
        static DUMMY_HASH: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
        let hash = DUMMY_HASH.get_or_init(|| {
            let salt = SaltString::generate(&mut OsRng);
            Argon2::default()
                .hash_password(b"000000", &salt)
                .map(|h| h.to_string())
                .ok()
        });
        if let Some(hash) = hash {
            let _ = self.verify_token_hash("999999", hash);
        }
    }

    pub async fn verify_code(&self, email: &str, code: &str) -> AppResult<User> {
        let email_key = crate::validation::normalize_email(email);

        // Per-email lockout (counts for unknown addresses too, so the 429
        // response does not reveal whether an account exists).
        if self.is_verify_locked(&email_key).await? {
            return Err(AppError::TooManyRequests);
        }

        // Unknown email and deactivated accounts return the same error as a
        // wrong code; a dummy hash verification keeps the timing comparable.
        let user = match self.get_user_by_email(email).await {
            Ok(user) if user.is_active => user,
            Ok(_) | Err(AppError::UserNotFound) => {
                self.dummy_code_verification();
                self.record_verify_failure(&email_key).await?;
                return Err(AppError::InvalidCredentials);
            }
            Err(e) => return Err(e),
        };

        let code_lookup = self.hash_token_lookup(code);
        let auth_token: Option<AuthToken> = sqlx::query_as(
            r#"
            SELECT * FROM auth_tokens
            WHERE user_id = $1
              AND token_lookup = $2
              AND token_type = 'code'
              AND expires_at > NOW()
              AND used_at IS NULL
            "#,
        )
        .bind(user.id)
        .bind(&code_lookup)
        .fetch_optional(&self.pool)
        .await?;

        if let Some(auth_token) = auth_token {
            if self.verify_token_hash(code, &auth_token.token_hash) {
                sqlx::query("UPDATE auth_tokens SET used_at = NOW() WHERE id = $1")
                    .bind(auth_token.id)
                    .execute(&self.pool)
                    .await?;

                self.revoke_pending_login_tokens(user.id).await?;

                self.clear_verify_failures(&email_key).await?;
                return Ok(user);
            }
        }

        let has_active_code: bool = sqlx::query_scalar(
            r#"
            SELECT EXISTS(
                SELECT 1 FROM auth_tokens
                WHERE user_id = $1
                  AND token_type = 'code'
                  AND expires_at > NOW()
                  AND used_at IS NULL
            )
            "#,
        )
        .bind(user.id)
        .fetch_one(&self.pool)
        .await?;

        if !has_active_code {
            self.dummy_code_verification();
        }
        self.record_verify_failure(&email_key).await?;
        Err(AppError::InvalidCredentials)
    }

    async fn revoke_pending_login_tokens(&self, user_id: Uuid) -> AppResult<()> {
        sqlx::query(
            r#"
            UPDATE auth_tokens SET used_at = NOW()
            WHERE user_id = $1 AND token_type IN ('magic_link', 'code') AND used_at IS NULL
            "#,
        )
        .bind(user_id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn verify_auth_token(&self, token: &str, token_type: &str) -> AppResult<User> {
        let lookup = self.hash_token_lookup(token);
        let auth_token: Option<AuthToken> = sqlx::query_as(
            r#"
            SELECT * FROM auth_tokens
            WHERE token_lookup = $1
              AND token_type = $2
              AND expires_at > NOW()
              AND used_at IS NULL
            "#,
        )
        .bind(&lookup)
        .bind(token_type)
        .fetch_optional(&self.pool)
        .await?;

        let Some(auth_token) = auth_token else {
            return Err(AppError::InvalidToken);
        };

        if !self.verify_token_hash(token, &auth_token.token_hash) {
            return Err(AppError::InvalidToken);
        }

        // Atomic redemption: of two concurrent requests only one flips `used_at`.
        let redeemed =
            sqlx::query("UPDATE auth_tokens SET used_at = NOW() WHERE id = $1 AND used_at IS NULL")
                .bind(auth_token.id)
                .execute(&self.pool)
                .await?;
        if redeemed.rows_affected() != 1 {
            return Err(AppError::InvalidToken);
        }

        self.revoke_pending_login_tokens(auth_token.user_id).await?;

        self.get_user_by_id(auth_token.user_id).await
    }

    pub async fn get_overview_calendar_preferences(
        &self,
        user_id: Uuid,
    ) -> AppResult<crate::services::user_preferences::UserOverviewCalendarPreferences> {
        crate::services::user_preferences::get_user_preferences(&self.pool, user_id).await
    }

    pub async fn update_overview_calendar_preferences(
        &self,
        user_id: Uuid,
        update: &crate::services::user_preferences::UserOverviewCalendarPreferences,
    ) -> AppResult<crate::services::user_preferences::UserOverviewCalendarPreferences> {
        crate::services::user_preferences::update_user_overview_calendar_preferences(
            &self.pool, user_id, update,
        )
        .await
    }

    pub async fn patch_user_preferences(
        &self,
        user_id: Uuid,
        patch: &crate::services::user_preferences::PatchUserPreferencesRequest,
    ) -> AppResult<crate::services::user_preferences::UserOverviewCalendarPreferences> {
        crate::services::user_preferences::patch_user_preferences(&self.pool, user_id, patch).await
    }

    /// Update own email only (`self:update`). Validates shape; maps unique violations to validation errors.
    /// Max email-change requests per user within an hour.
    const MAX_EMAIL_CHANGES_PER_HOUR: i64 = 3;

    /// Starts an email change. Nothing changes on the account until `confirm_email_change`
    /// is given the returned token, which is mailed to the *new* address. Returns the
    /// normalized address and the plaintext token.
    pub async fn request_email_change(
        &self,
        user_id: Uuid,
        email: &str,
    ) -> AppResult<(String, String)> {
        let new_email = crate::validation::normalize_email(email);
        if !crate::validation::is_valid_email(&new_email) {
            return Err(AppError::Validation(
                "Ungueltige E-Mail-Adresse.".to_string(),
            ));
        }
        let taken: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM users WHERE LOWER(email) = $1 AND id <> $2)",
        )
        .bind(&new_email)
        .bind(user_id)
        .fetch_one(&self.pool)
        .await?;
        if taken {
            return Err(AppError::Validation(
                "Diese E-Mail-Adresse wird bereits verwendet.".to_string(),
            ));
        }
        let recent: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM email_change_requests WHERE user_id = $1 AND created_at > NOW() - INTERVAL '1 hour'",
        )
        .bind(user_id)
        .fetch_one(&self.pool)
        .await?;
        if recent >= Self::MAX_EMAIL_CHANGES_PER_HOUR {
            return Err(AppError::TooManyRequests);
        }

        let token = format!(
            "{}{}",
            Uuid::new_v4().as_simple(),
            Uuid::new_v4().as_simple()
        );
        let mut tx = self.pool.begin().await?;
        // One pending change at a time: a new request replaces the earlier link.
        sqlx::query("UPDATE email_change_requests SET used_at = NOW() WHERE user_id = $1 AND used_at IS NULL")
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            r#"
            INSERT INTO email_change_requests (user_id, new_email, token_lookup, expires_at)
            VALUES ($1, $2, $3, NOW() + INTERVAL '24 hours')
            "#,
        )
        .bind(user_id)
        .bind(&new_email)
        .bind(self.hash_token_lookup(&token))
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok((new_email, token))
    }

    /// Applies a pending email change. Returns the user (with the new address) and the address
    /// that was replaced. All refresh tokens of the user are revoked.
    pub async fn confirm_email_change(&self, token: &str) -> AppResult<(User, Option<String>)> {
        let lookup = self.hash_token_lookup(token.trim());
        let mut tx = self.pool.begin().await?;
        let row: Option<(Uuid, Uuid, String)> = sqlx::query_as(
            r#"
            SELECT id, user_id, new_email FROM email_change_requests
            WHERE token_lookup = $1 AND used_at IS NULL AND expires_at > NOW()
            FOR UPDATE
            "#,
        )
        .bind(&lookup)
        .fetch_optional(&mut *tx)
        .await?;
        let (request_id, user_id, new_email) = row.ok_or(AppError::InvalidToken)?;

        let old_email: Option<String> =
            sqlx::query_scalar("SELECT email FROM users WHERE id = $1 AND deleted_at IS NULL")
                .bind(user_id)
                .fetch_optional(&mut *tx)
                .await?
                .ok_or(AppError::InvalidToken)?;

        sqlx::query("UPDATE email_change_requests SET used_at = NOW() WHERE id = $1")
            .bind(request_id)
            .execute(&mut *tx)
            .await?;
        let updated = sqlx::query("UPDATE users SET email = $1, updated_at = NOW() WHERE id = $2")
            .bind(&new_email)
            .bind(user_id)
            .execute(&mut *tx)
            .await;
        if let Err(sqlx::Error::Database(db)) = &updated {
            if db.code().as_deref() == Some("23505") {
                return Err(AppError::Validation(
                    "Diese E-Mail-Adresse wird bereits verwendet.".to_string(),
                ));
            }
        }
        updated?;
        // Whoever held a session under the old address must sign in again.
        sqlx::query(
            "UPDATE refresh_tokens SET revoked_at = NOW() WHERE user_id = $1 AND revoked_at IS NULL",
        )
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE auth_tokens SET used_at = NOW() WHERE user_id = $1 AND used_at IS NULL",
        )
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;

        let user = self.get_user_by_id(user_id).await?;
        Ok((user, old_email))
    }

    pub async fn user_has_avatar(&self, user_id: Uuid) -> AppResult<bool> {
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM user_profile_avatars WHERE user_id = $1)",
        )
        .bind(user_id)
        .fetch_one(&self.pool)
        .await?;
        Ok(exists)
    }

    pub async fn get_avatar(&self, user_id: Uuid) -> AppResult<Option<UserAvatar>> {
        #[derive(sqlx::FromRow)]
        struct Row {
            content_type: String,
            bytes: Vec<u8>,
        }
        let row = sqlx::query_as::<_, Row>(
            "SELECT content_type, bytes FROM user_profile_avatars WHERE user_id = $1",
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(|r| UserAvatar {
            content_type: r.content_type,
            bytes: r.bytes,
        }))
    }

    pub async fn upsert_avatar(
        &self,
        user_id: Uuid,
        content_type: &str,
        bytes: &[u8],
    ) -> AppResult<()> {
        sqlx::query(
            r#"
            INSERT INTO user_profile_avatars (user_id, content_type, bytes, updated_at)
            VALUES ($1, $2, $3, NOW())
            ON CONFLICT (user_id) DO UPDATE SET
                content_type = EXCLUDED.content_type,
                bytes = EXCLUDED.bytes,
                updated_at = NOW()
            "#,
        )
        .bind(user_id)
        .bind(content_type)
        .bind(bytes)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn delete_avatar(&self, user_id: Uuid) -> AppResult<bool> {
        let r = sqlx::query("DELETE FROM user_profile_avatars WHERE user_id = $1")
            .bind(user_id)
            .execute(&self.pool)
            .await?;
        Ok(r.rows_affected() > 0)
    }

    /// Plaintext token for ICS subscription URLs (returned once to the client).
    pub fn generate_calendar_feed_token() -> String {
        format!(
            "{}{}",
            Uuid::new_v4().as_simple(),
            Uuid::new_v4().as_simple()
        )
    }

    fn hash_calendar_feed_token(token: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(token.as_bytes());
        format!("{:x}", hasher.finalize())
    }

    /// Insert or replace the calendar feed token; returns the new plaintext
    /// secret exactly once — only the SHA-256 hash is stored (B5).
    pub async fn issue_calendar_feed_token(&self, user_id: Uuid) -> AppResult<String> {
        let token = Self::generate_calendar_feed_token();
        let hash = Self::hash_calendar_feed_token(&token);
        sqlx::query(
            r#"
            INSERT INTO user_calendar_feed_tokens (user_id, token_hash, created_at)
            VALUES ($1, $2, NOW())
            ON CONFLICT (user_id) DO UPDATE SET
                token_hash = EXCLUDED.token_hash,
                created_at = NOW()
            "#,
        )
        .bind(user_id)
        .bind(&hash)
        .execute(&self.pool)
        .await?;
        Ok(token)
    }

    pub async fn revoke_calendar_feed_token(&self, user_id: Uuid) -> AppResult<()> {
        sqlx::query("DELETE FROM user_calendar_feed_tokens WHERE user_id = $1")
            .bind(user_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Whether a calendar feed token exists for this user. The plaintext is
    /// never stored, so it cannot be re-displayed — only rotated.
    pub async fn get_calendar_feed_for_owner(&self, user_id: Uuid) -> AppResult<bool> {
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM user_calendar_feed_tokens WHERE user_id = $1)",
        )
        .bind(user_id)
        .fetch_one(&self.pool)
        .await?;
        Ok(exists)
    }

    /// Resolve subscription token to user id (after SHA-256 lookup).
    pub async fn resolve_calendar_feed_user_id(&self, token: &str) -> AppResult<Option<Uuid>> {
        let t = token.trim();
        if t.is_empty() || t.len() > 128 {
            return Ok(None);
        }
        let hash = Self::hash_calendar_feed_token(t);
        let id: Option<Uuid> = sqlx::query_scalar(
            "SELECT user_id FROM user_calendar_feed_tokens WHERE token_hash = $1",
        )
        .bind(&hash)
        .fetch_optional(&self.pool)
        .await?;
        Ok(id)
    }

    pub fn generate_home_assistant_token() -> String {
        format!(
            "oscar_ha_{}{}",
            Uuid::new_v4().as_simple(),
            Uuid::new_v4().as_simple()
        )
    }

    fn hash_home_assistant_token(token: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(token.as_bytes());
        format!("{:x}", hasher.finalize())
    }

    pub async fn issue_home_assistant_token(&self, user_id: Uuid) -> AppResult<String> {
        let token = Self::generate_home_assistant_token();
        let hash = Self::hash_home_assistant_token(&token);
        sqlx::query(
            r#"
            INSERT INTO user_home_assistant_tokens (user_id, token_hash, created_at, last_used_at)
            VALUES ($1, $2, NOW(), NULL)
            ON CONFLICT (user_id) DO UPDATE SET
                token_hash = EXCLUDED.token_hash,
                created_at = NOW(),
                last_used_at = NULL
            "#,
        )
        .bind(user_id)
        .bind(&hash)
        .execute(&self.pool)
        .await?;
        Ok(token)
    }

    pub async fn revoke_home_assistant_token(&self, user_id: Uuid) -> AppResult<()> {
        sqlx::query("DELETE FROM user_home_assistant_tokens WHERE user_id = $1")
            .bind(user_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn has_home_assistant_token(&self, user_id: Uuid) -> AppResult<bool> {
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM user_home_assistant_tokens WHERE user_id = $1)",
        )
        .bind(user_id)
        .fetch_one(&self.pool)
        .await?;
        Ok(exists)
    }

    pub async fn resolve_home_assistant_user_id(&self, token: &str) -> AppResult<Option<Uuid>> {
        let t = token.trim();
        if t.is_empty() || t.len() > 256 {
            return Ok(None);
        }
        let hash = Self::hash_home_assistant_token(t);
        let id: Option<Uuid> = sqlx::query_scalar(
            "SELECT user_id FROM user_home_assistant_tokens WHERE token_hash = $1",
        )
        .bind(&hash)
        .fetch_optional(&self.pool)
        .await?;

        if let Some(user_id) = id {
            sqlx::query(
                "UPDATE user_home_assistant_tokens SET last_used_at = NOW() WHERE user_id = $1",
            )
            .bind(user_id)
            .execute(&self.pool)
            .await?;
        }

        Ok(id)
    }

    // JWT
    pub fn generate_jwt(&self, user: &User) -> AppResult<String> {
        let now = Utc::now();
        let exp = now + Duration::hours(self.config.jwt_expiry_hours);

        let claims = Claims {
            sub: user.id,
            email: user.email.clone().unwrap_or_default(),
            exp: exp.timestamp(),
            iat: now.timestamp(),
            jti: Some(Uuid::new_v4()),
        };

        encode(
            &Header::default(),
            &claims,
            &EncodingKey::from_secret(self.config.jwt_secret.as_bytes()),
        )
        .map_err(|e| AppError::Internal(format!("Failed to generate JWT: {e}")))
    }

    pub fn verify_jwt(&self, token: &str) -> AppResult<Claims> {
        decode::<Claims>(
            token,
            &DecodingKey::from_secret(self.config.jwt_secret.as_bytes()),
            &Validation::default(),
        )
        .map(|data| data.claims)
        .map_err(|e| match e.kind() {
            jsonwebtoken::errors::ErrorKind::ExpiredSignature => AppError::TokenExpired,
            _ => AppError::InvalidToken,
        })
    }

    // Audit logging
    /// The caller's own audit entries, newest first. `limit` is clamped to 1..=100.
    pub async fn list_own_audit_logs(
        &self,
        user_id: Uuid,
        limit: i64,
        offset: i64,
    ) -> AppResult<(Vec<OwnAuditLogItem>, i64)> {
        let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM audit_logs WHERE user_id = $1")
            .bind(user_id)
            .fetch_one(&self.pool)
            .await?;
        let items = sqlx::query_as::<_, OwnAuditLogItem>(
            r#"
            SELECT id, action, resource_type, host(ip_address) AS ip_address, created_at
            FROM audit_logs
            WHERE user_id = $1
            ORDER BY created_at DESC, id DESC
            LIMIT $2 OFFSET $3
            "#,
        )
        .bind(user_id)
        .bind(limit.clamp(1, 100))
        .bind(offset.max(0))
        .fetch_all(&self.pool)
        .await?;
        Ok((items, total))
    }

    pub async fn list_audit_logs(
        &self,
        filter: &AuditLogFilter,
    ) -> AppResult<(Vec<AuditLogListItem>, i64)> {
        let total: i64 = bind_audit_log_filter!(
            sqlx::query_scalar(concat!(
                "SELECT COUNT(*) FROM audit_logs al LEFT JOIN users u ON u.id = al.user_id",
                audit_log_where!()
            )),
            filter
        )
        .fetch_one(&self.pool)
        .await?;

        let items = self
            .fetch_audit_logs(filter, filter.limit, filter.offset)
            .await?;
        Ok((items, total))
    }

    /// All entries matching `filter` (its `limit`/`offset` are ignored), newest first, capped at
    /// `max_rows`. The bool is true when more rows matched than were returned.
    pub async fn export_audit_logs(
        &self,
        filter: &AuditLogFilter,
        max_rows: i64,
    ) -> AppResult<(Vec<AuditLogListItem>, bool)> {
        let mut items = self.fetch_audit_logs(filter, max_rows + 1, 0).await?;
        let truncated = items.len() as i64 > max_rows;
        items.truncate(max_rows as usize);
        Ok((items, truncated))
    }

    async fn fetch_audit_logs(
        &self,
        filter: &AuditLogFilter,
        limit: i64,
        offset: i64,
    ) -> AppResult<Vec<AuditLogListItem>> {
        #[derive(Debug, sqlx::FromRow)]
        struct AuditLogRow {
            id: Uuid,
            user_id: Option<Uuid>,
            user_handle: Option<String>,
            user_display_name: Option<String>,
            action: String,
            resource_type: Option<String>,
            resource_id: Option<Uuid>,
            details: Option<serde_json::Value>,
            ip_address: Option<String>,
            created_at: chrono::DateTime<chrono::Utc>,
        }

        let rows: Vec<AuditLogRow> = bind_audit_log_filter!(
            sqlx::query_as(concat!(
                r#"
                SELECT
                    al.id,
                    al.user_id,
                    u.handle AS user_handle,
                    NULLIF(TRIM(CONCAT(COALESCE(u.firstname, ''), ' ', COALESCE(u.name, ''))), '') AS user_display_name,
                    al.action,
                    al.resource_type,
                    al.resource_id,
                    al.details,
                    host(al.ip_address) AS ip_address,
                    al.created_at
                FROM audit_logs al
                LEFT JOIN users u ON u.id = al.user_id
                "#,
                audit_log_where!(),
                "ORDER BY al.created_at DESC, al.id DESC LIMIT $10 OFFSET $11"
            )),
            filter
        )
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|row| AuditLogListItem {
                id: row.id,
                user_id: row.user_id,
                user_handle: row.user_handle,
                user_display_name: row.user_display_name,
                action: row.action,
                resource_type: row.resource_type,
                resource_id: row.resource_id,
                details: row.details,
                ip_address: row.ip_address,
                created_at: row.created_at,
            })
            .collect())
    }

    pub async fn audit_log_facets(&self) -> AppResult<AuditLogFacets> {
        #[derive(sqlx::FromRow)]
        struct ValueRow {
            value: String,
            count: i64,
        }
        #[derive(sqlx::FromRow)]
        struct UserRow {
            id: Uuid,
            handle: Option<String>,
            display_name: Option<String>,
            count: i64,
        }

        let actions: Vec<ValueRow> = sqlx::query_as(
            "SELECT action AS value, COUNT(*) AS count FROM audit_logs GROUP BY action ORDER BY action",
        )
        .fetch_all(&self.pool)
        .await?;

        let resource_types: Vec<ValueRow> = sqlx::query_as(
            r#"SELECT resource_type AS value, COUNT(*) AS count
               FROM audit_logs
               WHERE resource_type IS NOT NULL
               GROUP BY resource_type
               ORDER BY resource_type"#,
        )
        .fetch_all(&self.pool)
        .await?;

        // Deleted users keep their entries (user_id is SET NULL on delete), so every row here
        // still has a users row.
        let users: Vec<UserRow> = sqlx::query_as(
            r#"SELECT
                   u.id,
                   u.handle,
                   NULLIF(TRIM(CONCAT(COALESCE(u.firstname, ''), ' ', COALESCE(u.name, ''))), '') AS display_name,
                   COUNT(*) AS count
               FROM audit_logs al
               JOIN users u ON u.id = al.user_id
               GROUP BY u.id, u.handle, u.firstname, u.name
               ORDER BY u.name, u.firstname, u.handle"#,
        )
        .fetch_all(&self.pool)
        .await?;

        let system_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM audit_logs WHERE user_id IS NULL")
                .fetch_one(&self.pool)
                .await?;

        let to_values = |rows: Vec<ValueRow>| {
            rows.into_iter()
                .map(|r| AuditLogFacetValue {
                    value: r.value,
                    count: r.count,
                })
                .collect()
        };

        Ok(AuditLogFacets {
            actions: to_values(actions),
            resource_types: to_values(resource_types),
            users: users
                .into_iter()
                .map(|r| AuditLogFacetUser {
                    id: r.id,
                    handle: r.handle,
                    display_name: r.display_name,
                    count: r.count,
                })
                .collect(),
            system_count,
        })
    }

    pub async fn create_audit_log(&self, mut audit: CreateAuditLog) -> AppResult<()> {
        // Attach the request client IP when the handler didn't set one explicitly
        // (captured by client_ip_middleware via task-local storage).
        if audit.ip_address.is_none() {
            audit.ip_address = crate::middleware::client_ip::client_ip_for_audit();
        }

        sqlx::query(
            r#"
            INSERT INTO audit_logs (user_id, action, resource_type, resource_id, details, ip_address)
            VALUES ($1, $2, $3, $4, $5, $6::inet)
            "#,
        )
        .bind(audit.user_id)
        .bind(&audit.action)
        .bind(&audit.resource_type)
        .bind(audit.resource_id)
        .bind(&audit.details)
        .bind(&audit.ip_address)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    /// Like [`Self::create_audit_log`], but inside the caller's transaction so the audit row
    /// commits (or rolls back) together with the change it records.
    pub async fn create_audit_log_in_tx(
        tx: &mut Transaction<'_, Postgres>,
        mut audit: CreateAuditLog,
    ) -> AppResult<()> {
        if audit.ip_address.is_none() {
            audit.ip_address = crate::middleware::client_ip::client_ip_for_audit();
        }

        sqlx::query(
            r#"
            INSERT INTO audit_logs (user_id, action, resource_type, resource_id, details, ip_address)
            VALUES ($1, $2, $3, $4, $5, $6::inet)
            "#,
        )
        .bind(audit.user_id)
        .bind(&audit.action)
        .bind(&audit.resource_type)
        .bind(audit.resource_id)
        .bind(&audit.details)
        .bind(&audit.ip_address)
        .execute(&mut **tx)
        .await?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support;

    fn auth_user_with(permissions: Vec<String>) -> crate::middleware::auth::AuthUser {
        crate::middleware::auth::AuthUser {
            id: Uuid::new_v4(),
            email: None,
            name: "Test".into(),
            handle: "ZZZZ00".into(),
            is_active: true,
            roles: vec![],
            permissions,
            entity_names: vec![],
        }
    }

    async fn system_group_id(pool: &PgPool, name: &str) -> Uuid {
        sqlx::query_scalar("SELECT id FROM groups WHERE name = $1 AND is_system")
            .bind(name)
            .fetch_one(pool)
            .await
            .expect("system group")
    }

    /// `groups:manage_users` must not be a way into `Administratoren` (or any group that
    /// holds more than the caller), while the formation chief keeps assigning preceptors.
    #[tokio::test]
    async fn formation_chief_cannot_grant_beyond_own_permissions() {
        use crate::middleware::auth::require_can_grant;
        let Some(pool) = test_support::pool().await else {
            return;
        };
        let service = AuthService::new(pool.clone(), test_support::config());

        let mut permissions = service
            .role_permission_names("chef_unite_formation")
            .await
            .unwrap();
        permissions.extend(service.role_permission_names("user").await.unwrap());
        assert!(permissions.iter().any(|p| p == "groups:manage_users"));
        let chief = auth_user_with(permissions);

        for (group, allowed) in [
            ("Administratoren", false),
            ("Chef d'Unité administratif", false),
            ("Chef de section", false),
            ("Praxisbegleiter", true),
            ("Schichtbegleiter", true),
            ("Mitglieder", true),
        ] {
            let granted = service
                .group_permission_names(system_group_id(&pool, group).await)
                .await
                .unwrap();
            assert_eq!(
                require_can_grant(&chief, &granted).is_ok(),
                allowed,
                "{group}"
            );
        }

        // groups:manage_roles must not attach `admin` to a group either.
        let admin_permissions = service.role_permission_names("admin").await.unwrap();
        assert!(require_can_grant(&chief, &admin_permissions).is_err());
        assert!(require_can_grant(
            &auth_user_with(admin_permissions.clone()),
            &admin_permissions
        )
        .is_ok());
    }

    #[tokio::test]
    async fn user_permission_names_follow_group_membership() {
        let Some(pool) = test_support::pool().await else {
            return;
        };
        let service = AuthService::new(pool.clone(), test_support::config());
        let user_id = test_support::user(&pool).await;
        assert!(service
            .user_permission_names(user_id)
            .await
            .unwrap()
            .is_empty());

        let group = system_group_id(&pool, "Chef de section").await;
        service.add_user_to_group(user_id, group).await.unwrap();
        let names = service.user_permission_names(user_id).await.unwrap();
        assert!(names.iter().any(|p| p == "alarms:see_all"));

        service
            .remove_user_from_group(user_id, group)
            .await
            .unwrap();
        test_support::delete_user(&pool, user_id).await;
    }

    #[tokio::test]
    async fn new_login_request_keeps_pending_code_and_login_revokes_the_rest() {
        let Some(pool) = test_support::pool().await else {
            return;
        };
        let service = AuthService::new(pool.clone(), test_support::config());
        let user_id = test_support::user(&pool).await;
        let email = format!("{}@test.invalid", test_support::unique_name("lg"));
        sqlx::query("UPDATE users SET email = $2, is_active = TRUE WHERE id = $1")
            .bind(user_id)
            .bind(&email)
            .execute(&pool)
            .await
            .unwrap();

        let (link1, code1) = service.create_auth_tokens(user_id).await.unwrap();
        let (_link2, code2) = service.create_auth_tokens(user_id).await.unwrap();
        // The earlier code still works after a second request.
        service.verify_code(&email, &code1).await.unwrap();
        // Signing in used up everything else pending.
        assert!(service.verify_code(&email, &code2).await.is_err());
        assert!(service.verify_magic_link(&link1).await.is_err());
        cleanup(&pool, user_id, &email).await;
    }

    #[tokio::test]
    async fn reused_refresh_token_ends_all_sessions() {
        let Some(pool) = test_support::pool().await else {
            return;
        };
        let service = AuthService::new(pool.clone(), test_support::config());
        let user_id = test_support::user(&pool).await;
        let first = service.create_refresh_token(user_id).await.unwrap();
        let (_, second) = service.rotate_refresh_token(&first).await.unwrap();
        // Replay within the grace window only fails.
        assert!(service.rotate_refresh_token(&first).await.is_err());
        assert!(service.rotate_refresh_token(&second).await.is_ok());
        // Replay after the grace window revokes the family.
        sqlx::query("UPDATE refresh_tokens SET used_at = NOW() - INTERVAL '1 minute' WHERE user_id = $1 AND used_at IS NOT NULL")
            .bind(user_id)
            .execute(&pool)
            .await
            .unwrap();
        assert!(service.rotate_refresh_token(&first).await.is_err());
        let live: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM refresh_tokens WHERE user_id = $1 AND revoked_at IS NULL",
        )
        .bind(user_id)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(live, 0);
        test_support::delete_user(&pool, user_id).await;
    }

    #[tokio::test]
    async fn own_audit_log_lists_only_the_callers_entries() {
        let Some(pool) = test_support::pool().await else {
            return;
        };
        let service = AuthService::new(pool.clone(), test_support::config());
        let me = test_support::user(&pool).await;
        let other = test_support::user(&pool).await;
        for (u, a) in [(me, "a1"), (me, "a2"), (other, "x")] {
            service
                .create_audit_log(CreateAuditLog::new(a).with_user(u))
                .await
                .unwrap();
        }
        let (items, total) = service.list_own_audit_logs(me, 1, 0).await.unwrap();
        assert_eq!(total, 2);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].action, "a2");
        let (rest, _) = service.list_own_audit_logs(me, 50, 1).await.unwrap();
        assert_eq!(rest.len(), 1);
        assert_eq!(rest[0].action, "a1");
    }

    #[tokio::test]
    async fn email_change_applies_only_after_confirmation() {
        let Some(pool) = test_support::pool().await else {
            return;
        };
        let service = AuthService::new(pool.clone(), test_support::config());
        let user_id = test_support::user(&pool).await;
        let old = format!("{}@test.invalid", test_support::unique_name("old"));
        sqlx::query("UPDATE users SET email = $2 WHERE id = $1")
            .bind(user_id)
            .bind(&old)
            .execute(&pool)
            .await
            .unwrap();
        let new = format!("{}@Test.invalid", test_support::unique_name("new"));

        let (normalized, token) = service.request_email_change(user_id, &new).await.unwrap();
        assert_eq!(normalized, new.to_lowercase());
        // Requested, not applied.
        assert_eq!(
            service
                .get_user_by_id(user_id)
                .await
                .unwrap()
                .email
                .as_deref(),
            Some(old.as_str())
        );
        let session = service.create_refresh_token(user_id).await.unwrap();

        assert!(service.confirm_email_change("not-a-token").await.is_err());
        let (user, replaced) = service.confirm_email_change(&token).await.unwrap();
        assert_eq!(user.email.as_deref(), Some(normalized.as_str()));
        assert_eq!(replaced.as_deref(), Some(old.as_str()));
        // Single use, and the old sessions are gone.
        assert!(service.confirm_email_change(&token).await.is_err());
        assert!(service.rotate_refresh_token(&session).await.is_err());
        test_support::delete_user(&pool, user_id).await;
    }

    #[tokio::test]
    async fn email_change_rejects_taken_addresses_and_newer_request_replaces_older() {
        let Some(pool) = test_support::pool().await else {
            return;
        };
        let service = AuthService::new(pool.clone(), test_support::config());
        let a = test_support::user(&pool).await;
        let b = test_support::user(&pool).await;
        let taken = format!("{}@test.invalid", test_support::unique_name("taken"));
        sqlx::query("UPDATE users SET email = $2 WHERE id = $1")
            .bind(b)
            .bind(&taken)
            .execute(&pool)
            .await
            .unwrap();
        assert!(service
            .request_email_change(a, &taken.to_uppercase())
            .await
            .is_err());

        let first = format!("{}@test.invalid", test_support::unique_name("n1"));
        let second = format!("{}@test.invalid", test_support::unique_name("n2"));
        let (_, t1) = service.request_email_change(a, &first).await.unwrap();
        let (_, t2) = service.request_email_change(a, &second).await.unwrap();
        assert!(service.confirm_email_change(&t1).await.is_err());
        assert!(service.confirm_email_change(&t2).await.is_ok());
        test_support::delete_user(&pool, a).await;
        test_support::delete_user(&pool, b).await;
    }

    async fn cleanup(pool: &PgPool, user_id: Uuid, email: &str) {
        let _ = sqlx::query("DELETE FROM auth_rate_limits WHERE email_lower = $1")
            .bind(email)
            .execute(pool)
            .await;
        test_support::delete_user(pool, user_id).await;
    }

    async fn verify_failures(pool: &PgPool, email: &str) -> i32 {
        sqlx::query_scalar::<_, i32>(
            "SELECT failed_verify_attempts FROM auth_rate_limits WHERE email_lower = $1",
        )
        .bind(email)
        .fetch_optional(pool)
        .await
        .expect("read failures")
        .unwrap_or(0)
    }

    #[tokio::test]
    async fn wrong_code_records_a_failure() {
        let Some(pool) = test_support::pool().await else {
            return;
        };
        let user_id = test_support::user(&pool).await;
        let email = format!("{}@example.invalid", test_support::unique_name("wrongcode"));
        sqlx::query("UPDATE users SET email = $2 WHERE id = $1")
            .bind(user_id)
            .bind(&email)
            .execute(&pool)
            .await
            .expect("set email");
        let service = AuthService::new(pool.clone(), test_support::config());

        assert!(matches!(
            service.verify_code(&email, "123456").await,
            Err(AppError::InvalidCredentials)
        ));
        assert_eq!(verify_failures(&pool, &email).await, 1);

        cleanup(&pool, user_id, &email).await;
    }
}
