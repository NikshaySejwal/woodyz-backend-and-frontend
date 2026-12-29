use axum::{
    extract::{Request, State},
    http::{header, HeaderName, HeaderValue, Method, StatusCode},
    middleware::Next,
    response::Response,
};
use subtle::ConstantTimeEq;
use tower_http::cors::{AllowOrigin, CorsLayer};

use crate::error::ApiError;

pub const ORIGIN_VERIFY_HEADER: &str = "x-origin-verify";

/// Adds the same defensive security headers as Java's `SecurityConfig.java`.
pub async fn security_headers(req: Request, next: Next) -> Response {
    let mut resp = next.run(req).await;
    let headers = resp.headers_mut();
    headers.insert(
        header::STRICT_TRANSPORT_SECURITY,
        HeaderValue::from_static("max-age=31536000; includeSubDomains; preload"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(
        HeaderName::from_static("permissions-policy"),
        HeaderValue::from_static("camera=(), microphone=(), geolocation=()"),
    );
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'none'; frame-ancestors 'none'; base-uri 'none'"),
    );
    resp
}

/// Gates Lambda Function URL invocations to requests carrying CloudFront's secret
/// `X-Origin-Verify` header (skipped when `ORIGIN_VERIFY_SECRET` is unset, e.g. local dev).
pub async fn require_origin_verify(
    State(expected): State<Option<String>>,
    req: Request,
    next: Next,
) -> Result<Response, ApiError> {
    if let Some(secret) = expected.as_deref() {
        let provided = req
            .headers()
            .get(ORIGIN_VERIFY_HEADER)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        let matches: bool = provided.as_bytes().ct_eq(secret.as_bytes()).into();
        if !matches {
            return Err(ApiError::Forbidden("forbidden origin".to_string()));
        }
    }
    Ok(next.run(req).await)
}

/// Strict CORS allowlist matching `SecurityConfig.java` (never wildcard `*`).
pub fn build_cors_layer(frontend_origin: &str, allow_http_localhost: bool) -> CorsLayer {
    let mut origins = Vec::new();
    if let Ok(val) = HeaderValue::from_str(frontend_origin.trim()) {
        origins.push(val);
    }
    if allow_http_localhost {
        origins.push(HeaderValue::from_static("http://localhost:3000"));
        origins.push(HeaderValue::from_static("http://127.0.0.1:3000"));
    }

    CorsLayer::new()
        .allow_origin(AllowOrigin::list(origins))
        .allow_methods([
            Method::GET,
            Method::HEAD,
            Method::POST,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            header::AUTHORIZATION,
            header::CONTENT_TYPE,
            HeaderName::from_static("idempotency-key"),
        ])
        .allow_credentials(true)
        .max_age(std::time::Duration::from_secs(600))
}

/// Helper for converting raw HTTP errors if needed in middleware tests.
#[allow(dead_code)]
pub fn is_forbidden(status: StatusCode) -> bool {
    status == StatusCode::FORBIDDEN
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::Body, middleware, routing::get, Router};
    use tower::ServiceExt;

    #[tokio::test]
    async fn origin_verify_blocks_missing_and_wrong_header() {
        let app = Router::new()
            .route("/actuator/health", get(|| async { "ok" }))
            .layer(middleware::from_fn_with_state(
                Some("top-secret-header".to_string()),
                require_origin_verify,
            ));

        let missing = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/actuator/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(missing.status(), StatusCode::FORBIDDEN);

        let wrong = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/actuator/health")
                    .header(ORIGIN_VERIFY_HEADER, "nope")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(wrong.status(), StatusCode::FORBIDDEN);

        let ok = app
            .oneshot(
                Request::builder()
                    .uri("/actuator/health")
                    .header(ORIGIN_VERIFY_HEADER, "top-secret-header")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ok.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn cors_allows_configured_origin_and_blocks_others() {
        let app = Router::new()
            .route("/api/ping", get(|| async { "pong" }))
            .layer(build_cors_layer("https://woodyz.in", false));

        let allowed = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/ping")
                    .header(header::ORIGIN, "https://woodyz.in")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            allowed
                .headers()
                .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
                .and_then(|v| v.to_str().ok()),
            Some("https://woodyz.in")
        );

        let denied = app
            .oneshot(
                Request::builder()
                    .uri("/api/ping")
                    .header(header::ORIGIN, "https://evil.example")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert!(denied
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .is_none());
    }
}
