use std::collections::HashSet;

use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post, put},
    Json, Router,
};
use chrono::{Datelike, NaiveDate, NaiveDateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::{PgPool, Row};

use crate::{
    auth::{resolve_auth_user, Role},
    db::{is_sqlx_occ_retryable, retry_occ, DEFAULT_OCC_MAX_ATTEMPTS},
    error::ApiError,
    sequences::{ist_today, next_sequence_value, po_number},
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

fn map_item(row: &sqlx::postgres::PgRow) -> InventoryItemDto {
    InventoryItemDto {
        id: row.get("id"),
        sku: row.get("sku"),
        name: row.get("name"),
        item_type: row.get("item_type"),
        category: row.get("category"),
        unit: row.get("unit"),
        current_stock: row.get("current_stock"),
        reserved_stock: row.get("reserved_stock"),
        reorder_level: row.get("reorder_level"),
        unit_cost: row.get("unit_cost"),
        product_id: row.get("product_id"),
        version: row.get("version"),
        updated_at: row.get("updated_at"),
    }
}

fn map_movement(row: &sqlx::postgres::PgRow) -> StockMovementDto {
    StockMovementDto {
        id: row.get("id"),
        inventory_item_id: row.get("inventory_item_id"),
        movement_type: row.get("movement_type"),
        quantity_delta: row.get("quantity_delta"),
        reason: row.get("reason"),
        reference_type: row.get("reference_type"),
        reference_id: row.get("reference_id"),
        actor_username: row.get("actor_username"),
        created_at: row.get("created_at"),
    }
}

struct ValidatedInventoryItem {
    sku: String,
    name: String,
    item_type: String,
    category: String,
    unit: String,
    opening: Decimal,
    reorder: Decimal,
    unit_cost: Decimal,
}

fn validate_item_req(req: &InventoryItemRequest) -> Result<ValidatedInventoryItem, ApiError> {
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
    let opening = req
        .opening_stock
        .filter(|v| *v >= Decimal::ZERO)
        .ok_or_else(|| ApiError::BadRequest("openingStock cannot be negative".to_string()))?;
    let reorder = req
        .reorder_level
        .filter(|v| *v >= Decimal::ZERO)
        .ok_or_else(|| ApiError::BadRequest("reorderLevel cannot be negative".to_string()))?;
    let unit_cost = req
        .unit_cost
        .filter(|v| *v >= Decimal::ZERO)
        .ok_or_else(|| ApiError::BadRequest("unitCost cannot be negative".to_string()))?;
    Ok(ValidatedInventoryItem {
        sku,
        name,
        item_type,
        category,
        unit,
        opening,
        reorder,
        unit_cost,
    })
}

async fn list_items(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<InventoryItemDto>>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(INV_READ_ROLES)?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let rows = sqlx::query(
        "SELECT id, sku, name, item_type, category, unit, current_stock, reserved_stock, \
                reorder_level, unit_cost, product_id, version, updated_at \
         FROM inventory_items ORDER BY name ASC, id ASC",
    )
    .fetch_all(&pool)
    .await
    .map_err(|_| ApiError::Internal)?;
    Ok(Json(rows.iter().map(map_item).collect()))
}

async fn create_item(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<InventoryItemRequest>,
) -> Result<(StatusCode, Json<InventoryItemDto>), ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(INV_WRITE_ROLES)?;
    let ValidatedInventoryItem {
        sku,
        name,
        item_type,
        category,
        unit,
        opening,
        reorder,
        unit_cost,
    } = validate_item_req(&req)?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;

    let item = retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
        let mut tx = pool.begin().await?;
        let sku_taken: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM inventory_items WHERE LOWER(sku) = LOWER($1))",
        )
        .bind(&sku)
        .fetch_one(&mut *tx)
        .await?;
        if sku_taken {
            tx.rollback().await.ok();
            return Ok(Err(ApiError::BadRequest(
                "SKU is already in use".to_string(),
            )));
        }
        if let Some(pid) = req.product_id {
            let prod_ok = item_type == "FINISHED_GOOD"
                && sqlx::query_scalar::<_, bool>(
                    "SELECT EXISTS(SELECT 1 FROM products WHERE id = $1)",
                )
                .bind(pid)
                .fetch_one(&mut *tx)
                .await?;
            if !prod_ok {
                tx.rollback().await.ok();
                return Ok(Err(ApiError::BadRequest(
                    "Linked product must exist and be a finished good".to_string(),
                )));
            }
        }
        let row = sqlx::query(
            "INSERT INTO inventory_items \
             (sku, name, item_type, category, unit, current_stock, reserved_stock, reorder_level, \
              unit_cost, product_id, version, updated_at) \
             VALUES ($1, $2, $3, $4, $5, $6, 0, $7, $8, $9, 0, $10) \
             RETURNING id, sku, name, item_type, category, unit, current_stock, reserved_stock, \
                       reorder_level, unit_cost, product_id, version, updated_at",
        )
        .bind(&sku)
        .bind(&name)
        .bind(&item_type)
        .bind(&category)
        .bind(&unit)
        .bind(opening)
        .bind(reorder)
        .bind(unit_cost)
        .bind(req.product_id)
        .bind(Utc::now().naive_utc())
        .fetch_one(&mut *tx)
        .await?;
        let item_id: i64 = row.get("id");
        if opening > Decimal::ZERO {
            sqlx::query(
                "INSERT INTO stock_movements \
                 (inventory_item_id, movement_type, quantity_delta, reason, reference_type, \
                  reference_id, actor_username) \
                 VALUES ($1, 'OPENING', $2, 'Opening stock', 'INVENTORY_ITEM', $1, $3)",
            )
            .bind(item_id)
            .bind(opening)
            .bind(&actor.username)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok::<Result<InventoryItemDto, ApiError>, sqlx::Error>(Ok(map_item(&row)))
    })
    .await
    .map_err(|_| ApiError::Internal)??;

    Ok((StatusCode::CREATED, Json(item)))
}

