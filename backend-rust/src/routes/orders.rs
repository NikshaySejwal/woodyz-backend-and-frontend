use axum::{
    extract::{Path, Query, State},
    http::HeaderMap,
    response::{IntoResponse, Response},
    routing::{get, post, put},
    Json, Router,
};
use chrono::{NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize};

use crate::{
    auth::{resolve_auth_user, AuthUser},
    dao::models::{OrderHistoryRecord, OrderRecord},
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

impl From<OrderRecord> for OrderDto {
    fn from(o: OrderRecord) -> Self {
        Self {
            id: o.id,
            user_id: o.user_id,
            total_amount: o.total_amount,
            status: o.status,
            customer_email: o.customer_email,
            coupon_code: o.coupon_code,
            payment_intent_id: o.payment_intent_id,
            delivery_address: o.delivery_address,
            estimated_delivery_date: o.estimated_delivery_date,
            expected_delivery_time: o.expected_delivery_time,
        }
    }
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

impl From<OrderHistoryRecord> for OrderStatusHistoryDto {
    fn from(h: OrderHistoryRecord) -> Self {
        Self {
            id: h.id,
            order_id: h.order_id,
            status: h.status,
            message: h.message,
            updated_at: h.updated_at,
        }
    }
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
) -> Result<Response, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_admin()?;
    if let Some(page) = query.page {
        let page_req = PageRequest::validate(page, query.size.unwrap_or(25))?;
        let (rows, total) = state
            .dao
            .list_orders(page_req.offset(), page_req.size)
            .await?;
        let items: Vec<OrderDto> = rows.into_iter().map(Into::into).collect();
        return Ok(Json(ApiPageResponse::new(items, page_req, total)).into_response());
    }
    let (rows, _) = state.dao.list_orders(0, MAX_PAGE_SIZE).await?;
    let items: Vec<OrderDto> = rows.into_iter().map(Into::into).collect();
    Ok(Json(items).into_response())
}

/// Intentionally ignores path `user_id` and returns only the authenticated user's orders.
async fn list_user_orders(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(_user_id): Path<i64>,
    Query(query): Query<OrderListQuery>,
) -> Result<Response, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    if let Some(page) = query.page {
        let page_req = PageRequest::validate(page, query.size.unwrap_or(20))?;
        let (rows, total) = state
            .dao
            .list_orders_for_user(actor.id, page_req.offset(), page_req.size)
            .await?;
        let items: Vec<OrderDto> = rows.into_iter().map(Into::into).collect();
        return Ok(Json(ApiPageResponse::new(items, page_req, total)).into_response());
    }
    let (rows, _) = state
        .dao
        .list_orders_for_user(actor.id, 0, MAX_PAGE_SIZE)
        .await?;
    let items: Vec<OrderDto> = rows.into_iter().map(Into::into).collect();
    Ok(Json(items).into_response())
}

async fn get_order_by_id(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<Json<OrderDto>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    let order = state
        .dao
        .get_order_by_id(id)
        .await?
        .ok_or_else(|| ApiError::NotFound("Order not found".to_string()))?;
    if !can_access_order(&actor, order.user_id) {
        return Err(ApiError::Forbidden("insufficient permissions".to_string()));
    }
    Ok(Json(order.into()))
}

async fn get_order_history(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<Json<Vec<OrderStatusHistoryDto>>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    let order = state
        .dao
        .get_order_by_id(id)
        .await?
        .ok_or_else(|| ApiError::NotFound("Order not found".to_string()))?;
    if !can_access_order(&actor, order.user_id) {
        return Err(ApiError::Forbidden("insufficient permissions".to_string()));
    }
    let rows = state.dao.get_order_history(id).await?;
    Ok(Json(rows.into_iter().map(Into::into).collect()))
}

/// Commerce is disabled at launch (`APP_COMMERCE_ENABLED=false`). Fails closed with `503`.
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
    let has_items = req.items.as_ref().is_some_and(|v| !v.is_empty());
    let has_payment = req
        .payment_intent_id
        .as_deref()
        .is_some_and(|p| !p.trim().is_empty());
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

    let existing = state
        .dao
        .get_order_by_id(id)
        .await?
        .ok_or_else(|| ApiError::NotFound("Order not found".to_string()))?;
    if !can_access_order(&actor, existing.user_id) {
        return Err(ApiError::Forbidden("insufficient permissions".to_string()));
    }
    validate_status_transition(&actor, &existing.status, &requested_status)?;

    let updated = state
        .dao
        .update_order_status_tx(
            id,
            &requested_status,
            parsed_date,
            update.expected_delivery_time,
            &format!("Order status updated to {requested_status}"),
        )
        .await?
        .ok_or_else(|| ApiError::NotFound("Order not found".to_string()))?;
    Ok(Json(updated.into()))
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
