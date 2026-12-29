use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post, put},
    Json, Router,
};
use serde::{Deserialize, Serialize};

use crate::{
    auth::{hash_password, resolve_auth_user, Role},
    dao::models::UserRecord,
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

impl From<UserRecord> for UserProfileDto {
    fn from(u: UserRecord) -> Self {
        Self {
            id: u.id,
            username: u.username,
            email: u.email,
            role: u.role,
            address: u.address,
            phone: u.phone,
            blacklisted: u.blacklisted,
        }
    }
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

async fn get_profile(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<UserProfileDto>, ApiError> {
    let auth = resolve_auth_user(&state, &headers).await?;
    let user = state
        .dao
        .find_user_by_id(auth.id)
        .await?
        .ok_or_else(|| ApiError::Unauthorized("User not found".to_string()))?;
    Ok(Json(user.into()))
}

async fn update_profile(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<UpdateProfileRequest>,
) -> Result<Json<UserProfileDto>, ApiError> {
    let auth = resolve_auth_user(&state, &headers).await?;
    let user = state
        .dao
        .update_user_profile(auth.id, req.address, req.phone)
        .await?
        .ok_or_else(|| ApiError::NotFound("User not found".to_string()))?;
    Ok(Json(user.into()))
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
    let user = state
        .dao
        .find_user_by_username(&username)
        .await?
        .ok_or_else(|| ApiError::NotFound("User not found".to_string()))?;
    Ok(Json(user.into()))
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
    let updated = state
        .dao
        .set_user_blacklisted(username, blacklisted)
        .await?;
    if !updated {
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
    let created = state
        .dao
        .create_user(UserRecord {
            id: 0,
            username: req.username.trim().to_string(),
            email,
            password: hashed,
            role: role.as_str().to_string(),
            address: req.address,
            phone: req.phone,
            email_verified: false,
            blacklisted: false,
        })
        .await?;
    Ok(Json(created.into()))
}
