use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post, put},
    Json, Router,
};
use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::Row;

use crate::{auth::resolve_auth_user, error::ApiError, state::AppState};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CouponDto {
    pub id: i64,
    pub code: String,
    pub discount_percent: f64,
    pub active: bool,
    pub expires_at: Option<NaiveDateTime>,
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

fn map_coupon(row: &sqlx::postgres::PgRow) -> CouponDto {
    CouponDto {
        id: row.get("id"),
        code: row.get("code"),
        discount_percent: row.get("discount_percent"),
        active: row.get("active"),
        expires_at: row.get("expires_at"),
    }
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

fn validate_coupon_input(input: &CouponInput) -> Result<(String, f64, bool), ApiError> {
    let code = validate_code(input.code.as_deref())?;
    let discount = input.discount_percent.unwrap_or(0.0);
    if !discount.is_finite() || discount <= 0.0 || discount > 100.0 {
        return Err(ApiError::BadRequest(
            "discountPercent must be greater than 0 and at most 100".to_string(),
        ));
    }
    Ok((code, discount, input.active.unwrap_or(true)))
}

async fn validate_coupon(
    State(state): State<AppState>,
    Json(req): Json<CouponValidationRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let code = validate_code(req.code.as_deref())?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let row = sqlx::query(
        "SELECT code, discount_percent FROM coupons \
         WHERE LOWER(code) = LOWER($1) AND active = TRUE \
           AND (expires_at IS NULL OR expires_at >= CURRENT_TIMESTAMP)",
    )
    .bind(&code)
    .fetch_optional(&pool)
    .await
    .map_err(|_| ApiError::Internal)?
    .ok_or_else(|| ApiError::NotFound("Coupon is invalid, inactive, or expired".to_string()))?;

    let saved_code: String = row.get("code");
    let discount: f64 = row.get("discount_percent");
    Ok(Json(json!({
        "code": saved_code,
        "discountPercent": discount,
    })))
}

async fn list_coupons(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<CouponDto>>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_admin()?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let rows = sqlx::query(
        "SELECT id, code, discount_percent, active, expires_at FROM coupons ORDER BY id ASC",
    )
    .fetch_all(&pool)
    .await
    .map_err(|_| ApiError::Internal)?;
    Ok(Json(rows.iter().map(map_coupon).collect()))
}

async fn create_coupon(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<CouponInput>,
) -> Result<(StatusCode, Json<CouponDto>), ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_admin()?;
    let (code, discount, active) = validate_coupon_input(&input)?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;

    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM coupons WHERE LOWER(code) = LOWER($1))")
            .bind(&code)
            .fetch_one(&pool)
            .await
            .map_err(|_| ApiError::Internal)?;
    if exists {
        return Err(ApiError::BadRequest(
            "Coupon code already exists".to_string(),
        ));
    }

    let row = sqlx::query(
        "INSERT INTO coupons (code, discount_percent, active, expires_at) \
         VALUES ($1, $2, $3, $4) \
         RETURNING id, code, discount_percent, active, expires_at",
    )
    .bind(&code)
    .bind(discount)
    .bind(active)
    .bind(input.expires_at)
    .fetch_one(&pool)
    .await
    .map_err(|_| ApiError::BadRequest("Unable to create coupon".to_string()))?;

    Ok((StatusCode::CREATED, Json(map_coupon(&row))))
}

async fn update_coupon(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(input): Json<CouponInput>,
) -> Result<Json<CouponDto>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_admin()?;
    let (code, discount, active) = validate_coupon_input(&input)?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;

    let row = sqlx::query(
        "UPDATE coupons SET code = $2, discount_percent = $3, active = $4, expires_at = $5 \
         WHERE id = $1 \
         RETURNING id, code, discount_percent, active, expires_at",
    )
    .bind(id)
    .bind(&code)
    .bind(discount)
    .bind(active)
    .bind(input.expires_at)
    .fetch_optional(&pool)
    .await
    .map_err(|_| ApiError::BadRequest("Unable to update coupon".to_string()))?
    .ok_or_else(|| ApiError::NotFound("Coupon not found".to_string()))?;

    Ok(Json(map_coupon(&row)))
}

async fn delete_coupon(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_admin()?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let res = sqlx::query("DELETE FROM coupons WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .map_err(|_| ApiError::Internal)?;
    if res.rows_affected() == 0 {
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
