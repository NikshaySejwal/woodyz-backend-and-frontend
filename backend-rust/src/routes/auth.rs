use axum::{
    extract::State,
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
    Json, Router,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use chrono::{Duration, Utc};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::Row;
use uuid::Uuid;

use crate::{
    auth::{hash_password, sign_jwt, verify_password, AUTH_COOKIE_NAME},
    db::{is_sqlx_occ_retryable, retry_occ, sqlx_sqlstate, DEFAULT_OCC_MAX_ATTEMPTS},
    error::ApiError,
    state::AppState,
};

const RESET_EXPIRATION_MINUTES: i64 = 30;
const UNIQUE_VIOLATION: &str = "23505";

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/auth/login", post(login))
        .route("/api/auth/logout", post(logout))
        .route("/api/auth/signup", post(signup))
        .route("/api/auth/forgot-password", post(forgot_password))
        .route("/api/auth/reset-password", post(reset_password))
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Serialize)]
pub struct JwtResponse {
    pub token: String,
}

#[derive(Debug, Deserialize)]
pub struct SignUpRequest {
    pub username: String,
    pub email: String,
    pub password: String,
    pub website: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ForgotPasswordRequest {
    pub email: String,
    pub website: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResetPasswordRequest {
    pub token: String,
    pub new_password: String,
}

async fn login(
    State(state): State<AppState>,
    Json(req): Json<LoginRequest>,
) -> Result<Response, ApiError> {
    let username = req.username.trim();
    if username.is_empty() || req.password.is_empty() {
        return Err(ApiError::Unauthorized("Invalid credentials".to_string()));
    }

    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let row = sqlx::query("SELECT username, password, blacklisted FROM users WHERE username = $1")
        .bind(username)
        .fetch_optional(&pool)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "login lookup failed");
            ApiError::Internal
        })?
        .ok_or_else(|| ApiError::Unauthorized("Invalid credentials".to_string()))?;

    let stored_hash: String = row.get("password");
    let blacklisted: bool = row.get("blacklisted");
    let db_username: String = row.get("username");

    if !verify_password(&req.password, &stored_hash) {
        return Err(ApiError::Unauthorized("Invalid credentials".to_string()));
    }
    if blacklisted {
        return Err(ApiError::Forbidden("Account is disabled".to_string()));
    }

    let token = sign_jwt(
        &db_username,
        &state.config.jwt_secret,
        state.config.jwt_expiration_ms,
    )
    .map_err(|_| ApiError::Internal)?;
    let secure = state.config.frontend_origin.starts_with("https://");
    let max_age = (state.config.jwt_expiration_ms / 1000).max(1);
    let cookie = build_auth_cookie(&token, max_age, secure);

    let mut resp = (StatusCode::OK, Json(JwtResponse { token })).into_response();
    if let Ok(val) = HeaderValue::from_str(&cookie) {
        resp.headers_mut().insert(header::SET_COOKIE, val);
    }
    Ok(resp)
}

async fn logout(State(state): State<AppState>) -> Response {
    let secure = state.config.frontend_origin.starts_with("https://");
    let cleared = build_auth_cookie("", 0, secure);
    let mut resp = (
        StatusCode::OK,
        Json(serde_json::json!({ "message": "Logged out" })),
    )
        .into_response();
    if let Ok(val) = HeaderValue::from_str(&cleared) {
        resp.headers_mut().insert(header::SET_COOKIE, val);
    }
    resp
}

async fn signup(
    State(state): State<AppState>,
    Json(req): Json<SignUpRequest>,
) -> Result<(StatusCode, &'static str), ApiError> {
    if req.website.as_deref().is_some_and(|v| !v.trim().is_empty()) {
        return Err(ApiError::BadRequest(
            "Invalid registration request".to_string(),
        ));
    }
    let username = req.username.trim();
    let email = req.email.trim().to_ascii_lowercase();
    if username.len() < 3 || username.len() > 50 {
        return Err(ApiError::BadRequest(
            "Username must be between 3 and 50 characters".to_string(),
        ));
    }
    if !is_valid_email(&email) {
        return Err(ApiError::BadRequest("Invalid email address".to_string()));
    }
    if req.password.len() < 8 || req.password.len() > 100 {
        return Err(ApiError::BadRequest(
            "Password must be between 8 and 100 characters".to_string(),
        ));
    }

    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let existing = sqlx::query("SELECT 1 FROM users WHERE username = $1 OR email = $2")
        .bind(username)
        .bind(&email)
        .fetch_optional(&pool)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "signup uniqueness check failed");
            ApiError::Internal
        })?;
    if existing.is_some() {
        return Err(ApiError::BadRequest(
            "Username or email is already taken".to_string(),
        ));
    }

    let hashed = hash_password(&req.password).map_err(|_| ApiError::Internal)?;
    sqlx::query("INSERT INTO users (username, email, password, role, email_verified, blacklisted) VALUES ($1, $2, $3, 'USER', FALSE, FALSE)")
        .bind(username)
        .bind(&email)
        .bind(hashed)
        .execute(&pool)
        .await
        .map_err(|e| {
            if sqlx_sqlstate(&e).as_deref() == Some(UNIQUE_VIOLATION) {
                ApiError::BadRequest("Username or email is already taken".to_string())
            } else {
                tracing::error!(error = %e, "signup insert failed");
                ApiError::Internal
            }
        })?;

    Ok((StatusCode::OK, "User registered successfully!"))
}