async fn update_item(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<InventoryItemRequest>,
) -> Result<Json<InventoryItemDto>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(INV_WRITE_ROLES)?;
    let ValidatedInventoryItem {
        sku,
        name,
        item_type,
        category,
        unit,
        opening,
        reorder,
        unit_cost,
    } = validate_item_req(&req)?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;

    let item = retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
        let mut tx = pool.begin().await?;
        let existing =
            sqlx::query("SELECT sku, current_stock, version FROM inventory_items WHERE id = $1")
                .bind(id)
                .fetch_optional(&mut *tx)
                .await?;
        let Some(row) = existing else {
            tx.rollback().await.ok();
            return Ok(Err(ApiError::BadRequest(
                "Inventory item not found".to_string(),
            )));
        };
        let old_sku: String = row.get("sku");
        let cur_stock: Decimal = row.get("current_stock");
        let version: i64 = row.get("version");
        if !old_sku.eq_ignore_ascii_case(&sku) {
            let taken: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM inventory_items WHERE LOWER(sku) = LOWER($1))",
            )
            .bind(&sku)
            .fetch_one(&mut *tx)
            .await?;
            if taken {
                tx.rollback().await.ok();
                return Ok(Err(ApiError::BadRequest("SKU is already in use".to_string())));
            }
        }
        if cur_stock != opening {
            tx.rollback().await.ok();
            return Ok(Err(ApiError::BadRequest(
                "Stock changes must use the adjustment endpoint".to_string(),
            )));
        }
        if let Some(pid) = req.product_id {
            let prod_ok = item_type == "FINISHED_GOOD"
                && sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM products WHERE id = $1)")
                    .bind(pid)
                    .fetch_one(&mut *tx)
                    .await?;
            if !prod_ok {
                tx.rollback().await.ok();
                return Ok(Err(ApiError::BadRequest(
                    "Linked product must exist and be a finished good".to_string(),
                )));
            }
        }
        let updated = sqlx::query(
            "UPDATE inventory_items \
             SET sku = $2, name = $3, item_type = $4, category = $5, unit = $6, \
                 reorder_level = $7, unit_cost = $8, product_id = $9, version = $10, updated_at = $11 \
             WHERE id = $1 \
             RETURNING id, sku, name, item_type, category, unit, current_stock, reserved_stock, \
                       reorder_level, unit_cost, product_id, version, updated_at",
        )
        .bind(id)
        .bind(&sku)
        .bind(&name)
        .bind(&item_type)
        .bind(&category)
        .bind(&unit)
        .bind(reorder)
        .bind(unit_cost)
        .bind(req.product_id)
        .bind(version + 1)
        .bind(Utc::now().naive_utc())
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok::<Result<InventoryItemDto, ApiError>, sqlx::Error>(Ok(map_item(&updated)))
    })
    .await
    .map_err(|_| ApiError::Internal)??;

    Ok(Json(item))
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

    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let item = retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
        let mut tx = pool.begin().await?;
        let existing = sqlx::query(
            "SELECT current_stock, reserved_stock, version FROM inventory_items WHERE id = $1",
        )
        .bind(item_id)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(row) = existing else {
            tx.rollback().await.ok();
            return Ok(Err(ApiError::BadRequest(
                "Inventory item not found".to_string(),
            )));
        };
        let cur: Decimal = row.get("current_stock");
        let reserved: Decimal = row.get("reserved_stock");
        let version: i64 = row.get("version");
        let next = cur + delta;
        if next < Decimal::ZERO || next < reserved {
            tx.rollback().await.ok();
            return Ok(Err(ApiError::BadRequest(
                "Adjustment cannot reduce stock below reserved quantity".to_string(),
            )));
        }
        let updated = sqlx::query(
            "UPDATE inventory_items SET current_stock = $2, version = $3, updated_at = $4 \
             WHERE id = $1 \
             RETURNING id, sku, name, item_type, category, unit, current_stock, reserved_stock, \
                       reorder_level, unit_cost, product_id, version, updated_at",
        )
        .bind(item_id)
        .bind(next)
        .bind(version + 1)
        .bind(Utc::now().naive_utc())
        .fetch_one(&mut *tx)
        .await?;
        sqlx::query(
            "INSERT INTO stock_movements \
             (inventory_item_id, movement_type, quantity_delta, reason, actor_username) \
             VALUES ($1, 'ADJUSTMENT', $2, $3, $4)",
        )
        .bind(item_id)
        .bind(delta)
        .bind(&reason)
        .bind(&actor.username)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok::<Result<InventoryItemDto, ApiError>, sqlx::Error>(Ok(map_item(&updated)))
    })
    .await
    .map_err(|_| ApiError::Internal)??;

    Ok(Json(item))
}

