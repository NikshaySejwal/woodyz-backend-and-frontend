use axum::{
    extract::{Path, Query, State},
    http::HeaderMap,
    response::{IntoResponse, Response},
    routing::{get, post, put},
    Json, Router,
};
use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use std::collections::HashMap;

use crate::{
    auth::{extract_token, resolve_auth_user},
    error::ApiError,
    pagination::{ApiPageResponse, PageRequest, MAX_PAGE_SIZE},
    state::AppState,
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SupportTicketDto {
    pub id: i64,
    pub user_id: Option<i64>,
    pub username: Option<String>,
    pub subject: Option<String>,
    pub message: Option<String>,
    pub status: String,
    pub created_at: NaiveDateTime,
}

#[derive(Debug, Deserialize)]
pub struct TicketListQuery {
    pub status: Option<String>,
    pub page: Option<i64>,
    pub size: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct CreateTicketRequest {
    pub subject: Option<String>,
    pub message: Option<String>,
    pub website: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/support", get(list_tickets).post(create_ticket))
        .route("/api/support/", get(list_tickets).post(create_ticket))
        .route("/api/support/user", get(list_user_tickets))
        .route("/api/support/{id}", get(get_ticket_by_id))
        .route("/api/support/{id}/status", put(update_ticket_status))
        .route("/api/support/{id}/message", post(add_ticket_message))
}

fn decrypt_optional(state: &AppState, value: Option<String>) -> Result<Option<String>, ApiError> {
    match value {
        Some(v) if !v.is_empty() => state
            .cipher
            .decrypt(&v)
            .map(Some)
            .map_err(|_| ApiError::Internal),
        other => Ok(other),
    }
}

fn map_ticket(state: &AppState, row: &sqlx::postgres::PgRow) -> Result<SupportTicketDto, ApiError> {
    let raw_msg: Option<String> = row.get("message");
    Ok(SupportTicketDto {
        id: row.get("id"),
        user_id: row.get("user_id"),
        username: row.get("username"),
        subject: row.get("subject"),
        message: decrypt_optional(state, raw_msg)?,
        status: row.get("status"),
        created_at: row.get("created_at"),
    })
}

fn validate_ticket_input(req: &CreateTicketRequest) -> Result<(String, String), ApiError> {
    if req
        .website
        .as_deref()
        .map(|w| !w.trim().is_empty())
        .unwrap_or(false)
    {
        return Err(ApiError::BadRequest("Invalid submission".to_string()));
    }
    let subject = req.subject.as_deref().unwrap_or("").trim();
    let message = req.message.as_deref().unwrap_or("").trim();
    if subject.is_empty() || subject.len() > 200 || message.is_empty() || message.len() > 2000 {
        return Err(ApiError::BadRequest(
            "subject (1-200) and message (1-2000) are required".to_string(),
        ));
    }
    Ok((subject.to_string(), message.to_string()))
}

async fn list_tickets(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<TicketListQuery>,
) -> Result<Response, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_admin()?;
    let status_filter = query
        .status
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("All"))
        .map(ToString::to_string);
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;

    if let Some(page) = query.page {
        let page_req = PageRequest::validate(page, query.size.unwrap_or(25))?;
        let total: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM support_tickets WHERE ($1::text IS NULL OR status = $1)",
        )
        .bind(&status_filter)
        .fetch_one(&pool)
        .await
        .map_err(|_| ApiError::Internal)?;
        let rows = sqlx::query(
            "SELECT id, user_id, username, subject, message, status, created_at \
             FROM support_tickets WHERE ($1::text IS NULL OR status = $1) \
             ORDER BY id ASC LIMIT $2 OFFSET $3",
        )
        .bind(&status_filter)
        .bind(page_req.size)
        .bind(page_req.offset())
        .fetch_all(&pool)
        .await
        .map_err(|_| ApiError::Internal)?;
        let items: Vec<SupportTicketDto> = rows
            .iter()
            .map(|r| map_ticket(&state, r))
            .collect::<Result<_, _>>()?;
        return Ok(Json(ApiPageResponse::new(items, page_req, total)).into_response());
    }

    let rows = sqlx::query(
        "SELECT id, user_id, username, subject, message, status, created_at \
         FROM support_tickets ORDER BY id ASC LIMIT $1",
    )
    .bind(MAX_PAGE_SIZE)
    .fetch_all(&pool)
    .await
    .map_err(|_| ApiError::Internal)?;
    let items: Vec<SupportTicketDto> = rows
        .iter()
        .map(|r| map_ticket(&state, r))
        .collect::<Result<_, _>>()?;
    Ok(Json(items).into_response())
}

async fn list_user_tickets(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<TicketListQuery>,
) -> Result<Response, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;

    if let Some(page) = query.page {
        let page_req = PageRequest::validate(page, query.size.unwrap_or(20))?;
        let total: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM support_tickets WHERE user_id = $1")
                .bind(actor.id)
                .fetch_one(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
        let rows = sqlx::query(
            "SELECT id, user_id, username, subject, message, status, created_at \
             FROM support_tickets WHERE user_id = $1 ORDER BY id ASC LIMIT $2 OFFSET $3",
        )
        .bind(actor.id)
        .bind(page_req.size)
        .bind(page_req.offset())
        .fetch_all(&pool)
        .await
        .map_err(|_| ApiError::Internal)?;
        let items: Vec<SupportTicketDto> = rows
            .iter()
            .map(|r| map_ticket(&state, r))
            .collect::<Result<_, _>>()?;
        return Ok(Json(ApiPageResponse::new(items, page_req, total)).into_response());
    }

    let rows = sqlx::query(
        "SELECT id, user_id, username, subject, message, status, created_at \
         FROM support_tickets WHERE user_id = $1 ORDER BY id ASC LIMIT $2",
    )
    .bind(actor.id)
    .bind(MAX_PAGE_SIZE)
    .fetch_all(&pool)
    .await
    .map_err(|_| ApiError::Internal)?;
    let items: Vec<SupportTicketDto> = rows
        .iter()
        .map(|r| map_ticket(&state, r))
        .collect::<Result<_, _>>()?;
    Ok(Json(items).into_response())
}

