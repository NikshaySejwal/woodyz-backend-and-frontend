use axum::{
    extract::{Query, State},
    http::HeaderMap,
    routing::get,
    Json, Router,
};
use serde::{Deserialize, Serialize};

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
    Ok(Json(state.dao.admin_search(actor.role, &query).await?))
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