async fn list_movements(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<MovementsQuery>,
) -> Result<Json<Vec<StockMovementDto>>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(INV_READ_ROLES)?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let mtype = query
        .movement_type
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_uppercase);

    let rows = if let Some(item_id) = query.item_id {
        sqlx::query(
            "SELECT id, inventory_item_id, movement_type, quantity_delta, reason, reference_type, \
                    reference_id, actor_username, created_at \
             FROM stock_movements WHERE inventory_item_id = $1 \
             ORDER BY created_at DESC, id DESC LIMIT 500",
        )
        .bind(item_id)
        .fetch_all(&pool)
        .await
    } else if let Some(ref mt) = mtype {
        sqlx::query(
            "SELECT id, inventory_item_id, movement_type, quantity_delta, reason, reference_type, \
                    reference_id, actor_username, created_at \
             FROM stock_movements WHERE movement_type = $1 \
             ORDER BY created_at DESC, id DESC LIMIT 500",
        )
        .bind(mt)
        .fetch_all(&pool)
        .await
    } else {
        sqlx::query(
            "SELECT id, inventory_item_id, movement_type, quantity_delta, reason, reference_type, \
                    reference_id, actor_username, created_at \
             FROM stock_movements ORDER BY created_at DESC, id DESC LIMIT 500",
        )
        .fetch_all(&pool)
        .await
    }
    .map_err(|_| ApiError::Internal)?;

    Ok(Json(rows.iter().map(map_movement).collect()))
}

async fn inventory_summary(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(INV_READ_ROLES)?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM inventory_items WHERE current_stock <= reorder_level",
    )
    .fetch_one(&pool)
    .await
    .map_err(|_| ApiError::Internal)?;
    Ok(Json(json!({ "lowStockItems": count })))
}

