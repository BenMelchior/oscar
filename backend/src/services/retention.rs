//! Storage limitation for technical data: a daily pass that deletes what has outlived its
//! purpose. Rosters, attendance, alarm responses and internship evaluations are kept on
//! purpose and are not touched here; alarm details have their own, much shorter clock in
//! `AlarmService::scrub_expired_details`.

use sqlx::PgPool;

use crate::config::RetentionConfig;
use crate::error::AppResult;

/// Rows removed (or, for `audit_ips`, stripped) by one pass.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct RetentionReport {
    pub auth_tokens: u64,
    pub refresh_tokens: u64,
    pub caldav_app_passwords: u64,
    pub push_tokens: u64,
    pub audit_ips: u64,
    pub audit_logs: u64,
    pub unused_accounts: u64,
}

impl RetentionReport {
    pub fn total(&self) -> u64 {
        self.auth_tokens
            + self.refresh_tokens
            + self.caldav_app_passwords
            + self.push_tokens
            + self.audit_ips
            + self.audit_logs
            + self.unused_accounts
    }
}

pub struct RetentionService {
    pool: PgPool,
    config: RetentionConfig,
}

impl RetentionService {
    pub fn new(pool: PgPool, config: RetentionConfig) -> Self {
        Self { pool, config }
    }

