use axum::{extract::State, http::HeaderMap, routing::get, Json, Router};
use serde_json::{json, Value};

use crate::{auth::resolve_auth_user, error::ApiError, state::AppState};

pub fn router() -> Router<AppState> {
    Router::new().route("/api/config", get(get_config))
}

async fn get_config(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let auth = resolve_auth_user(&state, &headers).await?;
    auth.require_admin()?;
    let status = match state.db.get().await {
        Ok(pool) => match sqlx::query_scalar::<_, i32>("SELECT 1")
            .fetch_one(&pool)
            .await
        {
            Ok(_) => "DB: Connected",
            Err(err) => {
                tracing::error!(error = %err, "database health check failed");
                "DB: Unavailable"
            }
        },
        Err(err) => {
            tracing::error!(error = %err, "database pool unavailable");
            "DB: Unavailable"
        }
    };
    Ok(Json(json!({ "databaseStatus": status })))
}