async fn build_party_view(
    pool: &PgPool,
    row: &sqlx::postgres::PgRow,
) -> Result<PartyResponseDto, ApiError> {
    let id: i64 = row.get("id");
    let party_type: String = row.get("party_type");
    let opening: Decimal = row.get("opening_balance");
    let inv_sum: Decimal = sqlx::query_scalar(
        "SELECT COALESCE(SUM(balance_due), 0) FROM manufacturing_invoices \
         WHERE party_id = $1 AND status IN ('ISSUED', 'PARTIALLY_PAID')",
    )
    .bind(id)
    .fetch_one(pool)
    .await
    .map_err(|_| ApiError::Internal)?;

    let po_sum: Decimal = if party_type == "SUPPLIER" || party_type == "BOTH" {
        sqlx::query_scalar(
            "SELECT COALESCE(SUM(grand_total), 0) FROM purchase_orders \
             WHERE supplier_id = $1 AND status IN ('SENT', 'PARTIALLY_RECEIVED', 'RECEIVED')",
        )
        .bind(id)
        .fetch_one(pool)
        .await
        .map_err(|_| ApiError::Internal)?
    } else {
        Decimal::ZERO
    };

    Ok(PartyResponseDto {
        id,
        party_type,
        name: row.get("name"),
        business_name: row.get("business_name"),
        phone: row.get("phone"),
        email: row.get("email"),
        gstin: row.get("gstin"),
        billing_address: row.get("billing_address"),
        shipping_address: row.get("shipping_address"),
        state_code: row.get("state_code"),
        opening_balance: opening,
        receivable_balance: round2(opening + inv_sum),
        payable_balance: round2(opening + po_sum),
        notes: row.get("notes"),
    })
}

async fn list_parties(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<PartyTypeQuery>,
) -> Result<Json<Vec<PartyResponseDto>>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(PARTY_READ_ROLES)?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let filter_type = trim_opt(query.party_type.as_deref()).map(|s| s.to_ascii_uppercase());
    let rows = match filter_type.as_deref() {
        Some(t) => sqlx::query(
            "SELECT id, party_type, name, business_name, phone, email, gstin, billing_address, \
                        shipping_address, state_code, opening_balance, notes \
                 FROM parties WHERE party_type IN ($1, 'BOTH') ORDER BY name ASC, id ASC",
        )
        .bind(t)
        .fetch_all(&pool)
        .await,
        None => sqlx::query(
            "SELECT id, party_type, name, business_name, phone, email, gstin, billing_address, \
                        shipping_address, state_code, opening_balance, notes \
                 FROM parties ORDER BY name ASC, id ASC",
        )
        .fetch_all(&pool)
        .await,
    }
    .map_err(|_| ApiError::Internal)?;

    let mut out = Vec::with_capacity(rows.len());
    for row in &rows {
        out.push(build_party_view(&pool, row).await?);
    }
    Ok(Json(out))
}

async fn duplicate_check(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<DuplicatePartyQuery>,
) -> Result<Json<Vec<PartyResponseDto>>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(PARTY_WRITE_ROLES)?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let norm_phone = normalize_phone(query.phone.as_deref());
    let norm_email = normalize_email(query.email.as_deref());
    let mut seen = HashSet::new();
    let mut out = Vec::new();

    if let Some(phone) = norm_phone {
        if let Some(row) = sqlx::query(
            "SELECT id, party_type, name, business_name, phone, email, gstin, billing_address, \
                    shipping_address, state_code, opening_balance, notes \
             FROM parties WHERE normalized_phone = $1 LIMIT 1",
        )
        .bind(&phone)
        .fetch_optional(&pool)
        .await
        .map_err(|_| ApiError::Internal)?
        {
            let id: i64 = row.get("id");
            if Some(id) != query.exclude_id && seen.insert(id) {
                out.push(build_party_view(&pool, &row).await?);
            }
        }
    }
    if let Some(email) = norm_email {
        if let Some(row) = sqlx::query(
            "SELECT id, party_type, name, business_name, phone, email, gstin, billing_address, \
                    shipping_address, state_code, opening_balance, notes \
             FROM parties WHERE normalized_email = $1 LIMIT 1",
        )
        .bind(&email)
        .fetch_optional(&pool)
        .await
        .map_err(|_| ApiError::Internal)?
        {
            let id: i64 = row.get("id");
            if Some(id) != query.exclude_id && seen.insert(id) {
                out.push(build_party_view(&pool, &row).await?);
            }
        }
    }
    Ok(Json(out))
}