    pub async fn run_once(&self) -> AppResult<RetentionReport> {
        let c = &self.config;

        // Login codes and magic links: worthless once expired, but their timestamps are a
        // login history.
        let auth_tokens = sqlx::query(
            "DELETE FROM auth_tokens WHERE expires_at < NOW() - make_interval(days => $1)",
        )
        .bind(c.expired_token_days)
        .execute(&self.pool)
        .await?
        .rows_affected();

        // Pending email changes hold an address that is not the account's: drop them as soon
        // as they expire.
        sqlx::query("DELETE FROM email_change_requests WHERE expires_at < NOW()")
            .execute(&self.pool)
            .await?;

        let refresh_tokens = sqlx::query(
            "DELETE FROM refresh_tokens WHERE expires_at < NOW() - make_interval(days => $1)",
        )
        .bind(c.expired_token_days)
        .execute(&self.pool)
        .await?
        .rows_affected();

        // Revoked CalDAV app passwords keep the last client IP.
        let caldav_app_passwords = sqlx::query(
            "DELETE FROM caldav_app_passwords WHERE revoked_at < NOW() - make_interval(days => $1)",
        )
        .bind(c.expired_token_days)
        .execute(&self.pool)
        .await?
        .rows_affected();

        // Devices that have not registered for a long time (the apps re-register on launch).
        let push_tokens = sqlx::query(
            "DELETE FROM user_push_tokens WHERE updated_at < NOW() - make_interval(days => $1)",
        )
        .bind(c.stale_push_token_days)
        .execute(&self.pool)
        .await?
        .rows_affected();

        let audit_ips = sqlx::query(
            "UPDATE audit_logs SET ip_address = NULL \
             WHERE ip_address IS NOT NULL AND created_at < NOW() - make_interval(days => $1)",
        )
        .bind(c.audit_log_ip_days)
        .execute(&self.pool)
        .await?
        .rows_affected();

        let audit_logs = sqlx::query(
            "DELETE FROM audit_logs WHERE created_at < NOW() - make_interval(days => $1)",
        )
        .bind(c.audit_log_days)
        .execute(&self.pool)
        .await?
        .rows_affected();

        // Accounts the roster import created for people who never signed in and never
        // appeared anywhere: no email, never active, no shift, response, activity or
        // internship. If the person is on a later export, the import creates them again.
        let unused_accounts = sqlx::query(
            r#"
            DELETE FROM users u
            WHERE u.is_active = false
              AND u.email IS NULL
              AND u.created_at < NOW() - make_interval(days => $1)
              AND NOT EXISTS (SELECT 1 FROM roster_assignments x WHERE x.user_id = u.id)
              AND NOT EXISTS (SELECT 1 FROM alarm_responses x WHERE x.user_id = u.id)
              AND NOT EXISTS (SELECT 1 FROM activity_participants x WHERE x.user_id = u.id)
              AND NOT EXISTS (SELECT 1 FROM member_internships x WHERE x.user_id = u.id)
              AND NOT EXISTS (SELECT 1 FROM refresh_tokens x WHERE x.user_id = u.id)
              AND NOT EXISTS (
                  SELECT 1 FROM user_groups ug
                  JOIN groups g ON g.id = ug.group_id
                  WHERE ug.user_id = u.id AND g.name <> 'Mitglieder'
              )
            "#,
        )
        .bind(c.unused_account_days)
        .execute(&self.pool)
        .await?
        .rows_affected();

        Ok(RetentionReport {
            auth_tokens,
            refresh_tokens,
            caldav_app_passwords,
            push_tokens,
            audit_ips,
            audit_logs,
            unused_accounts,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support;

    fn config() -> RetentionConfig {
        RetentionConfig {
            expired_token_days: 30,
            stale_push_token_days: 365,
            audit_log_ip_days: 90,
            audit_log_days: 365,
            unused_account_days: 365,
        }
    }

    async fn count(pool: &PgPool, sql: &str, id: uuid::Uuid) -> i64 {
        sqlx::query_scalar(sql)
            .bind(id)
            .fetch_one(pool)
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn pass_removes_only_what_is_past_its_retention() {
        let Some(pool) = test_support::pool().await else {
            return;
        };
        let user_id = test_support::user(&pool).await;

        // One expired-long-ago and one recent row per kind.
        for (expires, created) in [("40 days", "41 days"), ("1 day", "2 days")] {
            sqlx::query(
                "INSERT INTO auth_tokens (user_id, token_hash, token_type, expires_at, created_at) \
                 VALUES ($1, 'x', 'code', NOW() - $2::interval, NOW() - $3::interval)",
            )
            .bind(user_id)
            .bind(expires)
            .bind(created)
            .execute(&pool)
            .await
            .unwrap();
            sqlx::query(
                "INSERT INTO refresh_tokens (user_id, token_hash, expires_at) \
                 VALUES ($1, $2, NOW() - $3::interval)",
            )
            .bind(user_id)
            .bind(test_support::unique_name("rt"))
            .bind(expires)
            .execute(&pool)
            .await
            .unwrap();
        }
        for age in ["400 days", "100 days", "10 days"] {
            sqlx::query(
                "INSERT INTO audit_logs (user_id, action, ip_address, created_at) \
                 VALUES ($1, 'retention.test', '192.0.2.1', NOW() - $2::interval)",
            )
            .bind(user_id)
            .bind(age)
            .execute(&pool)
            .await
            .unwrap();
        }
        for (token, age) in [("old", "400 days"), ("new", "5 days")] {
            sqlx::query(
                "INSERT INTO user_push_tokens (user_id, push_token, platform, app_version, updated_at) \
                 VALUES ($1, $2, 'ios', '1', NOW() - $3::interval)",
            )
            .bind(user_id)
            .bind(test_support::unique_name(token))
            .bind(age)
            .execute(&pool)
            .await
            .unwrap();
        }
        // An import-created account nobody ever used, and one that has a shift history marker
        // (here: a group beyond Mitglieder) and must stay.
        let unused: uuid::Uuid = sqlx::query_scalar(
            "INSERT INTO users (handle, is_active, created_at) \
             VALUES ($1, false, NOW() - INTERVAL '400 days') RETURNING id",
        )
        .bind(format!("ZY{}", &uuid::Uuid::new_v4().simple().to_string()[..4]).to_uppercase())
        .fetch_one(&pool)
        .await
        .unwrap();
        let (group_id, _member) = test_support::group_with_member(&pool).await;
        let kept: uuid::Uuid = sqlx::query_scalar(
            "INSERT INTO users (handle, is_active, created_at) \
             VALUES ($1, false, NOW() - INTERVAL '400 days') RETURNING id",
        )
        .bind(format!("ZX{}", &uuid::Uuid::new_v4().simple().to_string()[..4]).to_uppercase())
        .fetch_one(&pool)
        .await
        .unwrap();
        sqlx::query("INSERT INTO user_groups (user_id, group_id) VALUES ($1, $2)")
            .bind(kept)
            .bind(group_id)
            .execute(&pool)
            .await
            .unwrap();

        RetentionService::new(pool.clone(), config())
            .run_once()
            .await
            .unwrap();

        assert_eq!(
            count(
                &pool,
                "SELECT COUNT(*) FROM auth_tokens WHERE user_id = $1",
                user_id
            )
            .await,
            1
        );
        assert_eq!(
            count(
                &pool,
                "SELECT COUNT(*) FROM refresh_tokens WHERE user_id = $1",
                user_id
            )
            .await,
            1
        );
        assert_eq!(
            count(
                &pool,
                "SELECT COUNT(*) FROM user_push_tokens WHERE user_id = $1",
                user_id
            )
            .await,
            1
        );
        // 400 days: gone. 100 days: kept without IP. 10 days: kept with IP.
        assert_eq!(
            count(
                &pool,
                "SELECT COUNT(*) FROM audit_logs WHERE user_id = $1",
                user_id
            )
            .await,
            2
        );
        assert_eq!(
            count(
                &pool,
                "SELECT COUNT(*) FROM audit_logs WHERE user_id = $1 AND ip_address IS NOT NULL",
                user_id
            )
            .await,
            1
        );
        assert_eq!(
            count(&pool, "SELECT COUNT(*) FROM users WHERE id = $1", unused).await,
            0
        );
        assert_eq!(
            count(&pool, "SELECT COUNT(*) FROM users WHERE id = $1", kept).await,
            1
        );

        sqlx::query("DELETE FROM audit_logs WHERE user_id = $1")
            .bind(user_id)
            .execute(&pool)
            .await
            .unwrap();
        test_support::delete_user(&pool, kept).await;
        test_support::delete_group_with_member(&pool, group_id, _member).await;
        test_support::delete_user(&pool, user_id).await;
    }
}
