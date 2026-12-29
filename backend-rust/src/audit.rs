use axum::{
    extract::{Request, State},
    middleware::Next,
    response::Response,
};
use chrono::{Duration, Utc};
use sqlx::{PgPool, Row};

use crate::auth::{extract_token, verify_jwt, Role};
use crate::error::ApiError;
use crate::state::AppState;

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

pub fn is_audit_actor(role: Role) -> bool {
    !matches!(role, Role::User)
}

pub fn is_legacy_admin(role: Role) -> bool {
    role.is_admin()
}

/// Parses `(action, resource_type, resource_id)` matching `AdminAuditFilter.java`.
pub fn parse_audit_target(method: &str, path: &str) -> (String, String, Option<i64>) {
    let segments: Vec<&str> = path.split('/').collect();
    let resource_segment = if segments.get(2) == Some(&"admin") {
        3
    } else {
        2
    };
    let resource_type = segments
        .get(resource_segment)
        .filter(|s| {
            !s.is_empty()
                && s.len() <= 80
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        })
        .copied()
        .unwrap_or("other")
        .to_string();
    let resource_id = segments
        .iter()
        .skip(3)
        .find(|s| !s.is_empty() && s.len() <= 18 && s.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|s| s.parse::<i64>().ok());
    let action = format!("{method} /api/{resource_type}");
    (action, resource_type, resource_id)
}

/// Best-effort audit middleware matching `AdminAuditFilter.java`:
/// records staff roles on `/api/admin/**` and legacy `ADMIN`/`SUPER_ADMIN` on all `/api/**`.
pub async fn admin_audit_middleware(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    let path = req.uri().path().to_string();
    let method = req.method().as_str().to_string();
    let subject = if path.starts_with("/api/") {
        extract_token(req.headers())
            .and_then(|tok| verify_jwt(&tok, &state.config.jwt_secret).ok())
            .map(|claims| claims.sub)
    } else {
        None
    };

    let resp = next.run(req).await;

    let Some(username) = subject else {
        return resp;
    };
    let status_code = i32::from(resp.status().as_u16());
    let Ok(pool) = state.db.get().await else {
        tracing::warn!("skipping admin audit record: database unavailable");
        return resp;
    };
    let row = match sqlx::query("SELECT id, role FROM users WHERE username = $1")
        .bind(&username)
        .fetch_optional(&pool)
        .await
    {
        Ok(Some(row)) => row,
        Ok(None) => return resp,
        Err(e) => {
            tracing::warn!(error = %e, "skipping admin audit record: actor lookup failed");
            return resp;
        }
    };
    let role_str: String = row.get("role");
    let Some(role) = Role::parse(&role_str) else {
        return resp;
    };
    if !is_audit_actor(role) || (!is_legacy_admin(role) && !path.starts_with("/api/admin/")) {
        return resp;
    }

    let actor_id: i64 = row.get("id");
    let (action, resource_type, resource_id) = parse_audit_target(&method, &path);
    if let Err(e) = record_admin_audit(
        &pool,
        actor_id,
        &action,
        &resource_type,
        resource_id,
        status_code,
    )
    .await
    {
        tracing::warn!(error = %e, %action, "best-effort admin audit insert failed");
    }
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_admin_and_api_targets_matching_java() {
        assert_eq!(
            parse_audit_target("PUT", "/api/admin/inventory/items/42"),
            (
                "PUT /api/inventory".to_string(),
                "inventory".to_string(),
                Some(42)
            )
        );
        assert_eq!(
            parse_audit_target("DELETE", "/api/products/17"),
            (
                "DELETE /api/products".to_string(),
                "products".to_string(),
                Some(17)
            )
        );
        assert_eq!(
            parse_audit_target("GET", "/api/admin/bad!seg/abc"),
            ("GET /api/other".to_string(), "other".to_string(), None)
        );
        assert_eq!(
            parse_audit_target("POST", "/api/orders"),
            ("POST /api/orders".to_string(), "orders".to_string(), None)
        );
    }

    #[test]
    fn classifies_audit_actors_and_legacy_admins() {
        assert!(!is_audit_actor(Role::User));
        for staff in [
            Role::Admin,
            Role::SuperAdmin,
            Role::Manufacturing,
            Role::Finance,
            Role::Inventory,
            Role::Sales,
            Role::ReadOnly,
        ] {
            assert!(is_audit_actor(staff));
        }
        assert!(is_legacy_admin(Role::Admin));
        assert!(is_legacy_admin(Role::SuperAdmin));
        assert!(!is_legacy_admin(Role::Finance));
    }
}