async fn save_party(
    pool: &PgPool,
    id: Option<i64>,
    req: &PartyRequest,
) -> Result<PartyResponseDto, ApiError> {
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
    let opening = req
        .opening_balance
        .ok_or_else(|| ApiError::BadRequest("openingBalance is required".to_string()))?;
    let phone = trim_opt(req.phone.as_deref());
    let email = trim_opt(req.email.as_deref());
    let norm_phone = normalize_phone(phone.as_deref());
    let norm_email = normalize_email(email.as_deref());

    let row = match id {
        None => {
            sqlx::query(
                "INSERT INTO parties \
                 (party_type, name, business_name, phone, email, normalized_phone, normalized_email, \
                  gstin, billing_address, shipping_address, state_code, opening_balance, notes) \
                 VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13) \
                 RETURNING id, party_type, name, business_name, phone, email, gstin, billing_address, \
                           shipping_address, state_code, opening_balance, notes",
            )
            .bind(&party_type)
            .bind(&name)
            .bind(trim_opt(req.business_name.as_deref()))
            .bind(phone.as_deref())
            .bind(email.as_deref())
            .bind(norm_phone.as_deref())
            .bind(norm_email.as_deref())
            .bind(trim_opt(req.gstin.as_deref()))
            .bind(trim_opt(req.billing_address.as_deref()))
            .bind(trim_opt(req.shipping_address.as_deref()))
            .bind(state_code.as_deref())
            .bind(opening)
            .bind(trim_opt(req.notes.as_deref()))
            .fetch_one(pool)
            .await
            .map_err(|_| ApiError::Internal)?
        }
        Some(existing_id) => {
            sqlx::query(
                "UPDATE parties SET party_type=$2, name=$3, business_name=$4, phone=$5, email=$6, \
                 normalized_phone=$7, normalized_email=$8, gstin=$9, billing_address=$10, \
                 shipping_address=$11, state_code=$12, opening_balance=$13, notes=$14 \
                 WHERE id = $1 \
                 RETURNING id, party_type, name, business_name, phone, email, gstin, billing_address, \
                           shipping_address, state_code, opening_balance, notes",
            )
            .bind(existing_id)
            .bind(&party_type)
            .bind(&name)
            .bind(trim_opt(req.business_name.as_deref()))
            .bind(phone.as_deref())
            .bind(email.as_deref())
            .bind(norm_phone.as_deref())
            .bind(norm_email.as_deref())
            .bind(trim_opt(req.gstin.as_deref()))
            .bind(trim_opt(req.billing_address.as_deref()))
            .bind(trim_opt(req.shipping_address.as_deref()))
            .bind(state_code.as_deref())
            .bind(opening)
            .bind(trim_opt(req.notes.as_deref()))
            .fetch_optional(pool)
            .await
            .map_err(|_| ApiError::Internal)?
            .ok_or_else(|| ApiError::BadRequest("Party not found".to_string()))?
        }
    };
    build_party_view(pool, &row).await
}

async fn create_party(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<PartyRequest>,
) -> Result<(StatusCode, Json<PartyResponseDto>), ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(PARTY_WRITE_ROLES)?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    Ok((
        StatusCode::CREATED,
        Json(save_party(&pool, None, &req).await?),
    ))
}

async fn update_party(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<PartyRequest>,
) -> Result<Json<PartyResponseDto>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(PARTY_WRITE_ROLES)?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    Ok(Json(save_party(&pool, Some(id), &req).await?))
}

