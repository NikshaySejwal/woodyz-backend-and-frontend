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
    let status = if state.dao.ping().await {
        "DB: Connected"
    } else {
        "DB: Unavailable"
    };
    Ok(Json(json!({
        "databaseStatus": status,
        "databaseBackend": state.dao.backend().as_str(),
    })))
}
