use axum::{extract::State, http::HeaderMap, routing::get, Json, Router};
use serde_json::{json, Value};

use crate::{auth::resolve_auth_user, error::ApiError, state::AppState};

pub fn router() -> Router<AppState> {
    Router::new().route("/api/analytics/summary", get(get_summary))
}

async fn get_summary(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_admin()?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;

    let total_orders: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM orders")
        .fetch_one(&pool)
        .await
        .map_err(|_| ApiError::Internal)?;
    let total_products: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM products")
        .fetch_one(&pool)
        .await
        .map_err(|_| ApiError::Internal)?;
    let total_reviews: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM reviews")
        .fetch_one(&pool)
        .await
        .map_err(|_| ApiError::Internal)?;
    let total_revenue: f64 =
        sqlx::query_scalar("SELECT COALESCE(SUM(total_amount), 0.0)::double precision FROM orders")
            .fetch_one(&pool)
            .await
            .map_err(|_| ApiError::Internal)?;

    Ok(Json(json!({
        "totalOrders": total_orders,
        "totalProducts": total_products,
        "totalReviews": total_reviews,
        "totalRevenue": total_revenue,
    })))
}
