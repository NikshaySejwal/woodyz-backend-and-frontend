use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post, put},
    Json, Router,
};
use chrono::{NaiveDate, NaiveDateTime};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::{
    auth::{resolve_auth_user, Role},
    dao::{
        erp::{InventoryItemInput, PartyBalances, PartyInput, PoLineCreateInput},
        models::{InventoryItemRecord, PartyRecord, PurchaseOrderRecord, StockMovementRecord},
    },
    error::ApiError,
    state::AppState,
};

const INV_READ_ROLES: &[Role] = &[
    Role::Admin,
    Role::SuperAdmin,
    Role::Inventory,
    Role::ReadOnly,
];
const INV_WRITE_ROLES: &[Role] = &[Role::Admin, Role::SuperAdmin, Role::Inventory];
const PARTY_READ_ROLES: &[Role] = &[
    Role::Admin,
    Role::SuperAdmin,
    Role::Sales,
    Role::Finance,
    Role::Inventory,
    Role::ReadOnly,
];
const PARTY_WRITE_ROLES: &[Role] = &[
    Role::Admin,
    Role::SuperAdmin,
    Role::Sales,
    Role::Finance,
    Role::Inventory,
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InventoryItemDto {
    pub id: i64,
    pub sku: String,
    pub name: String,
    pub item_type: String,
    pub category: String,
    pub unit: String,
    pub current_stock: Decimal,
    pub reserved_stock: Decimal,
    pub reorder_level: Decimal,
    pub unit_cost: Decimal,
    pub product_id: Option<i64>,
    pub version: i64,
    pub updated_at: NaiveDateTime,
}

impl From<InventoryItemRecord> for InventoryItemDto {
    fn from(r: InventoryItemRecord) -> Self {
        Self {
            id: r.id,
            sku: r.sku,
            name: r.name,
            item_type: r.item_type,
            category: r.category,
            unit: r.unit,
            current_stock: r.current_stock,
            reserved_stock: r.reserved_stock,
            reorder_level: r.reorder_level,
            unit_cost: r.unit_cost,
            product_id: r.product_id,
            version: r.version,
            updated_at: r.updated_at,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InventoryItemRequest {
    pub sku: Option<String>,
    pub name: Option<String>,
    pub item_type: Option<String>,
    pub category: Option<String>,
    pub unit: Option<String>,
    pub opening_stock: Option<Decimal>,
    pub reorder_level: Option<Decimal>,
    pub unit_cost: Option<Decimal>,
    pub product_id: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StockAdjustmentRequest {
    pub inventory_item_id: Option<i64>,
    pub quantity_delta: Option<Decimal>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StockMovementDto {
    pub id: i64,
    pub inventory_item_id: i64,
    pub movement_type: String,
    pub quantity_delta: Decimal,
    pub reason: String,
    pub reference_type: Option<String>,
    pub reference_id: Option<i64>,
    pub actor_username: String,
    pub created_at: NaiveDateTime,
}

impl From<StockMovementRecord> for StockMovementDto {
    fn from(r: StockMovementRecord) -> Self {
        Self {
            id: r.id,
            inventory_item_id: r.inventory_item_id,
            movement_type: r.movement_type,
            quantity_delta: r.quantity_delta,
            reason: r.reason,
            reference_type: r.reference_type,
            reference_id: r.reference_id,
            actor_username: r.actor_username,
            created_at: r.created_at,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MovementsQuery {
    pub item_id: Option<i64>,
    #[serde(rename = "type")]
    pub movement_type: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PartyResponseDto {
    pub id: i64,
    pub party_type: String,
    pub name: String,
    pub business_name: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub gstin: Option<String>,
    pub billing_address: Option<String>,
    pub shipping_address: Option<String>,
    pub state_code: Option<String>,
    pub opening_balance: Decimal,
    pub receivable_balance: Decimal,
    pub payable_balance: Decimal,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PartyRequest {
    pub party_type: Option<String>,
    pub name: Option<String>,
    pub business_name: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub gstin: Option<String>,
    pub billing_address: Option<String>,
    pub shipping_address: Option<String>,
    pub state_code: Option<String>,
    pub opening_balance: Option<Decimal>,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct PartyTypeQuery {
    #[serde(rename = "type")]
    pub party_type: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicatePartyQuery {
    pub phone: Option<String>,
    pub email: Option<String>,
    pub exclude_id: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PoLineInput {
    pub inventory_item_id: Option<i64>,
    pub quantity: Option<Decimal>,
    pub unit_cost: Option<Decimal>,
    pub tax_rate_percent: Option<Decimal>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PoCreateRequest {
    pub supplier_id: Option<i64>,
    pub expected_date: Option<NaiveDate>,
    pub lines: Option<Vec<PoLineInput>>,
}

#[derive(Debug, Deserialize)]
pub struct PoStatusRequest {
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PoLineReceipt {
    pub line_id: Option<i64>,
    pub quantity: Option<Decimal>,
}

#[derive(Debug, Deserialize)]
pub struct PoReceiptRequest {
    pub lines: Option<Vec<PoLineReceipt>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PoLineDto {
    pub id: i64,
    pub purchase_order_id: i64,
    pub inventory_item_id: i64,
    pub item_name: String,
    pub quantity: Decimal,
    pub received_quantity: Decimal,
    pub unit_cost: Decimal,
    pub tax_rate_percent: Decimal,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PoResponseDto {
    pub id: i64,
    pub po_number: Option<String>,
    pub supplier_id: i64,
    pub supplier_name: String,
    pub status: String,
    pub expected_date: Option<NaiveDate>,
    pub subtotal: Decimal,
    pub tax_total: Decimal,
    pub grand_total: Decimal,
    pub created_at: NaiveDateTime,
    pub lines: Vec<PoLineDto>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PoListQuery {
    pub supplier_id: Option<i64>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/admin/inventory/items",
            get(list_items).post(create_item),
        )
        .route("/api/admin/inventory/items/{id}", put(update_item))
        .route("/api/admin/inventory/adjust", post(adjust_stock))
        .route("/api/admin/inventory/movements", get(list_movements))
        .route("/api/admin/inventory/summary", get(inventory_summary))
        .route("/api/admin/parties", get(list_parties).post(create_party))
        .route("/api/admin/parties/duplicate-check", get(duplicate_check))
        .route(
            "/api/admin/parties/{id}",
            put(update_party).delete(delete_party),
        )
        .route(
            "/api/admin/purchase-orders",
            get(list_purchase_orders).post(create_purchase_order),
        )
        .route(
            "/api/admin/purchase-orders/{id}/status",
            put(update_purchase_order_status),
        )
        .route(
            "/api/admin/purchase-orders/{id}/receive",
            post(receive_purchase_order),
        )
}

fn round2(val: Decimal) -> Decimal {
    val.round_dp_with_strategy(2, rust_decimal::RoundingStrategy::MidpointAwayFromZero)
}

pub fn is_valid_gst_rate(rate: Decimal) -> bool {
    matches!(
        rate.normalize().to_string().as_str(),
        "0" | "5" | "12" | "18" | "28"
    )
}

fn is_two_digit_state(code: &str) -> bool {
    code.len() == 2 && code.bytes().all(|b| b.is_ascii_digit())
}

fn normalize_phone(raw: Option<&str>) -> Option<String> {
    let digits: String = raw?.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        None
    } else {
        Some(digits)
    }
}

fn normalize_email(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase)
}

fn trim_opt(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
}

fn to_party_dto(p: PartyRecord, b: PartyBalances) -> PartyResponseDto {
    let opening = p.opening_balance;
    PartyResponseDto {
        id: p.id,
        party_type: p.party_type,
        name: p.name,
        business_name: p.business_name,
        phone: p.phone,
        email: p.email,
        gstin: p.gstin,
        billing_address: p.billing_address,
        shipping_address: p.shipping_address,
        state_code: p.state_code,
        opening_balance: opening,
        receivable_balance: round2(opening + b.receivable_sum),
        payable_balance: round2(opening + b.payable_sum),
        notes: p.notes,
    }
}

fn to_po_dto((po, supplier_name): (PurchaseOrderRecord, String)) -> PoResponseDto {
    PoResponseDto {
        id: po.id,
        po_number: po.po_number,
        supplier_id: po.supplier_id,
        supplier_name,
        status: po.status,
        expected_date: po.expected_date,
        subtotal: po.subtotal,
        tax_total: po.tax_total,
        grand_total: po.grand_total,
        created_at: po.created_at,
        lines: po
            .lines
            .into_iter()
            .map(|l| PoLineDto {
                id: l.id,
                purchase_order_id: l.purchase_order_id,
                inventory_item_id: l.inventory_item_id,
                item_name: l.item_name,
                quantity: l.quantity,
                received_quantity: l.received_quantity,
                unit_cost: l.unit_cost,
                tax_rate_percent: l.tax_rate_percent,
            })
            .collect(),
    }
}

fn validate_item_req(req: &InventoryItemRequest) -> Result<InventoryItemInput, ApiError> {
    let sku = trim_opt(req.sku.as_deref())
        .filter(|s| s.len() <= 80)
        .ok_or_else(|| ApiError::BadRequest("sku is required (max 80 chars)".to_string()))?;
    let name = trim_opt(req.name.as_deref())
        .filter(|s| s.len() <= 160)
        .ok_or_else(|| ApiError::BadRequest("name is required (max 160 chars)".to_string()))?;
    let item_type = trim_opt(req.item_type.as_deref())
        .map(|s| s.to_ascii_uppercase())
        .filter(|t| t == "FINISHED_GOOD" || t == "RAW_MATERIAL")
        .ok_or_else(|| ApiError::BadRequest("Invalid inventory item type".to_string()))?;
    let category = trim_opt(req.category.as_deref())
        .filter(|s| s.len() <= 100)
        .ok_or_else(|| ApiError::BadRequest("category is required (max 100 chars)".to_string()))?;
    let unit = trim_opt(req.unit.as_deref())
        .map(|s| s.to_ascii_lowercase())
        .filter(|u| matches!(u.as_str(), "pcs" | "sqft" | "kg" | "sheet"))
        .ok_or_else(|| ApiError::BadRequest("Invalid inventory unit".to_string()))?;
    let opening_stock = req
        .opening_stock
        .filter(|v| *v >= Decimal::ZERO)
        .ok_or_else(|| ApiError::BadRequest("openingStock cannot be negative".to_string()))?;
    let reorder_level = req
        .reorder_level
        .filter(|v| *v >= Decimal::ZERO)
        .ok_or_else(|| ApiError::BadRequest("reorderLevel cannot be negative".to_string()))?;
    let unit_cost = req
        .unit_cost
        .filter(|v| *v >= Decimal::ZERO)
        .ok_or_else(|| ApiError::BadRequest("unitCost cannot be negative".to_string()))?;
    Ok(InventoryItemInput {
        sku,
        name,
        item_type,
        category,
        unit,
        opening_stock,
        reorder_level,
        unit_cost,
        product_id: req.product_id,
    })
}

fn validate_party_req(req: &PartyRequest) -> Result<PartyInput, ApiError> {
    let party_type = trim_opt(req.party_type.as_deref())
        .map(|s| s.to_ascii_uppercase())
        .filter(|t| matches!(t.as_str(), "CUSTOMER" | "SUPPLIER" | "BOTH"))
        .ok_or_else(|| {
            ApiError::BadRequest("Party type must be CUSTOMER, SUPPLIER, or BOTH".to_string())
        })?;
    let name = trim_opt(req.name.as_deref())
        .filter(|s| s.len() <= 160)
        .ok_or_else(|| ApiError::BadRequest("Party name is required".to_string()))?;
    let state_code = trim_opt(req.state_code.as_deref());
    if let Some(ref sc) = state_code {
        if !is_two_digit_state(sc) {
            return Err(ApiError::BadRequest(
                "State code must be a two-digit GST code".to_string(),
            ));
        }
    }
    let opening_balance = req
        .opening_balance
        .ok_or_else(|| ApiError::BadRequest("openingBalance is required".to_string()))?;
    let phone = trim_opt(req.phone.as_deref());
    let email = trim_opt(req.email.as_deref());
    let normalized_phone = normalize_phone(phone.as_deref());
    let normalized_email = normalize_email(email.as_deref());
    Ok(PartyInput {
        party_type,
        name,
        business_name: trim_opt(req.business_name.as_deref()),
        phone,
        email,
        normalized_phone,
        normalized_email,
        gstin: trim_opt(req.gstin.as_deref()),
        billing_address: trim_opt(req.billing_address.as_deref()),
        shipping_address: trim_opt(req.shipping_address.as_deref()),
        state_code,
        opening_balance,
        notes: trim_opt(req.notes.as_deref()),
    })
}

async fn list_items(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<InventoryItemDto>>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(INV_READ_ROLES)?;
    Ok(Json(
        state
            .dao
            .list_inventory_items()
            .await?
            .into_iter()
            .map(Into::into)
            .collect(),
    ))
}

async fn create_item(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<InventoryItemRequest>,
) -> Result<(StatusCode, Json<InventoryItemDto>), ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(INV_WRITE_ROLES)?;
    let input = validate_item_req(&req)?;
    let item = state
        .dao
        .create_inventory_item(input, &actor.username)
        .await?;
    Ok((StatusCode::CREATED, Json(item.into())))
}

async fn update_item(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<InventoryItemRequest>,
) -> Result<Json<InventoryItemDto>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(INV_WRITE_ROLES)?;
    let input = validate_item_req(&req)?;
    Ok(Json(
        state.dao.update_inventory_item(id, input).await?.into(),
    ))
}

async fn adjust_stock(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<StockAdjustmentRequest>,
) -> Result<Json<InventoryItemDto>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(INV_WRITE_ROLES)?;
    let item_id = req
        .inventory_item_id
        .ok_or_else(|| ApiError::BadRequest("inventoryItemId is required".to_string()))?;
    let delta = req
        .quantity_delta
        .filter(|d| *d != Decimal::ZERO)
        .ok_or_else(|| ApiError::BadRequest("Adjustment quantity must be non-zero".to_string()))?;
    let reason = trim_opt(req.reason.as_deref())
        .filter(|r| r.len() <= 500)
        .ok_or_else(|| ApiError::BadRequest("Adjustment reason is required".to_string()))?;
    Ok(Json(
        state
            .dao
            .adjust_inventory_stock(item_id, delta, &reason, &actor.username)
            .await?
            .into(),
    ))
}

async fn list_movements(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<MovementsQuery>,
) -> Result<Json<Vec<StockMovementDto>>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(INV_READ_ROLES)?;
    let mtype = query
        .movement_type
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_uppercase);
    Ok(Json(
        state
            .dao
            .list_stock_movements(query.item_id, mtype.as_deref())
            .await?
            .into_iter()
            .map(Into::into)
            .collect(),
    ))
}

async fn inventory_summary(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(INV_READ_ROLES)?;
    let count = state.dao.count_low_stock_items().await?;
    Ok(Json(json!({ "lowStockItems": count })))
}

async fn list_parties(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<PartyTypeQuery>,
) -> Result<Json<Vec<PartyResponseDto>>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(PARTY_READ_ROLES)?;
    let filter_type = trim_opt(query.party_type.as_deref()).map(|s| s.to_ascii_uppercase());
    Ok(Json(
        state
            .dao
            .list_parties(filter_type.as_deref())
            .await?
            .into_iter()
            .map(|(p, b)| to_party_dto(p, b))
            .collect(),
    ))
}

async fn duplicate_check(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<DuplicatePartyQuery>,
) -> Result<Json<Vec<PartyResponseDto>>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(PARTY_WRITE_ROLES)?;
    let norm_phone = normalize_phone(query.phone.as_deref());
    let norm_email = normalize_email(query.email.as_deref());
    Ok(Json(
        state
            .dao
            .find_duplicate_parties(
                norm_phone.as_deref(),
                norm_email.as_deref(),
                query.exclude_id,
            )
            .await?
            .into_iter()
            .map(|(p, b)| to_party_dto(p, b))
            .collect(),
    ))
}

async fn create_party(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<PartyRequest>,
) -> Result<(StatusCode, Json<PartyResponseDto>), ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(PARTY_WRITE_ROLES)?;
    let input = validate_party_req(&req)?;
    let (p, b) = state.dao.save_party(None, input).await?;
    Ok((StatusCode::CREATED, Json(to_party_dto(p, b))))
}

async fn update_party(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<PartyRequest>,
) -> Result<Json<PartyResponseDto>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(PARTY_WRITE_ROLES)?;
    let input = validate_party_req(&req)?;
    let (p, b) = state.dao.save_party(Some(id), input).await?;
    Ok(Json(to_party_dto(p, b)))
}

async fn delete_party(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(PARTY_WRITE_ROLES)?;
    state.dao.delete_party(id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_purchase_orders(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<PoListQuery>,
) -> Result<Json<Vec<PoResponseDto>>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(INV_READ_ROLES)?;
    Ok(Json(
        state
            .dao
            .list_purchase_orders(query.supplier_id)
            .await?
            .into_iter()
            .map(to_po_dto)
            .collect(),
    ))
}

async fn create_purchase_order(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<PoCreateRequest>,
) -> Result<(StatusCode, Json<PoResponseDto>), ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(INV_WRITE_ROLES)?;
    let supplier_id = req
        .supplier_id
        .ok_or_else(|| ApiError::BadRequest("supplierId is required".to_string()))?;
    let raw_lines = req
        .lines
        .filter(|v| !v.is_empty())
        .ok_or_else(|| ApiError::BadRequest("lines cannot be empty".to_string()))?;
    let mut lines = Vec::with_capacity(raw_lines.len());
    for l in raw_lines {
        let inventory_item_id = l
            .inventory_item_id
            .ok_or_else(|| ApiError::BadRequest("inventoryItemId is required".to_string()))?;
        let quantity = l.quantity.unwrap_or(Decimal::ZERO);
        let unit_cost = l.unit_cost.unwrap_or(Decimal::from(-1));
        let tax_rate_percent = l.tax_rate_percent.unwrap_or(Decimal::from(-1));
        if quantity <= Decimal::ZERO
            || unit_cost < Decimal::ZERO
            || !is_valid_gst_rate(tax_rate_percent)
        {
            return Err(ApiError::BadRequest(
                "Purchase order quantity, unit cost, or GST rate is invalid".to_string(),
            ));
        }
        lines.push(PoLineCreateInput {
            inventory_item_id,
            quantity,
            unit_cost,
            tax_rate_percent,
        });
    }
    let created = state
        .dao
        .create_purchase_order(supplier_id, req.expected_date, &lines)
        .await?;
    Ok((StatusCode::CREATED, Json(to_po_dto(created))))
}

async fn update_purchase_order_status(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<PoStatusRequest>,
) -> Result<Json<PoResponseDto>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(INV_WRITE_ROLES)?;
    let next = req
        .status
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase();
    Ok(Json(to_po_dto(
        state.dao.update_purchase_order_status(id, &next).await?,
    )))
}

async fn receive_purchase_order(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<PoReceiptRequest>,
) -> Result<Json<PoResponseDto>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(INV_WRITE_ROLES)?;
    let raw = req
        .lines
        .filter(|v| !v.is_empty())
        .ok_or_else(|| ApiError::BadRequest("lines cannot be empty".to_string()))?;
    let mut receipts = Vec::with_capacity(raw.len());
    for rec in raw {
        let line_id = rec
            .line_id
            .ok_or_else(|| ApiError::BadRequest("lineId is required".to_string()))?;
        receipts.push((line_id, rec.quantity.unwrap_or(Decimal::ZERO)));
    }
    Ok(Json(to_po_dto(
        state
            .dao
            .receive_purchase_order(id, &receipts, &actor.username)
            .await?,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_gst_rates_and_normalization() {
        for ok in [0, 5, 12, 18, 28] {
            assert!(is_valid_gst_rate(Decimal::from(ok)));
        }
        assert!(!is_valid_gst_rate(Decimal::from(15)));
        assert_eq!(
            normalize_phone(Some("+91 (987) 654-3210")).as_deref(),
            Some("919876543210")
        );
        assert_eq!(
            normalize_email(Some("  Billing@Example.COM ")).as_deref(),
            Some("billing@example.com")
        );
    }
}