async fn get_ticket_by_id(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<Json<SupportTicketDto>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let row = sqlx::query(
        "SELECT id, user_id, username, subject, message, status, created_at \
         FROM support_tickets WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(&pool)
    .await
    .map_err(|_| ApiError::Internal)?
    .ok_or_else(|| ApiError::NotFound("Support ticket not found".to_string()))?;

    let ticket = map_ticket(&state, &row)?;
    if ticket.user_id != Some(actor.id) {
        return Err(ApiError::Forbidden("insufficient permissions".to_string()));
    }
    Ok(Json(ticket))
}

async fn create_ticket(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateTicketRequest>,
) -> Result<Json<SupportTicketDto>, ApiError> {
    let (subject, message) = validate_ticket_input(&req)?;
    let (user_id, username) = if extract_token(&headers).is_some() {
        match resolve_auth_user(&state, &headers).await {
            Ok(user) => (Some(user.id), user.username),
            Err(_) => (None, "Guest Explorer".to_string()),
        }
    } else {
        (None, "Guest Explorer".to_string())
    };
    let encrypted = state
        .cipher
        .encrypt(&message)
        .map_err(|_| ApiError::Internal)?;

    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let row = sqlx::query(
        "INSERT INTO support_tickets (user_id, username, subject, message, status) \
         VALUES ($1, $2, $3, $4, 'Open') \
         RETURNING id, user_id, username, subject, message, status, created_at",
    )
    .bind(user_id)
    .bind(&username)
    .bind(&subject)
    .bind(&encrypted)
    .fetch_one(&pool)
    .await
    .map_err(|_| ApiError::Internal)?;

    Ok(Json(map_ticket(&state, &row)?))
}

async fn update_ticket_status(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    body: String,
) -> Result<Json<SupportTicketDto>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_admin()?;
    let status = body.trim().trim_matches('"').trim().to_string();
    if status.is_empty() || status.len() > 32 {
        return Err(ApiError::BadRequest("Invalid status".to_string()));
    }
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let row = sqlx::query(
        "UPDATE support_tickets SET status = $2 WHERE id = $1 \
         RETURNING id, user_id, username, subject, message, status, created_at",
    )
    .bind(id)
    .bind(&status)
    .fetch_optional(&pool)
    .await
    .map_err(|_| ApiError::Internal)?
    .ok_or_else(|| ApiError::NotFound("Support ticket not found".to_string()))?;

    Ok(Json(map_ticket(&state, &row)?))
}

async fn add_ticket_message(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    body: Option<Json<HashMap<String, String>>>,
) -> Result<Json<SupportTicketDto>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_admin()?;
    let Some(Json(map)) = body else {
        return Err(ApiError::NotFound("Support ticket not found".to_string()));
    };
    let reply = map.get("message").map(String::as_str).unwrap_or("").trim();

    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let existing = sqlx::query(
        "SELECT id, user_id, username, subject, message, status, created_at \
         FROM support_tickets WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(&pool)
    .await
    .map_err(|_| ApiError::Internal)?
    .ok_or_else(|| ApiError::NotFound("Support ticket not found".to_string()))?;

    if reply.is_empty() {
        return Ok(Json(map_ticket(&state, &existing)?));
    }

    let current_msg = decrypt_optional(&state, existing.get("message"))?.unwrap_or_default();
    let combined = if current_msg.is_empty() {
        reply.to_string()
    } else {
        format!("{current_msg}\n---\n{reply}")
    };
    let encrypted = state
        .cipher
        .encrypt(&combined)
        .map_err(|_| ApiError::Internal)?;

    let row = sqlx::query(
        "UPDATE support_tickets SET message = $2 WHERE id = $1 \
         RETURNING id, user_id, username, subject, message, status, created_at",
    )
    .bind(id)
    .bind(&encrypted)
    .fetch_one(&pool)
    .await
    .map_err(|_| ApiError::Internal)?;

    Ok(Json(map_ticket(&state, &row)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_ticket_subject_message_and_honeypot() {
        let ok = CreateTicketRequest {
            subject: Some("Order question".to_string()),
            message: Some("When will it ship?".to_string()),
            website: None,
        };
        assert!(validate_ticket_input(&ok).is_ok());

        let bot = CreateTicketRequest {
            subject: Some("Spam".to_string()),
            message: Some("Buy now".to_string()),
            website: Some("https://spam.example".to_string()),
        };
        assert!(validate_ticket_input(&bot).is_err());

        let empty = CreateTicketRequest {
            subject: Some("   ".to_string()),
            message: Some("Hi".to_string()),
            website: None,
        };
        assert!(validate_ticket_input(&empty).is_err());
    }
}