async fn forgot_password(
    State(state): State<AppState>,
    Json(req): Json<ForgotPasswordRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    if req.website.as_deref().is_some_and(|v| !v.trim().is_empty()) {
        return Err(ApiError::BadRequest("Invalid request".to_string()));
    }
    let email = req.email.trim().to_ascii_lowercase();
    if !is_valid_email(&email) {
        return Err(ApiError::BadRequest("Invalid email address".to_string()));
    }

    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    if let Some(row) = sqlx::query("SELECT id, email FROM users WHERE email = $1")
        .bind(&email)
        .fetch_optional(&pool)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "forgot password lookup failed");
            ApiError::Internal
        })?
    {
        let user_id: i64 = row.get("id");
        let user_email: String = row.get("email");
        let raw_token = generate_reset_token();
        let token_hash = hash_reset_token(&raw_token);
        let expires_at = Utc::now() + Duration::minutes(RESET_EXPIRATION_MINUTES);
        if let Err(err) = sqlx::query(
            "INSERT INTO password_reset_tokens (id, token_hash, expires_at, used, user_id) VALUES ($1, $2, $3, FALSE, $4)",
        )
        .bind(Uuid::new_v4())
        .bind(token_hash)
        .bind(expires_at)
        .bind(user_id)
        .execute(&pool)
        .await
        {
            tracing::warn!(error = %err, "failed to store password reset token");
        } else if let Err(err) = state
            .email
            .send_password_reset_email(&user_email, &raw_token)
            .await
        {
            tracing::warn!(%err, "unable to send password reset email");
        }
    }

    Ok(Json(serde_json::json!({
        "message": "If that email is registered, a password reset link has been sent."
    })))
}

async fn reset_password(
    State(state): State<AppState>,
    Json(req): Json<ResetPasswordRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    if req.token.trim().is_empty() || req.new_password.len() < 8 || req.new_password.len() > 100 {
        return Err(ApiError::BadRequest(
            "Invalid or expired reset token.".to_string(),
        ));
    }

    let token_hash = hash_reset_token(req.token.trim());
    let new_hash = hash_password(&req.new_password).map_err(|_| ApiError::Internal)?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;

    let ok = retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
        let mut tx = pool.begin().await?;
        let Some(row) = sqlx::query(
            "SELECT id, user_id, expires_at, used FROM password_reset_tokens WHERE token_hash = $1",
        )
        .bind(&token_hash)
        .fetch_optional(&mut *tx)
        .await?
        else {
            return Ok::<bool, sqlx::Error>(false);
        };

        let token_id: Uuid = row.get("id");
        let user_id: i64 = row.get("user_id");
        let expires_at: chrono::DateTime<Utc> = row.get("expires_at");
        let used: bool = row.get("used");
        if used || expires_at < Utc::now() {
            return Ok(false);
        }

        sqlx::query("UPDATE users SET password = $1 WHERE id = $2")
            .bind(&new_hash)
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("UPDATE password_reset_tokens SET used = TRUE WHERE id = $1")
            .bind(token_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(true)
    })
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "reset password txn failed");
        ApiError::Internal
    })?;

    if !ok {
        return Err(ApiError::BadRequest(
            "Invalid or expired reset token.".to_string(),
        ));
    }
    Ok(Json(serde_json::json!({
        "message": "Password reset successfully."
    })))
}

pub fn build_auth_cookie(token: &str, max_age_secs: i64, secure: bool) -> String {
    let secure_attr = if secure { "; Secure" } else { "" };
    format!("{AUTH_COOKIE_NAME}={token}; Path=/; HttpOnly{secure_attr}; SameSite=Lax; Max-Age={max_age_secs}")
}

pub fn generate_reset_token() -> String {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

pub fn hash_reset_token(raw_token: &str) -> String {
    let digest = Sha256::digest(raw_token.as_bytes());
    URL_SAFE_NO_PAD.encode(digest)
}

pub fn is_valid_email(email: &str) -> bool {
    if email.len() < 5 || email.len() > 254 || email.contains(char::is_whitespace) {
        return false;
    }
    let Some((local, domain)) = email.split_once('@') else {
        return false;
    };
    !local.is_empty() && domain.contains('.') && !domain.contains('@')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cookie_attributes_and_email_validation() {
        let secure_cookie = build_auth_cookie("tok", 3600, true);
        assert!(secure_cookie.contains("HttpOnly"));
        assert!(secure_cookie.contains("Secure"));
        assert!(secure_cookie.contains("SameSite=Lax"));
        assert!(secure_cookie.contains("Max-Age=3600"));

        let local_cookie = build_auth_cookie("tok", 0, false);
        assert!(!local_cookie.contains("Secure"));
        assert!(local_cookie.contains("Max-Age=0"));

        assert!(is_valid_email("buyer@woodyz.in"));
        assert!(!is_valid_email("bad-email"));
        assert!(!is_valid_email("a@b"));
        assert!(!is_valid_email("a b@woodyz.in"));
    }

    #[test]
    fn reset_token_is_high_entropy_and_hashed() {
        let a = generate_reset_token();
        let b = generate_reset_token();
        assert_ne!(a, b);
        assert!(a.len() >= 40);
        let h1 = hash_reset_token(&a);
        assert_ne!(h1, a);
        assert_eq!(h1, hash_reset_token(&a));
    }
}
