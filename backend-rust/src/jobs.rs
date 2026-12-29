use chrono::Utc;
use sqlx::PgPool;

use crate::{
    audit::{delete_expired_audit_events, delete_expired_rate_limits},
    auth::{hash_password, Role},
    dao::{models::UserRecord, Dao},
    db::sqlx_sqlstate,
};

const INITIAL_SCHEMA_SQL: &str = include_str!("../migrations/0001_initial_schema.sql");
const INDEXES_DSQL_SQL: &str = include_str!("../migrations/0002_indexes_dsql.sql");

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationReport {
    pub executed: usize,
    pub skipped_existing: usize,
}

/// Strips `--` line comments and splits SQL text on `;` into individual executable statements.
pub fn split_sql_statements(sql: &str) -> Vec<String> {
    let mut cleaned = String::with_capacity(sql.len());
    for line in sql.lines() {
        let code = match line.find("--") {
            Some(idx) => &line[..idx],
            None => line,
        };
        if !code.trim().is_empty() {
            cleaned.push_str(code);
            cleaned.push('\n');
        }
    }
    cleaned
        .split(';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .collect()
}

/// Executes embedded DSQL-compatible migrations statement-by-statement (outside a multi-statement
/// transaction so Aurora DSQL `CREATE INDEX ASYNC` succeeds). Safe to re-run: ignores duplicate
/// table/index SQLSTATE codes (`42P07`, `42710`).
pub async fn run_migrations(pool: &PgPool) -> Result<MigrationReport, sqlx::Error> {
    let mut executed = 0usize;
    let mut skipped_existing = 0usize;
    for script in [INITIAL_SCHEMA_SQL, INDEXES_DSQL_SQL] {
        for stmt in split_sql_statements(script) {
            match sqlx::query(&stmt).execute(pool).await {
                Ok(_) => executed += 1,
                Err(err)
                    if matches!(
                        sqlx_sqlstate(&err).as_deref(),
                        Some("42P07") | Some("42710")
                    ) =>
                {
                    skipped_existing += 1;
                }
                Err(err) => return Err(err),
            }
        }
    }
    Ok(MigrationReport {
        executed,
        skipped_existing,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanupReport {
    pub deleted_audit_events: u64,
    pub deleted_rate_limits: u64,
    pub deleted_reset_tokens: u64,
}

/// Daily maintenance job replacing Java's `@Scheduled(cron = "0 0 2 * * *")` cleanup.
/// On DynamoDB, TTL (`ttl_epoch`) handles expiry automatically at zero cost.
pub async fn run_daily_cleanup(
    dao: &Dao,
    audit_retention_days: i64,
) -> Result<CleanupReport, String> {
    let Some(db) = dao.postgres_pool() else {
        return Ok(CleanupReport {
            deleted_audit_events: 0,
            deleted_rate_limits: 0,
            deleted_reset_tokens: 0,
        });
    };
    let pool = db.get().await.map_err(|e| e.to_string())?;
    let deleted_audit_events = delete_expired_audit_events(&pool, audit_retention_days)
        .await
        .map_err(|e| e.to_string())?;
    let deleted_rate_limits = delete_expired_rate_limits(&pool)
        .await
        .map_err(|e| e.to_string())?;
    let token_res = sqlx::query("DELETE FROM password_reset_tokens WHERE expires_at <= $1")
        .bind(Utc::now())
        .execute(&pool)
        .await
        .map_err(|e| e.to_string())?;
    Ok(CleanupReport {
        deleted_audit_events,
        deleted_rate_limits,
        deleted_reset_tokens: token_res.rows_affected(),
    })
}

/// Provisions an initial admin user from environment variables (no hardcoded passwords).
/// Refuses short passwords (< 12 chars) and non-admin roles.
pub async fn bootstrap_admin_from_env(dao: &Dao) -> Result<String, String> {
    let username = std::env::var("BOOTSTRAP_ADMIN_USERNAME")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && s.len() <= 120)
        .ok_or_else(|| "BOOTSTRAP_ADMIN_USERNAME is required".to_string())?;
    let email = std::env::var("BOOTSTRAP_ADMIN_EMAIL")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| s.contains('@') && s.len() <= 254)
        .ok_or_else(|| "BOOTSTRAP_ADMIN_EMAIL is required".to_string())?;
    let password = std::env::var("BOOTSTRAP_ADMIN_PASSWORD")
        .ok()
        .filter(|s| s.len() >= 12)
        .ok_or_else(|| "BOOTSTRAP_ADMIN_PASSWORD must be at least 12 characters".to_string())?;
    let role_raw =
        std::env::var("BOOTSTRAP_ADMIN_ROLE").unwrap_or_else(|_| "SUPER_ADMIN".to_string());
    let role = Role::parse(&role_raw)
        .filter(|r| r.is_admin())
        .ok_or_else(|| "BOOTSTRAP_ADMIN_ROLE must be ADMIN or SUPER_ADMIN".to_string())?;

    if dao
        .find_user_by_username(&username)
        .await
        .map_err(|e| e.to_string())?
        .is_some()
        || dao
            .find_user_by_email(&email)
            .await
            .map_err(|e| e.to_string())?
            .is_some()
    {
        return Err("admin user or email already exists".to_string());
    }

    let password_hash = hash_password(&password).map_err(|e| e.to_string())?;
    dao.create_user(UserRecord {
        id: 0,
        username: username.clone(),
        email,
        password: password_hash,
        role: role.as_str().to_string(),
        address: None,
        phone: None,
        email_verified: true,
        blacklisted: false,
    })
    .await
    .map_err(|e| e.to_string())?;

    Ok(username)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_embedded_migrations_cleanly() {
        let tables = split_sql_statements(INITIAL_SCHEMA_SQL);
        assert_eq!(tables.len(), 26);
        assert!(tables[0].starts_with("CREATE TABLE users"));
        let indexes = split_sql_statements(INDEXES_DSQL_SQL);
        assert!(!indexes.is_empty());
        assert!(indexes.iter().all(|s| s.starts_with("CREATE INDEX ASYNC")));
    }
}
