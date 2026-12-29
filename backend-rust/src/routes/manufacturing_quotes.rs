use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post, put},
    Json, Router,
};
use chrono::{NaiveDate, NaiveDateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::{
    auth::{resolve_auth_user, Role},
    dao::{manufacturing::NewQuoteInput, models::MfgQuoteRecord},
    error::ApiError,
    state::AppState,
};

const PIPELINE: &[&str] = &["NEW", "CONTACTED", "QUALIFIED", "ESTIMATE_SENT"];
const QUOTE_READ_ROLES: &[Role] = &[
    Role::Admin,
    Role::SuperAdmin,
    Role::Manufacturing,
    Role::Sales,
    Role::ReadOnly,
];
const QUOTE_WRITE_ROLES: &[Role] = &[
    Role::Admin,
    Role::SuperAdmin,
    Role::Manufacturing,
    Role::Sales,
];

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuoteCreateRequest {
    pub name: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub company: Option<String>,
    pub product_type: Option<String>,
    pub quantity: Option<i32>,
    pub required_delivery_date: Option<NaiveDate>,
    pub material_preference: Option<String>,
    pub process_preference: Option<String>,
    pub message: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuoteAdminUpdateRequest {
    pub status: Option<String>,
    pub assigned_owner: Option<String>,
    pub next_follow_up_date: Option<NaiveDate>,
    pub internal_notes: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuoteSubmissionResponseDto {
    pub id: i64,
    pub status: String,
    pub created_at: NaiveDateTime,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuoteResponseDto {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub phone: String,
    pub company: Option<String>,
    pub product_type: String,
    pub quantity: i32,
    pub required_delivery_date: Option<NaiveDate>,
    pub material_preference: Option<String>,
    pub process_preference: Option<String>,
    pub message: String,
    pub status: String,
    pub created_at: NaiveDateTime,
    pub assigned_owner: Option<String>,
    pub next_follow_up_date: Option<NaiveDate>,
    pub internal_notes: Option<String>,
}

impl From<MfgQuoteRecord> for QuoteResponseDto {
    fn from(r: MfgQuoteRecord) -> Self {
        Self {
            id: r.id,
            name: r.name,
            email: r.email,
            phone: r.phone,
            company: r.company,
            product_type: r.product_type,
            quantity: r.quantity,
            required_delivery_date: r.required_delivery_date,
            material_preference: r.material_preference,
            process_preference: r.process_preference,
            message: r.message,
            status: r.status,
            created_at: r.created_at,
            assigned_owner: r.assigned_owner,
            next_follow_up_date: r.next_follow_up_date,
            internal_notes: r.internal_notes,
        }
    }
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/manufacturing/quotes", post(create_public_quote))
        .route(
            "/api/manufacturing/quotes/admin",
            get(get_legacy_admin_quotes),
        )
        .route(
            "/api/admin/manufacturing/quotes",
            get(get_admin_quotes).post(create_admin_quote),
        )
        .route(
            "/api/admin/manufacturing/quotes/{id}",
            put(update_admin_quote),
        )
}

fn trim_non_empty(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
}

fn is_valid_phone(phone: &str) -> bool {
    (7..=30).contains(&phone.len())
        && phone
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'+' | b'(' | b')' | b' ' | b'.' | b'-'))
}

fn is_valid_email(email: &str) -> bool {
    if email.len() > 254 || email.contains(char::is_whitespace) {
        return false;
    }
    let Some((local, domain)) = email.split_once('@') else {
        return false;
    };
    !local.is_empty() && domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.')
}

pub fn is_valid_quote_transition(current: &str, next: &str) -> bool {
    if matches!(current, "WON" | "LOST") {
        return false;
    }
    let Some(cur_idx) = PIPELINE.iter().position(|s| *s == current) else {
        return false;
    };
    if next == "LOST" {
        return true;
    }
    if next == "WON" {
        return current == "ESTIMATE_SENT";
    }
    let Some(next_idx) = PIPELINE.iter().position(|s| *s == next) else {
        return false;
    };
    next_idx == cur_idx || next_idx == cur_idx + 1
}

fn validate_quote(req: &QuoteCreateRequest, today: NaiveDate) -> Result<NewQuoteInput, ApiError> {
    let name = trim_non_empty(req.name.as_deref())
        .filter(|s| s.len() <= 120)
        .ok_or_else(|| ApiError::BadRequest("name is required (max 120 chars)".to_string()))?;
    let email = trim_non_empty(req.email.as_deref())
        .filter(|s| is_valid_email(s))
        .ok_or_else(|| ApiError::BadRequest("valid email is required".to_string()))?;
    let phone = trim_non_empty(req.phone.as_deref())
        .filter(|s| is_valid_phone(s))
        .ok_or_else(|| {
            ApiError::BadRequest("phone must contain valid phone characters".to_string())
        })?;
    let company = trim_non_empty(req.company.as_deref());
    if company.as_deref().map(str::len).unwrap_or(0) > 160 {
        return Err(ApiError::BadRequest(
            "company exceeds 160 chars".to_string(),
        ));
    }
    let product_type = trim_non_empty(req.product_type.as_deref())
        .filter(|s| s.len() <= 120)
        .ok_or_else(|| {
            ApiError::BadRequest("productType is required (max 120 chars)".to_string())
        })?;
    let quantity = req
        .quantity
        .filter(|q| (1..=1_000_000).contains(q))
        .ok_or_else(|| {
            ApiError::BadRequest("quantity must be between 1 and 1000000".to_string())
        })?;
    if let Some(date) = req.required_delivery_date {
        if date < today {
            return Err(ApiError::BadRequest(
                "requiredDeliveryDate cannot be in the past".to_string(),
            ));
        }
    }
    let material_preference = trim_non_empty(req.material_preference.as_deref());
    if material_preference.as_deref().map(str::len).unwrap_or(0) > 120 {
        return Err(ApiError::BadRequest(
            "materialPreference exceeds 120 chars".to_string(),
        ));
    }
    let process_preference = trim_non_empty(req.process_preference.as_deref());
    if process_preference.as_deref().map(str::len).unwrap_or(0) > 120 {
        return Err(ApiError::BadRequest(
            "processPreference exceeds 120 chars".to_string(),
        ));
    }
    let message = trim_non_empty(req.message.as_deref())
        .filter(|s| (10..=5000).contains(&s.len()))
        .ok_or_else(|| ApiError::BadRequest("message must be 10 to 5000 characters".to_string()))?;

    Ok(NewQuoteInput {
        name,
        email,
        phone,
        company,
        product_type,
        quantity,
        required_delivery_date: req.required_delivery_date,
        material_preference,
        process_preference,
        message,
    })
}

async fn insert_quote(
    state: &AppState,
    req: &QuoteCreateRequest,
) -> Result<QuoteResponseDto, ApiError> {
    let q = validate_quote(req, Utc::now().date_naive())?;
    Ok(state.dao.create_mfg_quote(q).await?.into())
}

async fn fetch_latest_quotes(state: &AppState) -> Result<Vec<QuoteResponseDto>, ApiError> {
    Ok(state
        .dao
        .list_latest_mfg_quotes(50)
        .await?
        .into_iter()
        .map(Into::into)
        .collect())
}

async fn create_public_quote(
    State(state): State<AppState>,
    Json(req): Json<QuoteCreateRequest>,
) -> Result<(StatusCode, Json<QuoteSubmissionResponseDto>), ApiError> {
    let created = insert_quote(&state, &req).await?;
    Ok((
        StatusCode::CREATED,
        Json(QuoteSubmissionResponseDto {
            id: created.id,
            status: created.status,
            created_at: created.created_at,
        }),
    ))
}

async fn get_legacy_admin_quotes(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<QuoteResponseDto>>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_admin()?;
    Ok(Json(fetch_latest_quotes(&state).await?))
}

async fn get_admin_quotes(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<QuoteResponseDto>>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(QUOTE_READ_ROLES)?;
    Ok(Json(fetch_latest_quotes(&state).await?))
}

async fn create_admin_quote(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<QuoteCreateRequest>,
) -> Result<(StatusCode, Json<QuoteResponseDto>), ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(QUOTE_WRITE_ROLES)?;
    Ok((StatusCode::CREATED, Json(insert_quote(&state, &req).await?)))
}

async fn update_admin_quote(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(update): Json<QuoteAdminUpdateRequest>,
) -> Result<Json<QuoteResponseDto>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(QUOTE_WRITE_ROLES)?;

    let next_status = trim_non_empty(update.status.as_deref())
        .map(|s| s.to_ascii_uppercase())
        .ok_or_else(|| ApiError::BadRequest("status is required".to_string()))?;
    let owner = trim_non_empty(update.assigned_owner.as_deref());
    if owner.as_deref().map(str::len).unwrap_or(0) > 80 {
        return Err(ApiError::BadRequest(
            "assignedOwner exceeds 80 chars".to_string(),
        ));
    }
    let notes = trim_non_empty(update.internal_notes.as_deref());
    if notes.as_deref().map(str::len).unwrap_or(0) > 5000 {
        return Err(ApiError::BadRequest(
            "internalNotes exceeds 5000 chars".to_string(),
        ));
    }

    let current = state
        .dao
        .get_mfg_quote(id)
        .await?
        .ok_or_else(|| ApiError::NotFound("Quote not found".to_string()))?;
    if !is_valid_quote_transition(&current.status, &next_status) {
        return Err(ApiError::BadRequest(
            "Invalid quote status transition".to_string(),
        ));
    }
    if let Some(assignee_name) = owner.as_deref() {
        let valid_assignee = state
            .dao
            .find_user_by_username(assignee_name)
            .await?
            .and_then(|u| Role::parse(&u.role))
            .map(|r| r.has_any(QUOTE_WRITE_ROLES))
            .unwrap_or(false);
        if !valid_assignee {
            return Err(ApiError::BadRequest(
                "Assigned owner must be an authorized staff account".to_string(),
            ));
        }
    }

    let updated = state
        .dao
        .update_mfg_quote(
            id,
            &next_status,
            owner.as_deref(),
            update.next_follow_up_date,
            notes.as_deref(),
        )
        .await?;
    Ok(Json(updated.into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_quote_pipeline_transitions() {
        assert!(is_valid_quote_transition("NEW", "NEW"));
        assert!(is_valid_quote_transition("NEW", "CONTACTED"));
        assert!(!is_valid_quote_transition("NEW", "QUALIFIED"));
        assert!(!is_valid_quote_transition("CONTACTED", "WON"));
        assert!(is_valid_quote_transition("ESTIMATE_SENT", "WON"));
        assert!(is_valid_quote_transition("NEW", "LOST"));
        assert!(!is_valid_quote_transition("WON", "LOST"));
        assert!(!is_valid_quote_transition("LOST", "NEW"));
    }

    #[test]
    fn validates_quote_payload() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 30).unwrap();
        let ok = QuoteCreateRequest {
            name: Some("Alice".to_string()),
            email: Some("alice@example.com".to_string()),
            phone: Some("+91 98765-43210".to_string()),
            company: Some("Wood Co".to_string()),
            product_type: Some("Plaques".to_string()),
            quantity: Some(50),
            required_delivery_date: Some(today),
            material_preference: None,
            process_preference: None,
            message: Some("Need 50 engraved walnut plaques.".to_string()),
        };
        assert!(validate_quote(&ok, today).is_ok());
        assert!(validate_quote(&ok, today.succ_opt().unwrap()).is_err());
    }
}
