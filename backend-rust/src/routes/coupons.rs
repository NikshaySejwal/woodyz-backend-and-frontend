use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post, put},
    Json, Router,
};
use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{auth::resolve_auth_user, dao::models::CouponRecord, error::ApiError, state::AppState};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CouponDto {
    pub id: i64,
    pub code: String,
    pub discount_percent: f64,
    pub active: bool,
    pub expires_at: Option<NaiveDateTime>,
}

impl From<CouponRecord> for CouponDto {
    fn from(c: CouponRecord) -> Self {
        Self {
            id: c.id,
            code: c.code,
            discount_percent: c.discount_percent,
            active: c.active,
            expires_at: c.expires_at,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct CouponValidationRequest {
    pub code: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CouponInput {
    pub code: Option<String>,
    pub discount_percent: Option<f64>,
    pub active: Option<bool>,
    pub expires_at: Option<NaiveDateTime>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/coupons/validate", post(validate_coupon))
        .route("/api/coupons", get(list_coupons).post(create_coupon))
        .route("/api/coupons/", post(create_coupon))
        .route(
            "/api/coupons/{id}",
            put(update_coupon).delete(delete_coupon),
        )
}

fn validate_code(raw: Option<&str>) -> Result<String, ApiError> {
    let trimmed = raw.unwrap_or("").trim();
    if trimmed.is_empty() || trimmed.len() > 80 {
        return Err(ApiError::BadRequest(
            "Coupon code must be between 1 and 80 characters".to_string(),
        ));
    }
    Ok(trimmed.to_string())
}

fn validate_coupon_input(input: &CouponInput) -> Result<CouponRecord, ApiError> {
    let code = validate_code(input.code.as_deref())?;
    let discount = input.discount_percent.unwrap_or(0.0);
    if !discount.is_finite() || discount <= 0.0 || discount > 100.0 {
        return Err(ApiError::BadRequest(
            "discountPercent must be greater than 0 and at most 100".to_string(),
        ));
    }
    Ok(CouponRecord {
        id: 0,
        code,
        discount_percent: discount,
        active: input.active.unwrap_or(true),
        expires_at: input.expires_at,
    })
}

async fn validate_coupon(
    State(state): State<AppState>,
    Json(req): Json<CouponValidationRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let code = validate_code(req.code.as_deref())?;
    let coupon = state
        .dao
        .find_valid_coupon_by_code(&code)
        .await?
        .ok_or_else(|| ApiError::NotFound("Coupon is invalid, inactive, or expired".to_string()))?;
    Ok(Json(json!({
        "code": coupon.code,
        "discountPercent": coupon.discount_percent,
    })))
}

async fn list_coupons(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<CouponDto>>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_admin()?;
    let rows = state.dao.list_coupons().await?;
    Ok(Json(rows.into_iter().map(Into::into).collect()))
}

async fn create_coupon(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<CouponInput>,
) -> Result<(StatusCode, Json<CouponDto>), ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_admin()?;
    let record = validate_coupon_input(&input)?;
    let created = state.dao.create_coupon(record).await?;
    Ok((StatusCode::CREATED, Json(created.into())))
}

async fn update_coupon(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(input): Json<CouponInput>,
) -> Result<Json<CouponDto>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_admin()?;
    let mut record = validate_coupon_input(&input)?;
    record.id = id;
    let updated = state
        .dao
        .update_coupon(record)
        .await?
        .ok_or_else(|| ApiError::NotFound("Coupon not found".to_string()))?;
    Ok(Json(updated.into()))
}

async fn delete_coupon(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_admin()?;
    if !state.dao.delete_coupon(id).await? {
        return Err(ApiError::NotFound("Coupon not found".to_string()));
    }
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_coupon_code_and_discount_bounds() {
        assert_eq!(validate_code(Some("  WELCOME15 ")).unwrap(), "WELCOME15");
        assert!(validate_code(Some("   ")).is_err());
        assert!(validate_code(Some(&"A".repeat(81))).is_err());

        let valid = CouponInput {
            code: Some("SAVE20".to_string()),
            discount_percent: Some(20.0),
            active: Some(true),
            expires_at: None,
        };
        assert!(validate_coupon_input(&valid).is_ok());

        let mut zero = CouponInput {
            code: Some("BAD".to_string()),
            discount_percent: Some(0.0),
            active: None,
            expires_at: None,
        };
        assert!(validate_coupon_input(&zero).is_err());
        zero.discount_percent = Some(100.1);
        assert!(validate_coupon_input(&zero).is_err());
    }
}