async fn delete_party(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(PARTY_WRITE_ROLES)?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM parties WHERE id = $1)")
        .bind(id)
        .fetch_one(&pool)
        .await
        .map_err(|_| ApiError::Internal)?;
    if !exists {
        return Err(ApiError::BadRequest("Party not found".to_string()));
    }
    let linked: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM purchase_orders WHERE supplier_id = $1) \
             OR EXISTS(SELECT 1 FROM manufacturing_invoices WHERE party_id = $1) \
             OR EXISTS(SELECT 1 FROM business_expenses WHERE supplier_id = $1)",
    )
    .bind(id)
    .fetch_one(&pool)
    .await
    .map_err(|_| ApiError::Internal)?;
    if linked {
        return Err(ApiError::BadRequest(
            "Party is linked to purchase or billing records and cannot be deleted".to_string(),
        ));
    }
    sqlx::query("DELETE FROM parties WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .map_err(|_| ApiError::Internal)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn load_po_view(
    pool: &PgPool,
    row: &sqlx::postgres::PgRow,
) -> Result<PoResponseDto, ApiError> {
    let id: i64 = row.get("id");
    let supplier_id: i64 = row.get("supplier_id");
    let supplier_name: String = sqlx::query_scalar("SELECT name FROM parties WHERE id = $1")
        .bind(supplier_id)
        .fetch_optional(pool)
        .await
        .map_err(|_| ApiError::Internal)?
        .unwrap_or_default();
    let line_rows = sqlx::query(
        "SELECT id, purchase_order_id, inventory_item_id, item_name, quantity, \
                received_quantity, unit_cost, tax_rate_percent \
         FROM purchase_order_lines WHERE purchase_order_id = $1 ORDER BY id ASC",
    )
    .bind(id)
    .fetch_all(pool)
    .await
    .map_err(|_| ApiError::Internal)?;
    let lines = line_rows
        .iter()
        .map(|l| PoLineDto {
            id: l.get("id"),
            purchase_order_id: l.get("purchase_order_id"),
            inventory_item_id: l.get("inventory_item_id"),
            item_name: l.get("item_name"),
            quantity: l.get("quantity"),
            received_quantity: l.get("received_quantity"),
            unit_cost: l.get("unit_cost"),
            tax_rate_percent: l.get("tax_rate_percent"),
        })
        .collect();
    Ok(PoResponseDto {
        id,
        po_number: row.get("po_number"),
        supplier_id,
        supplier_name,
        status: row.get("status"),
        expected_date: row.get("expected_date"),
        subtotal: row.get("subtotal"),
        tax_total: row.get("tax_total"),
        grand_total: row.get("grand_total"),
        created_at: row.get("created_at"),
        lines,
    })
}

