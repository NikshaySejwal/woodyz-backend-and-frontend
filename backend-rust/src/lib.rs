pub mod audit;
pub mod auth;
pub mod config;
pub mod crypto;
pub mod db;
pub mod email;
pub mod error;
pub mod jobs;
pub mod pagination;
pub mod rate_limit;
pub mod routes;
pub mod security;
pub mod sequences;
pub mod state;
pub mod storage;

use axum::{middleware, routing::get, Json, Router};
use serde_json::{json, Value};

use crate::state::AppState;

pub fn build_app_router(state: AppState) -> Router {
    let frontend_origin = state.config.frontend_origin.clone();
    let allow_localhost = state.config.cors_allow_http_localhost;
    let origin_verify = state.config.origin_verify_secret.clone();

    Router::new()
        .route("/actuator/health", get(health))
        .merge(routes::static_pages::router())
        .merge(routes::auth::router())
        .merge(routes::users::router())
        .merge(routes::config::router())
        .merge(routes::products::router())
        .merge(routes::reviews::router())
        .merge(routes::coupons::router())
        .merge(routes::orders::router())
        .merge(routes::payments::router())
        .merge(routes::support::router())
        .merge(routes::analytics::router())
        .merge(routes::admin_search::router())
        .merge(routes::manufacturing_quotes::router())
        .merge(routes::manufacturing_content::router())
        .merge(routes::manufacturing_catalog::router())
        .merge(routes::manufacturing_ops::router())
        .merge(routes::inventory::router())
        .merge(routes::billing::router())
        .layer(middleware::from_fn_with_state(
            state.clone(),
            audit::admin_audit_middleware,
        ))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            rate_limit::rate_limit_middleware,
        ))
        .with_state(state)
        .layer(middleware::from_fn_with_state(
            origin_verify,
            security::require_origin_verify,
        ))
        .layer(security::build_cors_layer(
            &frontend_origin,
            allow_localhost,
        ))
        .layer(middleware::from_fn(security::security_headers))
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
    use sqlx::postgres::PgPoolOptions;
    use tower::ServiceExt;

    fn test_state(rate_limit_enabled: bool) -> AppState {
        let cfg = config::AppConfig {
            jwt_secret: "0123456789abcdef0123456789abcdef0123456789abcdef".to_string(),
            jwt_expiration_ms: 3_600_000,
            support_encryption_key: "0123456789abcdef0123456789abcdef".to_string(),
            frontend_origin: "https://woodyz.in".to_string(),
            cors_allow_http_localhost: false,
            origin_verify_secret: None,
            commerce_enabled: false,
            sendgrid_api_key: None,
            email_from: "noreply@woodyz.in".to_string(),
            audit_retention_days: 365,
            rate_limit_enabled,
            s3_bucket: None,
            s3_key_prefix: "uploads".to_string(),
            stripe_webhook_secret: None,
            company_gst_state_code: None,
            company_gstin: None,
            company_billing_address: None,
        };
        let pool = PgPoolOptions::new()
            .connect_lazy("postgres://unused:unused@127.0.0.1:5432/unused")
            .unwrap();
        AppState::new(cfg, db::DbPool::from_static(pool)).unwrap()
    }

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

    #[tokio::test]
    async fn static_legal_pages_and_auth_guards() {
        let app = build_app_router(test_state(false));

        let pp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/privacy-policy")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(pp.status(), StatusCode::OK);

        let tc = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/terms-and-conditions")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(tc.status(), StatusCode::OK);

        for protected in [
            "/api/user/profile",
            "/api/users/profile",
            "/api/config",
            "/api/products/admin",
            "/api/reviews/user",
            "/api/coupons",
            "/api/orders",
            "/api/support",
            "/api/support/user",
            "/api/analytics/summary",
            "/api/admin/search?q=wood",
            "/api/manufacturing/quotes/admin",
            "/api/admin/manufacturing/quotes",
            "/api/admin/manufacturing-content",
            "/api/admin/manufacturing/catalog",
            "/api/admin/manufacturing/estimates",
            "/api/admin/manufacturing/jobs",
            "/api/admin/manufacturing/invoices",
            "/api/admin/inventory/items",
            "/api/admin/parties",
            "/api/admin/purchase-orders",
            "/api/admin/billing/summary",
            "/api/admin/billing/invoices",
            "/api/admin/billing/expenses",
        ] {
            let resp = app
                .clone()
                .oneshot(
                    Request::builder()
                        .uri(protected)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(resp.status(), StatusCode::UNAUTHORIZED, "{protected}");
        }

        let bad_upload = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/uploads/not-a-uuid.png")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_upload.status(), StatusCode::NOT_FOUND);

        let webhook_unconfigured = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/payments/webhook")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            webhook_unconfigured.status(),
            StatusCode::SERVICE_UNAVAILABLE
        );
    }

    #[tokio::test]
    async fn rate_limiter_fails_closed_for_api_and_skips_health() {
        let app = build_app_router(test_state(true));

        let health_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/actuator/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(health_resp.status(), StatusCode::OK);

        let api_resp = app
            .oneshot(
                Request::builder()
                    .uri("/api/config")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(api_resp.status(), StatusCode::SERVICE_UNAVAILABLE);
    }
}
