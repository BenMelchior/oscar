use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct User {
    pub id: Uuid,
    pub firstname: Option<String>,
    pub name: Option<String>,
    pub email: Option<String>,
    pub handle: String,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl User {
    /// Display name from firstname + name, or handle if both are null
    pub fn display_name(&self) -> String {
        match (&self.firstname, &self.name) {
            (Some(f), Some(n)) => format!("{} {}", f.trim(), n.trim()).trim().to_string(),
            (Some(f), None) => f.clone(),
            (None, Some(n)) => n.clone(),
            (None, None) => self.handle.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateUser {
    pub firstname: Option<String>,
    pub name: Option<String>,
    pub email: String,
    pub handle: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct AuthToken {
    pub id: Uuid,
    pub user_id: Uuid,
    pub token_hash: String,
    /// SHA-256 hex of plaintext token for indexed lookup before Argon2 verify.
    pub token_lookup: Option<String>,
    pub token_type: String,
    pub expires_at: DateTime<Utc>,
    pub used_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct RefreshToken {
    pub id: Uuid,
    pub user_id: Uuid,
    pub token_hash: String,
    pub expires_at: DateTime<Utc>,
    pub used_at: Option<DateTime<Utc>>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

/// User with their roles, permissions, and entity names (for roster filtering)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserWithPermissions {
    pub id: Uuid,
    pub firstname: Option<String>,
    pub name: Option<String>,
    pub email: Option<String>,
    pub handle: String,
    pub is_active: bool,
    pub roles: Vec<String>,
    pub permissions: Vec<String>,
    pub entity_names: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl UserWithPermissions {
    /// Display name from firstname + name, or handle if both are null
    pub fn display_name(&self) -> String {
        match (&self.firstname, &self.name) {
            (Some(f), Some(n)) => format!("{} {}", f.trim(), n.trim()).trim().to_string(),
            (Some(f), None) => f.clone(),
            (None, Some(n)) => n.clone(),
            (None, None) => self.handle.clone(),
        }
    }

    pub fn has_permission(&self, permission: &str) -> bool {
        self.permissions.contains(&permission.to_string())
    }

    pub fn has_any_permission(&self, permissions: &[&str]) -> bool {
        permissions.iter().any(|p| self.has_permission(p))
    }

    pub fn has_all_permissions(&self, permissions: &[&str]) -> bool {
        permissions.iter().all(|p| self.has_permission(p))
    }

    pub fn has_role(&self, role: &str) -> bool {
        self.roles.contains(&role.to_string())
    }

    pub fn is_admin(&self) -> bool {
        self.has_role("admin")
    }
}

pub fn validate_handle(handle: &str) -> bool {
    if handle.len() != 6 {
        return false;
    }

    let chars: Vec<char> = handle.chars().collect();

    // First 4 characters must be uppercase letters
    for c in &chars[0..4] {
        if !c.is_ascii_uppercase() {
            return false;
        }
    }

    // Last 2 characters must be digits
    for c in &chars[4..6] {
        if !c.is_ascii_digit() {
            return false;
        }
    }

    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_handle() {
        assert!(validate_handle("MUMA01"));
        assert!(validate_handle("ABCD99"));
        assert!(validate_handle("TEST00"));

        assert!(!validate_handle("muma01")); // lowercase
        assert!(!validate_handle("MUMA1")); // too short
        assert!(!validate_handle("MUMA001")); // too long
        assert!(!validate_handle("12BE01")); // starts with digits
        assert!(!validate_handle("MUMAAB")); // ends with letters
    }
}
