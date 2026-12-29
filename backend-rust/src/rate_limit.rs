use axum::{
    extract::{Request, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use chrono::{Duration, Utc};
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Row};

use crate::auth::{extract_token, verify_jwt};
use crate::db::{is_sqlx_occ_retryable, retry_occ, DEFAULT_OCC_MAX_ATTEMPTS};
use crate::error::ApiError;
use crate::state::AppState;

const SHORT_WINDOW_SECS: i64 = 60;
const LONG_WINDOW_SECS: i64 = 900;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateLimitRule {
    pub bucket: &'static str,
    pub max_requests: i64,
    pub window_seconds: i64,
    pub per_ip: bool,
}

/// Exact bucket parity with Java's `RateLimitFilter.java`.
pub fn limit_for(method: &str, path: &str, query: Option<&str>) -> Option<RateLimitRule> {
    let is_post = method.eq_ignore_ascii_case("POST");
    let is_get = method.eq_ignore_ascii_case("GET");

    if !is_post && !path.starts_with("/api/") {
        return None;
    }

    if is_post
        && matches!(
            path,
            "/api/auth/login"
                | "/api/auth/signup"
                | "/api/auth/forgot-password"
                | "/api/auth/reset-password"
        )
    {
        return Some(RateLimitRule {
            bucket: "auth",
            max_requests: 5,
            window_seconds: LONG_WINDOW_SECS,
            per_ip: true,
        });
    }

    if is_post
        && matches!(
            path,
            "/api/support" | "/api/support/" | "/api/manufacturing/quotes"
        )
    {
        return Some(RateLimitRule {
            bucket: "public-intake",
            max_requests: 10,
            window_seconds: LONG_WINDOW_SECS,
            per_ip: true,
        });
    }

    if is_post && path == "/api/payments/webhook" {
        return Some(RateLimitRule {
            bucket: "webhook",
            max_requests: 120,
            window_seconds: SHORT_WINDOW_SECS,
            per_ip: true,
        });
    }

    if is_post
        && matches!(
            path,
            "/api/payments/create-payment-intent" | "/api/orders" | "/api/orders/"
        )
    {
        return Some(RateLimitRule {
            bucket: "checkout",
            max_requests: 15,
            window_seconds: SHORT_WINDOW_SECS,
            per_ip: false,
        });
    }

    if is_get && path == "/api/products" && has_non_blank_query_param(query, "q") {
        return Some(RateLimitRule {
            bucket: "search",
            max_requests: 30,
            window_seconds: SHORT_WINDOW_SECS,
            per_ip: false,
        });
    }

    if path.starts_with("/api/") {
        return Some(RateLimitRule {
            bucket: "api",
            max_requests: 120,
            window_seconds: SHORT_WINDOW_SECS,
            per_ip: false,
        });
    }

    None
}

/// Returns a hashed bucket key so raw IPs and usernames are never stored in `rate_limits`.
pub fn hashed_bucket_key(bucket: &str, identity: &str) -> String {
    let digest = Sha256::digest(identity.as_bytes());
    format!("rate:{bucket}:{}", hex::encode(digest))
}

fn has_non_blank_query_param(query: Option<&str>, target: &str) -> bool {
    let Some(raw) = query else {
        return false;
    };
    raw.split('&').any(|pair| {
        pair.split_once('=')
            .map(|(k, v)| k == target && !v.trim().is_empty())
            .unwrap_or(false)
    })
}

/// Increments the DSQL-backed counter in a retryable transaction (`SQLSTATE 40001`).
/// Returns `Ok(())` when allowed or `Err(ApiError::TooManyRequests)` when exceeded.
pub async fn check_rate_limit(
    pool: &PgPool,
    rule: RateLimitRule,
    identity: &str,
) -> Result<(), ApiError> {
    let key = hashed_bucket_key(rule.bucket, identity);
    let now = Utc::now();
    let window_end = now + Duration::seconds(rule.window_seconds);

    let count = retry_occ(
        DEFAULT_OCC_MAX_ATTEMPTS,
        is_sqlx_occ_retryable,
        || async {
            let mut tx = pool.begin().await?;
            let existing = sqlx::query(
                "SELECT request_count, expires_at FROM rate_limits WHERE bucket_key = $1",
            )
            .bind(&key)
            .fetch_optional(&mut *tx)
            .await?;

            let new_count = match existing {
                Some(row) => {
                    let expires_at: chrono::DateTime<Utc> = row.get("expires_at");
                    if expires_at <= now {
                        sqlx::query(
                            "UPDATE rate_limits SET request_count = 1, expires_at = $2 WHERE bucket_key = $1",
                        )
                        .bind(&key)
                        .bind(window_end)
                        .execute(&mut *tx)
                        .await?;
                        1
                    } else {
                        let current: i64 = row.get("request_count");
                        let next = current + 1;
                        sqlx::query(
                            "UPDATE rate_limits SET request_count = $2 WHERE bucket_key = $1",
                        )
                        .bind(&key)
                        .bind(next)
                        .execute(&mut *tx)
                        .await?;
                        next
                    }
                }
                None => {
                    sqlx::query(
                        "INSERT INTO rate_limits (bucket_key, request_count, expires_at) VALUES ($1, 1, $2)",
                    )
                    .bind(&key)
                    .bind(window_end)
                    .execute(&mut *tx)
                    .await?;
                    1
                }
            };
            tx.commit().await?;
            Ok::<i64, sqlx::Error>(new_count)
        },
    )
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "rate limiter storage failure");
        ApiError::ServiceUnavailable
    })?;

    if count > rule.max_requests {
        Err(ApiError::TooManyRequests("Rate limit exceeded".to_string()))
    } else {
        Ok(())
    }
}

