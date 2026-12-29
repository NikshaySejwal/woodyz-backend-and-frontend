pub mod audit;
pub mod auth;
pub mod config;
pub mod crypto;
pub mod db;
pub mod error;
pub mod pagination;
pub mod rate_limit;
pub mod security;
pub mod state;

use axum::{middleware, routing::get, Json, Router};
use serde_json::{json, Value};

pub fn build_router() -> Router {
    let origin =
        std::env::var("FRONTEND_ORIGIN").unwrap_or_else(|_| "https://woodyz.in".to_string());
    let allow_localhost = matches!(
        std::env::var("APP_CORS_ALLOW_HTTP_LOCALHOST")
            .ok()
            .as_deref(),
        Some("true") | Some("1") | Some("TRUE")
    );
    let origin_verify = std::env::var("ORIGIN_VERIFY_SECRET")
        .ok()
        .filter(|v| !v.trim().is_empty());

    build_router_with_options(&origin, allow_localhost, origin_verify)
}

pub fn build_router_with_options(
    frontend_origin: &str,
    allow_http_localhost: bool,
    origin_verify_secret: Option<String>,
) -> Router {
    Router::new()
        .route("/actuator/health", get(health))
        .layer(middleware::from_fn_with_state(
            origin_verify_secret,
            security::require_origin_verify,
        ))
        .layer(security::build_cors_layer(
            frontend_origin,
            allow_http_localhost,
        ))
        .layer(middleware::from_fn(security::security_headers))
}

async fn health() -> Json<Value> {
    Json(json!({ "status": "UP" }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::Body,
        http::{header, Request, StatusCode},
    };
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    #[tokio::test]
    async fn health_returns_up_with_security_headers() {
        let app = build_router_with_options("https://woodyz.in", false, None);
        let resp = app
            .oneshot(
                Request::builder()
                    .uri("/actuator/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(
            resp.headers()
                .get(header::X_FRAME_OPTIONS)
                .and_then(|v| v.to_str().ok()),
            Some("DENY")
        );
        assert_eq!(
            resp.headers()
                .get(header::X_CONTENT_TYPE_OPTIONS)
                .and_then(|v| v.to_str().ok()),
            Some("nosniff")
        );
        let body = resp.into_body().collect().await.unwrap().to_bytes();
        let parsed: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(parsed["status"], "UP");
    }
}
