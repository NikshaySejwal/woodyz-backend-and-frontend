use axum::{
    extract::{Query, State},
    http::HeaderMap,
    routing::get,
    Json, Router,
};
use serde::{Deserialize, Serialize};
use sqlx::Row;

use crate::{
    auth::{resolve_auth_user, Role},
    error::ApiError,
    state::AppState,
};

#[derive(Debug, Clone, Serialize)]
pub struct AdminSearchResultDto {
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub title: String,
    pub detail: Option<String>,
    pub href: String,
}

#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    pub q: Option<String>,
}

const STAFF_ROLES: &[Role] = &[
    Role::Admin,
    Role::SuperAdmin,
    Role::Sales,
    Role::Manufacturing,
    Role::Finance,
    Role::Inventory,
    Role::ReadOnly,
];

pub fn router() -> Router<AppState> {
    Router::new().route("/api/admin/search", get(search))
}

fn validate_search_query(raw: Option<&str>) -> Result<String, ApiError> {
    let query = raw.unwrap_or("").trim();
    if query.len() < 2 || query.len() > 100 {
        return Err(ApiError::BadRequest(
            "Search query must be 2 to 100 characters".to_string(),
        ));
    }
    Ok(query.to_string())
}

async fn search(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(params): Query<SearchQuery>,
) -> Result<Json<Vec<AdminSearchResultDto>>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(STAFF_ROLES)?;
    let query = validate_search_query(params.q.as_deref())?;
    let pattern = format!("%{}%", query.to_lowercase());
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;

    let role = actor.role;
    let admin = role.is_admin();
    let mut results = Vec::new();

    if admin || matches!(role, Role::Inventory | Role::ReadOnly) {
        let rows = sqlx::query(
            "SELECT id, name, category FROM products \
             WHERE LOWER(COALESCE(name, '')) LIKE $1 \
                OR LOWER(COALESCE(description, '')) LIKE $1 \
                OR LOWER(COALESCE(category, '')) LIKE $1 \
             ORDER BY id DESC LIMIT 5",
        )
        .bind(&pattern)
        .fetch_all(&pool)
        .await
        .map_err(|_| ApiError::Internal)?;
        for row in rows {
            let id: i64 = row.get("id");
            results.push(AdminSearchResultDto {
                kind: "Product",
                title: row.get("name"),
                detail: row.get("category"),
                href: format!("/admin?product={id}"),
            });
        }
    }

    if admin || matches!(role, Role::Sales | Role::ReadOnly) {
        let rows = sqlx::query(
            "SELECT id, status FROM orders \
             WHERE LOWER(COALESCE(customer_email, '')) LIKE $1 \
                OR LOWER(COALESCE(status, '')) LIKE $1 \
             ORDER BY id DESC LIMIT 5",
        )
        .bind(&pattern)
        .fetch_all(&pool)
        .await
        .map_err(|_| ApiError::Internal)?;
        for row in rows {
            let id: i64 = row.get("id");
            results.push(AdminSearchResultDto {
                kind: "Order",
                title: format!("Order #{id}"),
                detail: row.get("status"),
                href: format!("/admin/sales?order={id}"),
            });
        }
        if query.len() <= 18 && query.bytes().all(|b| b.is_ascii_digit()) {
            if let Ok(order_id) = query.parse::<i64>() {
                if let Some(row) = sqlx::query("SELECT id, status FROM orders WHERE id = $1")
                    .bind(order_id)
                    .fetch_optional(&pool)
                    .await
                    .map_err(|_| ApiError::Internal)?
                {
                    let id: i64 = row.get("id");
                    results.push(AdminSearchResultDto {
                        kind: "Order",
                        title: format!("Order #{id}"),
                        detail: row.get("status"),
                        href: format!("/admin/sales?order={id}"),
                    });
                }
            }
        }
    }

    if admin || matches!(role, Role::Sales | Role::Manufacturing | Role::ReadOnly) {
        let rows = sqlx::query(
            "SELECT product_type, status, name FROM manufacturing_quote_requests \
             WHERE LOWER(COALESCE(name, '')) LIKE $1 \
                OR LOWER(COALESCE(company, '')) LIKE $1 \
                OR LOWER(COALESCE(product_type, '')) LIKE $1 \
                OR LOWER(COALESCE(email, '')) LIKE $1 \
             ORDER BY id DESC LIMIT 5",
        )
        .bind(&pattern)
        .fetch_all(&pool)
        .await
        .map_err(|_| ApiError::Internal)?;
        for row in rows {
            let status: String = row.get("status");
            let name: String = row.get("name");
            results.push(AdminSearchResultDto {
                kind: "Quote",
                title: row.get("product_type"),
                detail: Some(format!("{status} · {name}")),
                href: "/admin/manufacturing?tab=quotes".to_string(),
            });
        }
    }

    if admin || matches!(role, Role::Manufacturing | Role::Finance | Role::ReadOnly) {
        let rows = sqlx::query(
            "SELECT estimate_number, customer_name, status FROM manufacturing_estimates \
             WHERE LOWER(COALESCE(estimate_number, '')) LIKE $1 \
                OR LOWER(COALESCE(customer_name, '')) LIKE $1 \
             ORDER BY id DESC LIMIT 5",
        )
        .bind(&pattern)
        .fetch_all(&pool)
        .await
        .map_err(|_| ApiError::Internal)?;
        for row in rows {
            let customer: String = row.get("customer_name");
            let status: String = row.get("status");
            results.push(AdminSearchResultDto {
                kind: "Estimate",
                title: row
                    .get::<Option<String>, _>("estimate_number")
                    .unwrap_or_default(),
                detail: Some(format!("{customer} · {status}")),
                href: "/admin/manufacturing?tab=estimates".to_string(),
            });
        }
    }

    if admin || matches!(role, Role::Manufacturing | Role::Inventory | Role::ReadOnly) {
        let rows = sqlx::query(
            "SELECT job_number, status FROM manufacturing_jobs \
             WHERE LOWER(COALESCE(job_number, '')) LIKE $1 \
             ORDER BY id DESC LIMIT 5",
        )
        .bind(&pattern)
        .fetch_all(&pool)
        .await
        .map_err(|_| ApiError::Internal)?;
        for row in rows {
            results.push(AdminSearchResultDto {
                kind: "Job",
                title: row
                    .get::<Option<String>, _>("job_number")
                    .unwrap_or_default(),
                detail: row.get("status"),
                href: "/admin/manufacturing?tab=jobs".to_string(),
            });
        }
    }

    if admin || matches!(role, Role::Finance | Role::ReadOnly) {
        let rows = sqlx::query(
            "SELECT id, invoice_number, customer_name, status FROM manufacturing_invoices \
             WHERE LOWER(COALESCE(invoice_number, '')) LIKE $1 \
                OR LOWER(COALESCE(customer_name, '')) LIKE $1 \
             ORDER BY id DESC LIMIT 5",
        )
        .bind(&pattern)
        .fetch_all(&pool)
        .await
        .map_err(|_| ApiError::Internal)?;
        for row in rows {
            let id: i64 = row.get("id");
            let customer: String = row.get("customer_name");
            let status: String = row.get("status");
            results.push(AdminSearchResultDto {
                kind: "Invoice",
                title: row
                    .get::<Option<String>, _>("invoice_number")
                    .unwrap_or_default(),
                detail: Some(format!("{customer} · {status}")),
                href: format!("/admin/invoices/{id}"),
            });
        }
    }

    results.truncate(25);
    Ok(Json(results))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_query_length() {
        assert!(validate_search_query(None).is_err());
        assert!(validate_search_query(Some("a")).is_err());
        assert!(validate_search_query(Some(&"a".repeat(101))).is_err());
        assert_eq!(validate_search_query(Some("  block  ")).unwrap(), "block");
    }
}
