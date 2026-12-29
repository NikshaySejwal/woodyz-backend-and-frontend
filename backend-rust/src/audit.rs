use chrono::{Duration, Utc};
use sqlx::PgPool;

use crate::error::ApiError;

/// Appends an admin action record matching `AdminAuditService.java`.
pub async fn record_admin_audit(
    pool: &PgPool,
    actor_user_id: i64,
    action: &str,
    resource_type: &str,
    resource_id: Option<i64>,
    status_code: i32,
) -> Result<(), ApiError> {
    sqlx::query(
        "INSERT INTO admin_audit_log (actor_user_id, action, resource_type, resource_id, status_code) \
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(actor_user_id)
    .bind(action)
    .bind(resource_type)
    .bind(resource_id)
    .bind(status_code)
    .execute(pool)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "failed to record admin audit event");
        ApiError::Internal
    })?;
    Ok(())
}

/// Deletes expired audit events (default 365-day retention matching `AdminAuditService`).
pub async fn delete_expired_audit_events(
    pool: &PgPool,
    retention_days: i64,
) -> Result<u64, sqlx::Error> {
    let cutoff = (Utc::now() - Duration::days(retention_days.max(1))).naive_utc();
    let res = sqlx::query("DELETE FROM admin_audit_log WHERE created_at < $1")
        .bind(cutoff)
        .execute(pool)
        .await?;
    Ok(res.rows_affected())
}

/// Deletes expired DSQL rate-limit counters (invoked daily by EventBridge Scheduler).
pub async fn delete_expired_rate_limits(pool: &PgPool) -> Result<u64, sqlx::Error> {
    let res = sqlx::query("DELETE FROM rate_limits WHERE expires_at <= $1")
        .bind(Utc::now())
        .execute(pool)
        .await?;
    Ok(res.rows_affected())
}