async fn list_purchase_orders(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<PoListQuery>,
) -> Result<Json<Vec<PoResponseDto>>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(INV_READ_ROLES)?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let rows =
        match query.supplier_id {
            Some(sid) => sqlx::query(
                "SELECT id, po_number, supplier_id, status, expected_date, subtotal, tax_total, \
                        grand_total, created_at \
                 FROM purchase_orders WHERE supplier_id = $1 ORDER BY created_at DESC, id DESC",
            )
            .bind(sid)
            .fetch_all(&pool)
            .await,
            None => sqlx::query(
                "SELECT id, po_number, supplier_id, status, expected_date, subtotal, tax_total, \
                        grand_total, created_at \
                 FROM purchase_orders ORDER BY created_at DESC, id DESC",
            )
            .fetch_all(&pool)
            .await,
        }
        .map_err(|_| ApiError::Internal)?;

    let mut out = Vec::with_capacity(rows.len());
    for row in &rows {
        out.push(load_po_view(&pool, row).await?);
    }
    Ok(Json(out))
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
    let lines = req
        .lines
        .filter(|v| !v.is_empty())
        .ok_or_else(|| ApiError::BadRequest("lines cannot be empty".to_string()))?;
    let today = ist_today();
    let seq_key = format!("PO-{}", today.year());
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;

    let po_id = retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
        let mut tx = pool.begin().await?;
        let party_type: Option<String> =
            sqlx::query_scalar("SELECT party_type FROM parties WHERE id = $1")
                .bind(supplier_id)
                .fetch_optional(&mut *tx)
                .await?;
        match party_type.as_deref() {
            None => {
                tx.rollback().await.ok();
                return Ok(Err(ApiError::BadRequest("Supplier not found".to_string())));
            }
            Some("SUPPLIER") | Some("BOTH") => {}
            Some(_) => {
                tx.rollback().await.ok();
                return Ok(Err(ApiError::BadRequest(
                    "Purchase orders require a supplier party".to_string(),
                )));
            }
        }

        let hundred = Decimal::from(100);
        let mut subtotal = Decimal::ZERO;
        let mut taxes = Decimal::ZERO;
        let mut resolved_lines = Vec::with_capacity(lines.len());
        for l in &lines {
            let item_id = match l.inventory_item_id {
                Some(id) => id,
                None => {
                    tx.rollback().await.ok();
                    return Ok(Err(ApiError::BadRequest(
                        "inventoryItemId is required".to_string(),
                    )));
                }
            };
            let qty = l.quantity.unwrap_or(Decimal::ZERO);
            let cost = l.unit_cost.unwrap_or(Decimal::from(-1));
            let tax_rate = l.tax_rate_percent.unwrap_or(Decimal::from(-1));
            if qty <= Decimal::ZERO || cost < Decimal::ZERO || !is_valid_gst_rate(tax_rate) {
                tx.rollback().await.ok();
                return Ok(Err(ApiError::BadRequest(
                    "Purchase order quantity, unit cost, or GST rate is invalid".to_string(),
                )));
            }
            let item_name: Option<String> =
                sqlx::query_scalar("SELECT name FROM inventory_items WHERE id = $1")
                    .bind(item_id)
                    .fetch_optional(&mut *tx)
                    .await?;
            let Some(item_name) = item_name else {
                tx.rollback().await.ok();
                return Ok(Err(ApiError::BadRequest(
                    "Purchase order inventory item not found".to_string(),
                )));
            };
            let line_sub = round2(qty * cost);
            let line_tax = round2((line_sub * tax_rate) / hundred);
            subtotal += line_sub;
            taxes += line_tax;
            resolved_lines.push((item_id, item_name, qty, cost, tax_rate));
        }

        let seq = next_sequence_value(&mut tx, &seq_key).await?;
        let pnum = po_number(today, seq);
        let grand_total = round2(subtotal + taxes);
        let po_id: i64 = sqlx::query_scalar(
            "INSERT INTO purchase_orders \
             (po_number, supplier_id, status, expected_date, subtotal, tax_total, grand_total) \
             VALUES ($1, $2, 'DRAFT', $3, $4, $5, $6) RETURNING id",
        )
        .bind(&pnum)
        .bind(supplier_id)
        .bind(req.expected_date)
        .bind(round2(subtotal))
        .bind(round2(taxes))
        .bind(grand_total)
        .fetch_one(&mut *tx)
        .await?;

        for (item_id, item_name, qty, cost, tax_rate) in resolved_lines {
            sqlx::query(
                "INSERT INTO purchase_order_lines \
                 (purchase_order_id, inventory_item_id, item_name, quantity, received_quantity, \
                  unit_cost, tax_rate_percent) \
                 VALUES ($1, $2, $3, $4, 0, $5, $6)",
            )
            .bind(po_id)
            .bind(item_id)
            .bind(&item_name)
            .bind(qty)
            .bind(cost)
            .bind(tax_rate)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok::<Result<i64, ApiError>, sqlx::Error>(Ok(po_id))
    })
    .await
    .map_err(|_| ApiError::Internal)??;

    let row = sqlx::query(
        "SELECT id, po_number, supplier_id, status, expected_date, subtotal, tax_total, \
                grand_total, created_at FROM purchase_orders WHERE id = $1",
    )
    .bind(po_id)
    .fetch_one(&pool)
    .await
    .map_err(|_| ApiError::Internal)?;
    Ok((StatusCode::CREATED, Json(load_po_view(&pool, &row).await?)))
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
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;

    let row = retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
        let mut tx = pool.begin().await?;
        let current: Option<String> =
            sqlx::query_scalar("SELECT status FROM purchase_orders WHERE id = $1")
                .bind(id)
                .fetch_optional(&mut *tx)
                .await?;
        let Some(cur) = current else {
            tx.rollback().await.ok();
            return Ok(Err(ApiError::BadRequest(
                "Purchase order not found".to_string(),
            )));
        };
        let valid = (cur == "DRAFT" && next == "SENT")
            || ((cur == "SENT" || cur == "PARTIALLY_RECEIVED") && next == "CANCELLED");
        if !valid {
            tx.rollback().await.ok();
            return Ok(Err(ApiError::BadRequest(
                "Invalid purchase order status transition".to_string(),
            )));
        }
        let updated = sqlx::query(
            "UPDATE purchase_orders SET status = $2 WHERE id = $1 \
             RETURNING id, po_number, supplier_id, status, expected_date, subtotal, tax_total, \
                       grand_total, created_at",
        )
        .bind(id)
        .bind(&next)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok::<Result<sqlx::postgres::PgRow, ApiError>, sqlx::Error>(Ok(updated))
    })
    .await
    .map_err(|_| ApiError::Internal)??;

    Ok(Json(load_po_view(&pool, &row).await?))
}