/// Extracts client IP from the first `X-Forwarded-For` hop (fallback `"unknown"`).
pub fn client_ip(headers: &HeaderMap) -> String {
    headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|raw| raw.split(',').next())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("unknown")
        .to_string()
}

/// Resolves the rate-limit identity matching `RateLimitFilter.java`:
/// raw IP for `per_ip` buckets, otherwise `user:<sub_username>` when a valid JWT is present,
/// falling back to `ip:<client_ip>`.
pub fn resolve_identity(rule: RateLimitRule, headers: &HeaderMap, jwt_secret: &str) -> String {
    if rule.per_ip {
        return client_ip(headers);
    }
    if let Some(token) = extract_token(headers) {
        if let Ok(claims) = verify_jwt(&token, jwt_secret) {
            return format!("user:{}", claims.sub);
        }
    }
    format!("ip:{}", client_ip(headers))
}

/// Builds a `429 Too Many Requests` response with `Retry-After` matching `RateLimitFilter.java`.
pub fn too_many_requests_response(window_seconds: i64) -> Response {
    let mut resp = (
        StatusCode::TOO_MANY_REQUESTS,
        Json(json!({ "error": "Rate limit exceeded" })),
    )
        .into_response();
    if let Ok(val) = HeaderValue::from_str(&window_seconds.to_string()) {
        resp.headers_mut().insert(header::RETRY_AFTER, val);
    }
    resp
}

/// Fail-closed DSQL-backed rate-limiting middleware matching `RateLimitFilter.java`.
pub async fn rate_limit_middleware(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    if !state.config.rate_limit_enabled {
        return next.run(req).await;
    }
    let Some(rule) = limit_for(req.method().as_str(), req.uri().path(), req.uri().query()) else {
        return next.run(req).await;
    };
    let identity = resolve_identity(rule, req.headers(), &state.config.jwt_secret);
    let pool = match state.db.get().await {
        Ok(pool) => pool,
        Err(e) => {
            tracing::error!(error = %e, "rate limiter database unavailable");
            return ApiError::ServiceUnavailable.into_response();
        }
    };
    match check_rate_limit(&pool, rule, &identity).await {
        Ok(()) => next.run(req).await,
        Err(ApiError::TooManyRequests(_)) => too_many_requests_response(rule.window_seconds),
        Err(err) => err.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::sign_jwt;
    use axum::http::HeaderValue;

    #[test]
    fn matches_java_bucket_rules() {
        assert_eq!(
            limit_for("POST", "/api/auth/login", None),
            Some(RateLimitRule {
                bucket: "auth",
                max_requests: 5,
                window_seconds: 900,
                per_ip: true,
            })
        );
        assert_eq!(
            limit_for("POST", "/api/support/", None).unwrap().bucket,
            "public-intake"
        );
        assert_eq!(
            limit_for("POST", "/api/manufacturing/quotes", None)
                .unwrap()
                .max_requests,
            10
        );
        assert_eq!(
            limit_for("POST", "/api/payments/webhook", None)
                .unwrap()
                .bucket,
            "webhook"
        );
        assert_eq!(
            limit_for("POST", "/api/orders", None).unwrap().bucket,
            "checkout"
        );
        assert_eq!(
            limit_for("GET", "/api/products", Some("q=blocks&page=0"))
                .unwrap()
                .bucket,
            "search"
        );
        assert_eq!(
            limit_for("GET", "/api/products", Some("q="))
                .unwrap()
                .bucket,
            "api"
        );
        assert_eq!(limit_for("GET", "/actuator/health", None), None);
    }

    #[test]
    fn hashes_identity_without_exposing_raw_value() {
        let key = hashed_bucket_key("auth", "203.0.113.10");
        assert!(key.starts_with("rate:auth:"));
        assert!(!key.contains("203.0.113.10"));
        assert_eq!(key, hashed_bucket_key("auth", "203.0.113.10"));
        assert_ne!(key, hashed_bucket_key("auth", "203.0.113.11"));
    }

    #[test]
    fn resolves_ip_and_jwt_identity() {
        let secret = "0123456789abcdef0123456789abcdef0123456789abcdef";
        let mut headers = HeaderMap::new();
        headers.insert(
            "x-forwarded-for",
            HeaderValue::from_static("198.51.100.7, 10.0.0.1"),
        );

        let auth_rule = limit_for("POST", "/api/auth/login", None).unwrap();
        assert_eq!(
            resolve_identity(auth_rule, &headers, secret),
            "198.51.100.7"
        );

        let api_rule = limit_for("GET", "/api/products", None).unwrap();
        assert_eq!(
            resolve_identity(api_rule, &headers, secret),
            "ip:198.51.100.7"
        );

        let token = sign_jwt("alice", secret, 3_600_000).unwrap();
        headers.insert(
            header::AUTHORIZATION,
            HeaderValue::from_str(&format!("Bearer {token}")).unwrap(),
        );
        assert_eq!(resolve_identity(api_rule, &headers, secret), "user:alice");
        assert_eq!(
            resolve_identity(auth_rule, &headers, secret),
            "198.51.100.7"
        );
    }

    #[test]
    fn builds_429_with_retry_after_header() {
        let resp = too_many_requests_response(900);
        assert_eq!(resp.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(
            resp.headers()
                .get(header::RETRY_AFTER)
                .and_then(|v| v.to_str().ok()),
            Some("900")
        );
    }
}
