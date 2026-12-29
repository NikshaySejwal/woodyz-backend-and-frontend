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
    let summary = state.dao.get_analytics_summary().await?;
    Ok(Json(json!({
        "totalOrders": summary.total_orders,
        "totalProducts": summary.total_products,
        "totalReviews": summary.total_reviews,
        "totalRevenue": summary.total_revenue,
    })))
}