async fn receive_purchase_order(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<PoReceiptRequest>,
) -> Result<Json<PoResponseDto>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(INV_WRITE_ROLES)?;
    let receipts = req
        .lines
        .filter(|v| !v.is_empty())
        .ok_or_else(|| ApiError::BadRequest("lines cannot be empty".to_string()))?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;

    let row = retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
        let mut tx = pool.begin().await?;
        let po_row = sqlx::query("SELECT po_number, status FROM purchase_orders WHERE id = $1")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
        let Some(po_row) = po_row else {
            tx.rollback().await.ok();
            return Ok(Err(ApiError::BadRequest(
                "Purchase order not found".to_string(),
            )));
        };
        let status: String = po_row.get("status");
        let po_num: String = po_row.get::<Option<String>, _>("po_number").unwrap_or_default();
        if status != "SENT" && status != "PARTIALLY_RECEIVED" {
            tx.rollback().await.ok();
            return Ok(Err(ApiError::BadRequest(
                "Only sent or partially received purchase orders can be received".to_string(),
            )));
        }

        let mut seen = HashSet::new();
        for rec in &receipts {
            let line_id = match rec.line_id {
                Some(lid) => lid,
                None => {
                    tx.rollback().await.ok();
                    return Ok(Err(ApiError::BadRequest("lineId is required".to_string())));
                }
            };
            if !seen.insert(line_id) {
                tx.rollback().await.ok();
                return Ok(Err(ApiError::BadRequest(
                    "Each purchase order line can appear only once per receipt".to_string(),
                )));
            }
            let qty = rec.quantity.unwrap_or(Decimal::ZERO);
            let line_row = sqlx::query(
                "SELECT inventory_item_id, quantity, received_quantity \
                 FROM purchase_order_lines WHERE id = $1 AND purchase_order_id = $2",
            )
            .bind(line_id)
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
            let Some(lr) = line_row else {
                tx.rollback().await.ok();
                return Ok(Err(ApiError::BadRequest(
                    "Purchase order line not found".to_string(),
                )));
            };
            let total_qty: Decimal = lr.get("quantity");
            let already_rec: Decimal = lr.get("received_quantity");
            if qty <= Decimal::ZERO || already_rec + qty > total_qty {
                tx.rollback().await.ok();
                return Ok(Err(ApiError::BadRequest(
                    "Received quantity exceeds the outstanding purchase order quantity".to_string(),
                )));
            }
            let item_id: i64 = lr.get("inventory_item_id");
            let item_row = sqlx::query(
                "SELECT current_stock, version FROM inventory_items WHERE id = $1",
            )
            .bind(item_id)
            .fetch_optional(&mut *tx)
            .await?;
            let Some(ir) = item_row else {
                tx.rollback().await.ok();
                return Ok(Err(ApiError::BadRequest(
                    "Purchase order inventory item no longer exists".to_string(),
                )));
            };
            let cur_stock: Decimal = ir.get("current_stock");
            let version: i64 = ir.get("version");
            sqlx::query(
                "UPDATE inventory_items SET current_stock = $2, version = $3, updated_at = $4 WHERE id = $1",
            )
            .bind(item_id)
            .bind(cur_stock + qty)
            .bind(version + 1)
            .bind(Utc::now().naive_utc())
            .execute(&mut *tx)
            .await?;
            sqlx::query("UPDATE purchase_order_lines SET received_quantity = $2 WHERE id = $1")
                .bind(line_id)
                .bind(already_rec + qty)
                .execute(&mut *tx)
                .await?;
            sqlx::query(
                "INSERT INTO stock_movements \
                 (inventory_item_id, movement_type, quantity_delta, reason, reference_type, \
                  reference_id, actor_username) \
                 VALUES ($1, 'PURCHASE_RECEIPT', $2, $3, 'PURCHASE_ORDER', $4, $5)",
            )
            .bind(item_id)
            .bind(qty)
            .bind(format!("Goods received against {po_num}"))
            .bind(id)
            .bind(&actor.username)
            .execute(&mut *tx)
            .await?;
        }

        let remaining: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM purchase_order_lines \
             WHERE purchase_order_id = $1 AND received_quantity < quantity",
        )
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
        let next_status = if remaining == 0 {
            "RECEIVED"
        } else {
            "PARTIALLY_RECEIVED"
        };
        let updated = sqlx::query(
            "UPDATE purchase_orders SET status = $2 WHERE id = $1 \
             RETURNING id, po_number, supplier_id, status, expected_date, subtotal, tax_total, \
                       grand_total, created_at",
        )
        .bind(id)
        .bind(next_status)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok::<Result<sqlx::postgres::PgRow, ApiError>, sqlx::Error>(Ok(updated))
    })
    .await
    .map_err(|_| ApiError::Internal)??;

    Ok(Json(load_po_view(&pool, &row).await?))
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
