use axum::{
    extract::{Path, Query, State},
    http::HeaderMap,
    routing::{get, post, put},
    Json, Router,
};
use chrono::{NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize};
use sqlx::Row;

use crate::{
    auth::{resolve_auth_user, AuthUser},
    db::{is_sqlx_occ_retryable, retry_occ, DEFAULT_OCC_MAX_ATTEMPTS},
    error::ApiError,
    pagination::{ApiPageResponse, PageRequest, MAX_PAGE_SIZE},
    state::AppState,
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrderDto {
    pub id: i64,
    pub user_id: Option<i64>,
    pub total_amount: f64,
    pub status: String,
    pub customer_email: Option<String>,
    pub coupon_code: Option<String>,
    pub payment_intent_id: Option<String>,
    pub delivery_address: Option<String>,
    pub estimated_delivery_date: Option<NaiveDate>,
    pub expected_delivery_time: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrderStatusHistoryDto {
    pub id: i64,
    pub order_id: i64,
    pub status: String,
    pub message: Option<String>,
    pub updated_at: NaiveDateTime,
}

#[derive(Debug, Deserialize)]
pub struct OrderListQuery {
    pub page: Option<i64>,
    pub size: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckoutItem {
    pub product_id: Option<i64>,
    pub quantity: Option<i32>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateOrderRequest {
    pub delivery_address: Option<String>,
    pub coupon_code: Option<String>,
    pub payment_intent_id: Option<String>,
    pub items: Option<Vec<CheckoutItem>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrderStatusUpdate {
    pub status: Option<String>,
    pub estimated_delivery_date: Option<String>,
    pub expected_delivery_time: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/orders", get(list_orders).post(create_order))
        .route("/api/orders/", post(create_order))
        .route("/api/orders/{id}", get(get_order_by_id))
        .route("/api/orders/user/{user_id}", get(list_user_orders))
        .route("/api/orders/{id}/history", get(get_order_history))
        .route("/api/orders/{id}/status", put(update_order_status))
}

fn map_order(row: &sqlx::postgres::PgRow) -> OrderDto {
    OrderDto {
        id: row.get("id"),
        user_id: row.get("user_id"),
        total_amount: row.get("total_amount"),
        status: row.get("status"),
        customer_email: row.get("customer_email"),
        coupon_code: row.get("coupon_code"),
        payment_intent_id: row.get("payment_intent_id"),
        delivery_address: row.get("delivery_address"),
        estimated_delivery_date: row.get("estimated_delivery_date"),
        expected_delivery_time: row.get("expected_delivery_time"),
    }
}

fn can_access_order(actor: &AuthUser, order_user_id: Option<i64>) -> bool {
    actor.role.is_admin() || order_user_id == Some(actor.id)
}

fn validate_status_transition(
    actor: &AuthUser,
    current_status: &str,
    requested_status: &str,
) -> Result<(), ApiError> {
    if actor.role.is_admin() {
        return Ok(());
    }
    if requested_status.eq_ignore_ascii_case("CANCELLED")
        && current_status.eq_ignore_ascii_case("Pending")
    {
        Ok(())
    } else {
        Err(ApiError::BadRequest(
            "Customers can only cancel pending orders".to_string(),
        ))
    }
}

async fn list_orders(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<OrderListQuery>,
) -> Result<axum::response::Response, ApiError> {
    use axum::response::IntoResponse;
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_admin()?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;

    if let Some(page) = query.page {
        let page_req = PageRequest::validate(page, query.size.unwrap_or(25))?;
        let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM orders")
            .fetch_one(&pool)
            .await
            .map_err(|_| ApiError::Internal)?;
        let rows = sqlx::query(
            "SELECT id, user_id, total_amount, status, customer_email, coupon_code, \
             payment_intent_id, delivery_address, estimated_delivery_date, expected_delivery_time \
             FROM orders ORDER BY id ASC LIMIT $1 OFFSET $2",
        )
        .bind(page_req.size)
        .bind(page_req.offset())
        .fetch_all(&pool)
        .await
        .map_err(|_| ApiError::Internal)?;
        let items: Vec<OrderDto> = rows.iter().map(map_order).collect();
        return Ok(Json(ApiPageResponse::new(items, page_req, total)).into_response());
    }

    let rows = sqlx::query(
        "SELECT id, user_id, total_amount, status, customer_email, coupon_code, \
         payment_intent_id, delivery_address, estimated_delivery_date, expected_delivery_time \
         FROM orders ORDER BY id ASC LIMIT $1",
    )
    .bind(MAX_PAGE_SIZE)
    .fetch_all(&pool)
    .await
    .map_err(|_| ApiError::Internal)?;
    let items: Vec<OrderDto> = rows.iter().map(map_order).collect();
    Ok(Json(items).into_response())
}

/// Intentionally ignores path `user_id` and returns only the authenticated user's orders
/// (matches Java's safer `OrderController.getUserOrders` behavior).
async fn list_user_orders(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(_user_id): Path<i64>,
    Query(query): Query<OrderListQuery>,
) -> Result<axum::response::Response, ApiError> {
    use axum::response::IntoResponse;
    let actor = resolve_auth_user(&state, &headers).await?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;

    if let Some(page) = query.page {
        let page_req = PageRequest::validate(page, query.size.unwrap_or(20))?;
        let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM orders WHERE user_id = $1")
            .bind(actor.id)
            .fetch_one(&pool)
            .await
            .map_err(|_| ApiError::Internal)?;
        let rows = sqlx::query(
            "SELECT id, user_id, total_amount, status, customer_email, coupon_code, \
             payment_intent_id, delivery_address, estimated_delivery_date, expected_delivery_time \
             FROM orders WHERE user_id = $1 ORDER BY id ASC LIMIT $2 OFFSET $3",
        )
        .bind(actor.id)
        .bind(page_req.size)
        .bind(page_req.offset())
        .fetch_all(&pool)
        .await
        .map_err(|_| ApiError::Internal)?;
        let items: Vec<OrderDto> = rows.iter().map(map_order).collect();
        return Ok(Json(ApiPageResponse::new(items, page_req, total)).into_response());
    }

    let rows = sqlx::query(
        "SELECT id, user_id, total_amount, status, customer_email, coupon_code, \
         payment_intent_id, delivery_address, estimated_delivery_date, expected_delivery_time \
         FROM orders WHERE user_id = $1 ORDER BY id ASC LIMIT $2",
    )
    .bind(actor.id)
    .bind(MAX_PAGE_SIZE)
    .fetch_all(&pool)
    .await
    .map_err(|_| ApiError::Internal)?;
    let items: Vec<OrderDto> = rows.iter().map(map_order).collect();
    Ok(Json(items).into_response())
}

async fn get_order_by_id(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<Json<OrderDto>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let row = sqlx::query(
        "SELECT id, user_id, total_amount, status, customer_email, coupon_code, \
         payment_intent_id, delivery_address, estimated_delivery_date, expected_delivery_time \
         FROM orders WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(&pool)
    .await
    .map_err(|_| ApiError::Internal)?
    .ok_or_else(|| ApiError::NotFound("Order not found".to_string()))?;

    let order = map_order(&row);
    if !can_access_order(&actor, order.user_id) {
        return Err(ApiError::Forbidden("insufficient permissions".to_string()));
    }
    Ok(Json(order))
}

async fn get_order_history(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<Json<Vec<OrderStatusHistoryDto>>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let owner: Option<Option<i64>> = sqlx::query_scalar("SELECT user_id FROM orders WHERE id = $1")
        .bind(id)
        .fetch_optional(&pool)
        .await
        .map_err(|_| ApiError::Internal)?;
    let Some(order_user_id) = owner else {
        return Err(ApiError::NotFound("Order not found".to_string()));
    };
    if !can_access_order(&actor, order_user_id) {
        return Err(ApiError::Forbidden("insufficient permissions".to_string()));
    }

    let rows = sqlx::query(
        "SELECT id, order_id, status, message, updated_at FROM order_status_history \
         WHERE order_id = $1 ORDER BY updated_at ASC, id ASC",
    )
    .bind(id)
    .fetch_all(&pool)
    .await
    .map_err(|_| ApiError::Internal)?;

    let history = rows
        .iter()
        .map(|row| OrderStatusHistoryDto {
            id: row.get("id"),
            order_id: row.get("order_id"),
            status: row.get("status"),
            message: row.get("message"),
            updated_at: row.get("updated_at"),
        })
        .collect();
    Ok(Json(history))
}

/// Commerce is disabled at launch (`APP_COMMERCE_ENABLED=false`). Fails closed with `503`
/// even if toggled on until live Stripe payment verification is configured.
async fn create_order(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateOrderRequest>,
) -> Result<Json<OrderDto>, ApiError> {
    let _actor = resolve_auth_user(&state, &headers).await?;
    if !state.config.commerce_enabled {
        return Err(ApiError::ServiceUnavailable);
    }
    if req.delivery_address.as_deref().unwrap_or("").trim().len() > 500 {
        return Err(ApiError::BadRequest(
            "Delivery address is too long".to_string(),
        ));
    }
    let has_items = req.items.as_ref().map(|v| !v.is_empty()).unwrap_or(false);
    let has_payment = req
        .payment_intent_id
        .as_deref()
        .map(|p| !p.trim().is_empty())
        .unwrap_or(false);
    if !has_items || !has_payment {
        return Err(ApiError::BadRequest(
            "A verified payment and cart items are required".to_string(),
        ));
    }
    Err(ApiError::ServiceUnavailable)
}

async fn update_order_status(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(update): Json<OrderStatusUpdate>,
) -> Result<Json<OrderDto>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    let requested_status = update
        .status
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ApiError::BadRequest("status is required".to_string()))?
        .to_string();
    let parsed_date = match update.estimated_delivery_date.as_deref() {
        Some(raw) if !raw.trim().is_empty() => Some(
            NaiveDate::parse_from_str(raw.trim(), "%Y-%m-%d")
                .map_err(|_| ApiError::BadRequest("Invalid estimatedDeliveryDate".to_string()))?,
        ),
        _ => None,
    };

    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let order = retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
        let mut tx = pool.begin().await?;
        let existing = sqlx::query(
            "SELECT user_id, status, estimated_delivery_date, expected_delivery_time \
             FROM orders WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(row) = existing else {
            tx.rollback().await.ok();
            return Ok(Err(ApiError::NotFound("Order not found".to_string())));
        };
        let order_user_id: Option<i64> = row.get("user_id");
        if !can_access_order(&actor, order_user_id) {
            tx.rollback().await.ok();
            return Ok(Err(ApiError::Forbidden(
                "insufficient permissions".to_string(),
            )));
        }
        let current_status: String = row.get("status");
        if let Err(err) = validate_status_transition(&actor, &current_status, &requested_status) {
            tx.rollback().await.ok();
            return Ok(Err(err));
        }

        let next_date = parsed_date.or_else(|| row.get("estimated_delivery_date"));
        let next_time = update
            .expected_delivery_time
            .clone()
            .or_else(|| row.get("expected_delivery_time"));

        let updated = sqlx::query(
            "UPDATE orders SET status = $2, estimated_delivery_date = $3, expected_delivery_time = $4 \
             WHERE id = $1 \
             RETURNING id, user_id, total_amount, status, customer_email, coupon_code, \
                       payment_intent_id, delivery_address, estimated_delivery_date, expected_delivery_time",
        )
        .bind(id)
        .bind(&requested_status)
        .bind(next_date)
        .bind(next_time)
        .fetch_one(&mut *tx)
        .await?;

        sqlx::query(
            "INSERT INTO order_status_history (order_id, status, message) VALUES ($1, $2, $3)",
        )
        .bind(id)
        .bind(&requested_status)
        .bind(format!("Order status updated to {requested_status}"))
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok::<Result<OrderDto, ApiError>, sqlx::Error>(Ok(map_order(&updated)))
    })
    .await
    .map_err(|_| ApiError::Internal)??;

    Ok(Json(order))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::Role;

    #[test]
    fn enforces_customer_cancel_only_pending_orders() {
        let customer = AuthUser {
            id: 5,
            username: "cust".to_string(),
            role: Role::User,
        };
        let admin = AuthUser {
            id: 1,
            username: "adm".to_string(),
            role: Role::Admin,
        };
        assert!(validate_status_transition(&customer, "Pending", "CANCELLED").is_ok());
        assert!(validate_status_transition(&customer, "Shipped", "CANCELLED").is_err());
        assert!(validate_status_transition(&customer, "Pending", "Delivered").is_err());
        assert!(validate_status_transition(&admin, "Pending", "Shipped").is_ok());
        assert!(!can_access_order(&customer, Some(6)));
        assert!(can_access_order(&customer, Some(5)));
        assert!(can_access_order(&admin, Some(6)));
    }
}
