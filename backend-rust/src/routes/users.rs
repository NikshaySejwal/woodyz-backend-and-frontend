use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post, put},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use sqlx::Row;

use crate::{
    auth::{hash_password, resolve_auth_user, Role},
    error::ApiError,
    state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/user/profile", get(get_profile).put(update_profile))
        .route("/api/users/profile", get(get_profile))
        .route(
            "/api/users/{username}",
            get(get_user_by_username).delete(blacklist_user_delete),
        )
        .route("/api/users/{username}/blacklist", put(update_blacklist))
        .route("/api/users/", post(create_user))
}

#[derive(Debug, Clone, Serialize)]
pub struct UserProfileDto {
    pub id: i64,
    pub username: String,
    pub email: String,
    pub role: String,
    pub address: Option<String>,
    pub phone: Option<String>,
    pub blacklisted: bool,
}

#[derive(Debug, Deserialize)]
pub struct UpdateProfileRequest {
    pub address: Option<String>,
    pub phone: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct BlacklistUpdateRequest {
    pub blacklisted: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct CreateUserRequest {
    pub username: String,
    pub email: String,
    pub password: String,
    pub role: Option<String>,
    pub address: Option<String>,
    pub phone: Option<String>,
}

fn row_to_dto(row: &sqlx::postgres::PgRow) -> UserProfileDto {
    UserProfileDto {
        id: row.get("id"),
        username: row.get("username"),
        email: row.get("email"),
        role: row.get("role"),
        address: row.get("address"),
        phone: row.get("phone"),
        blacklisted: row.get("blacklisted"),
    }
}

async fn get_profile(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<UserProfileDto>, ApiError> {
    let auth = resolve_auth_user(&state, &headers).await?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let row = sqlx::query(
        "SELECT id, username, email, role, address, phone, blacklisted FROM users WHERE id = $1",
    )
    .bind(auth.id)
    .fetch_optional(&pool)
    .await
    .map_err(|_| ApiError::Internal)?
    .ok_or_else(|| ApiError::Unauthorized("User not found".to_string()))?;
    Ok(Json(row_to_dto(&row)))
}

async fn update_profile(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<UpdateProfileRequest>,
) -> Result<Json<UserProfileDto>, ApiError> {
    let auth = resolve_auth_user(&state, &headers).await?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let row = sqlx::query(
        "UPDATE users SET address = $1, phone = $2 WHERE id = $3 \
         RETURNING id, username, email, role, address, phone, blacklisted",
    )
    .bind(req.address)
    .bind(req.phone)
    .bind(auth.id)
    .fetch_optional(&pool)
    .await
    .map_err(|_| ApiError::Internal)?
    .ok_or_else(|| ApiError::NotFound("User not found".to_string()))?;
    Ok(Json(row_to_dto(&row)))
}

async fn get_user_by_username(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(username): Path<String>,
) -> Result<Json<UserProfileDto>, ApiError> {
    let auth = resolve_auth_user(&state, &headers).await?;
    if auth.username != username && !auth.role.is_admin() {
        return Err(ApiError::Forbidden("insufficient permissions".to_string()));
    }
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let row = sqlx::query(
        "SELECT id, username, email, role, address, phone, blacklisted FROM users WHERE username = $1",
    )
    .bind(&username)
    .fetch_optional(&pool)
    .await
    .map_err(|_| ApiError::Internal)?
    .ok_or_else(|| ApiError::NotFound("User not found".to_string()))?;
    Ok(Json(row_to_dto(&row)))
}

async fn blacklist_user_delete(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(username): Path<String>,
) -> Result<StatusCode, ApiError> {
    let auth = resolve_auth_user(&state, &headers).await?;
    auth.require_admin()?;
    set_blacklist(&state, &username, true).await
}

async fn update_blacklist(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(username): Path<String>,
    Json(req): Json<BlacklistUpdateRequest>,
) -> Result<StatusCode, ApiError> {
    let auth = resolve_auth_user(&state, &headers).await?;
    auth.require_admin()?;
    let blacklisted = req
        .blacklisted
        .ok_or_else(|| ApiError::BadRequest("blacklisted field is required".to_string()))?;
    set_blacklist(&state, &username, blacklisted).await
}

async fn set_blacklist(
    state: &AppState,
    username: &str,
    blacklisted: bool,
) -> Result<StatusCode, ApiError> {
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let result = sqlx::query("UPDATE users SET blacklisted = $1 WHERE username = $2")
        .bind(blacklisted)
        .bind(username)
        .execute(&pool)
        .await
        .map_err(|_| ApiError::Internal)?;
    if result.rows_affected() == 0 {
        return Err(ApiError::NotFound("User not found".to_string()));
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn create_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateUserRequest>,
) -> Result<Json<UserProfileDto>, ApiError> {
    let auth = resolve_auth_user(&state, &headers).await?;
    auth.require_admin()?;
    let role_str = req.role.as_deref().unwrap_or("USER");
    let role =
        Role::parse(role_str).ok_or_else(|| ApiError::BadRequest("Invalid role".to_string()))?;
    if req.username.trim().len() < 3 || req.password.len() < 8 {
        return Err(ApiError::BadRequest(
            "Invalid username or password".to_string(),
        ));
    }
    let email = req.email.trim().to_ascii_lowercase();
    if !crate::routes::auth::is_valid_email(&email) {
        return Err(ApiError::BadRequest("Invalid email address".to_string()));
    }
    let hashed = hash_password(&req.password).map_err(|_| ApiError::Internal)?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let row = sqlx::query(
        "INSERT INTO users (username, email, password, role, address, phone, email_verified, blacklisted) \
         VALUES ($1, $2, $3, $4, $5, $6, FALSE, FALSE) \
         RETURNING id, username, email, role, address, phone, blacklisted",
    )
    .bind(req.username.trim())
    .bind(&email)
    .bind(hashed)
    .bind(role.as_str())
    .bind(req.address)
    .bind(req.phone)
    .fetch_one(&pool)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "admin create_user failed");
        ApiError::BadRequest("Could not create user".to_string())
    })?;
    Ok(Json(row_to_dto(&row)))
}
