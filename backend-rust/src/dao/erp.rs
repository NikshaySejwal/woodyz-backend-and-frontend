use std::collections::HashSet;

use chrono::{Datelike, NaiveDate, Utc};
use rust_decimal::Decimal;
use sqlx::{PgPool, Row};

use crate::{
    auth::Role,
    dao::{
        dynamo_client::pad_id,
        manufacturing::map_pg_invoice,
        map_dynamo_err,
        models::{
            BillingPaymentRecord, ExpenseRecord, IdSentinel, InventoryItemRecord,
            MfgEstimateRecord, MfgInvoiceRecord, MfgJobRecord, MfgQuoteRecord, OrderRecord,
            PartyRecord, PoLineRecord, ProductRecord, PurchaseOrderRecord, StockMovementRecord,
        },
        Dao,
    },
    db::{is_sqlx_occ_retryable, retry_occ, DEFAULT_OCC_MAX_ATTEMPTS},
    error::ApiError,
    routes::admin_search::AdminSearchResultDto,
    sequences::{fiscal_number, fiscal_year_start, ist_today, next_sequence_value, po_number},
};

const DDB_CAS_ATTEMPTS: usize = 5;

fn round2(val: Decimal) -> Decimal {
    val.round_dp_with_strategy(2, rust_decimal::RoundingStrategy::MidpointAwayFromZero)
}

fn map_pg_item(row: &sqlx::postgres::PgRow) -> InventoryItemRecord {
    InventoryItemRecord {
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

fn map_pg_movement(row: &sqlx::postgres::PgRow) -> StockMovementRecord {
    StockMovementRecord {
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

fn map_pg_party(row: &sqlx::postgres::PgRow) -> PartyRecord {
    PartyRecord {
        id: row.get("id"),
        party_type: row.get("party_type"),
        name: row.get("name"),
        business_name: row.get("business_name"),
        phone: row.get("phone"),
        email: row.get("email"),
        normalized_phone: row.try_get("normalized_phone").ok().flatten(),
        normalized_email: row.try_get("normalized_email").ok().flatten(),
        gstin: row.get("gstin"),
        billing_address: row.get("billing_address"),
        shipping_address: row.get("shipping_address"),
        state_code: row.get("state_code"),
        opening_balance: row.get("opening_balance"),
        notes: row.get("notes"),
    }
}

fn map_pg_payment(row: &sqlx::postgres::PgRow) -> BillingPaymentRecord {
    BillingPaymentRecord {
        id: row.get("id"),
        invoice_id: row.get("invoice_id"),
        party_id: row.get("party_id"),
        payment_date: row.get("payment_date"),
        amount: row.get("amount"),
        method: row.get("method"),
        reference_no: row.get("reference_no"),
        notes: row.get("notes"),
        actor_username: row.get("actor_username"),
    }
}

fn map_pg_expense(row: &sqlx::postgres::PgRow) -> ExpenseRecord {
    ExpenseRecord {
        id: row.get("id"),
        expense_date: row.get("expense_date"),
        category: row.get("category"),
        supplier_id: row.get("supplier_id"),
        amount: row.get("amount"),
        gst_amount: row.get("gst_amount"),
        payment_method: row.get("payment_method"),
        reference_no: row.get("reference_no"),
        notes: row.get("notes"),
        actor_username: row.get("actor_username"),
    }
}

pub struct InventoryItemInput {
    pub sku: String,
    pub name: String,
    pub item_type: String,
    pub category: String,
    pub unit: String,
    pub opening_stock: Decimal,
    pub reorder_level: Decimal,
    pub unit_cost: Decimal,
    pub product_id: Option<i64>,
}

pub struct PartyInput {
    pub party_type: String,
    pub name: String,
    pub business_name: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub normalized_phone: Option<String>,
    pub normalized_email: Option<String>,
    pub gstin: Option<String>,
    pub billing_address: Option<String>,
    pub shipping_address: Option<String>,
    pub state_code: Option<String>,
    pub opening_balance: Decimal,
    pub notes: Option<String>,
}

pub struct PartyBalances {
    pub receivable_sum: Decimal,
    pub payable_sum: Decimal,
}

pub struct PoLineCreateInput {
    pub inventory_item_id: i64,
    pub quantity: Decimal,
    pub unit_cost: Decimal,
    pub tax_rate_percent: Decimal,
}

pub struct BillingDraftInput {
    pub estimate_id: Option<i64>,
    pub party_id: i64,
    pub customer_name: String,
    pub customer_gstin: Option<String>,
    pub customer_state_code: Option<String>,
    pub billing_address: Option<String>,
    pub shipping_address: Option<String>,
    pub order_id: Option<i64>,
    pub job_id: Option<i64>,
    pub invoice_date: NaiveDate,
    pub tax_mode: String,
    pub line_items_json: String,
    pub subtotal: Decimal,
    pub discount_total: Decimal,
    pub cgst: Decimal,
    pub sgst: Decimal,
    pub igst: Decimal,
    pub grand_total: Decimal,
}

pub struct BillingSummaryTotals {
    pub billed: Decimal,
    pub collected: Decimal,
    pub unpaid_invoices: i64,
}

pub struct BillingPaymentInput {
    pub invoice_id: i64,
    pub payment_date: NaiveDate,
    pub amount: Decimal,
    pub method: String,
    pub reference_no: Option<String>,
    pub notes: Option<String>,
    pub actor_username: String,
}

pub struct ExpenseInput {
    pub expense_date: NaiveDate,
    pub category: String,
    pub supplier_id: Option<i64>,
    pub amount: Decimal,
    pub gst_amount: Decimal,
    pub payment_method: String,
    pub reference_no: Option<String>,
    pub notes: Option<String>,
    pub actor_username: String,
}

fn contains_lower(hay: Option<&str>, needle: &str) -> bool {
    hay.is_some_and(|s| s.to_lowercase().contains(needle))
}

impl Dao {
    // ---- Inventory ----

    pub async fn list_inventory_items(&self) -> Result<Vec<InventoryItemRecord>, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let mut items: Vec<InventoryItemRecord> = ddb
                    .query_gsi1_json("INV_ITEMS", None, true, None)
                    .await
                    .map_err(map_dynamo_err)?;
                items.sort_by(|a, b| (&a.name, a.id).cmp(&(&b.name, b.id)));
                Ok(items)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let rows = sqlx::query(
                    "SELECT id, sku, name, item_type, category, unit, current_stock, reserved_stock, \
                            reorder_level, unit_cost, product_id, version, updated_at \
                     FROM inventory_items ORDER BY name ASC, id ASC",
                )
                .fetch_all(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok(rows.iter().map(map_pg_item).collect())
            }
        }
    }

    pub async fn create_inventory_item(
        &self,
        input: InventoryItemInput,
        actor_username: &str,
    ) -> Result<InventoryItemRecord, ApiError> {
        let now = Utc::now().naive_utc();
        match self {
            Self::Dynamo(ddb) => {
                let sku_key = format!("INV_SKU#{}", input.sku.to_ascii_lowercase());
                if ddb
                    .exists(&sku_key, "UNIQUE")
                    .await
                    .map_err(map_dynamo_err)?
                {
                    return Err(ApiError::BadRequest("SKU is already in use".to_string()));
                }
                if let Some(pid) = input.product_id {
                    let prod_ok = input.item_type == "FINISHED_GOOD"
                        && ddb
                            .exists(&format!("PRODUCT#{}", pad_id(pid)), "META")
                            .await
                            .map_err(map_dynamo_err)?;
                    if !prod_ok {
                        return Err(ApiError::BadRequest(
                            "Linked product must exist and be a finished good".to_string(),
                        ));
                    }
                }
                let id = ddb
                    .next_id("inventory_items")
                    .await
                    .map_err(map_dynamo_err)?;
                let rec = InventoryItemRecord {
                    id,
                    sku: input.sku,
                    name: input.name,
                    item_type: input.item_type,
                    category: input.category,
                    unit: input.unit,
                    current_stock: input.opening_stock,
                    reserved_stock: Decimal::ZERO,
                    reorder_level: input.reorder_level,
                    unit_cost: input.unit_cost,
                    product_id: input.product_id,
                    version: 0,
                    updated_at: now,
                };
                let pid = pad_id(id);
                let mut txs = vec![
                    ddb.tx_put_json(
                        &format!("INV_ITEM#{pid}"),
                        "META",
                        Some(("INV_ITEMS", &pid)),
                        None,
                        &rec,
                        true,
                    )
                    .map_err(map_dynamo_err)?,
                    ddb.tx_put_json(&sku_key, "UNIQUE", None, None, &IdSentinel { id }, true)
                        .map_err(map_dynamo_err)?,
                ];
                if input.opening_stock > Decimal::ZERO {
                    let mid = ddb
                        .next_id("stock_movements")
                        .await
                        .map_err(map_dynamo_err)?;
                    let mov = StockMovementRecord {
                        id: mid,
                        inventory_item_id: id,
                        movement_type: "OPENING".to_string(),
                        quantity_delta: input.opening_stock,
                        reason: "Opening stock".to_string(),
                        reference_type: Some("INVENTORY_ITEM".to_string()),
                        reference_id: Some(id),
                        actor_username: actor_username.to_string(),
                        created_at: now,
                    };
                    let mpid = pad_id(mid);
                    txs.push(
                        ddb.tx_put_json(
                            &format!("INV_MOV#{mpid}"),
                            "META",
                            Some(("INV_MOVS", &mpid)),
                            None,
                            &mov,
                            true,
                        )
                        .map_err(map_dynamo_err)?,
                    );
                }
                if !ddb.transact_write(txs).await.map_err(map_dynamo_err)? {
                    return Err(ApiError::BadRequest("SKU is already in use".to_string()));
                }
                Ok(rec)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
                    let mut tx = pool.begin().await?;
                    let sku_taken: bool = sqlx::query_scalar(
                        "SELECT EXISTS(SELECT 1 FROM inventory_items WHERE LOWER(sku) = LOWER($1))",
                    )
                    .bind(&input.sku)
                    .fetch_one(&mut *tx)
                    .await?;
                    if sku_taken {
                        tx.rollback().await.ok();
                        return Ok(Err(ApiError::BadRequest(
                            "SKU is already in use".to_string(),
                        )));
                    }
                    if let Some(pid) = input.product_id {
                        let prod_ok = input.item_type == "FINISHED_GOOD"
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
                    .bind(&input.sku)
                    .bind(&input.name)
                    .bind(&input.item_type)
                    .bind(&input.category)
                    .bind(&input.unit)
                    .bind(input.opening_stock)
                    .bind(input.reorder_level)
                    .bind(input.unit_cost)
                    .bind(input.product_id)
                    .bind(now)
                    .fetch_one(&mut *tx)
                    .await?;
                    let item_id: i64 = row.get("id");
                    if input.opening_stock > Decimal::ZERO {
                        sqlx::query(
                            "INSERT INTO stock_movements \
                             (inventory_item_id, movement_type, quantity_delta, reason, reference_type, \
                              reference_id, actor_username) \
                             VALUES ($1, 'OPENING', $2, 'Opening stock', 'INVENTORY_ITEM', $1, $3)",
                        )
                        .bind(item_id)
                        .bind(input.opening_stock)
                        .bind(actor_username)
                        .execute(&mut *tx)
                        .await?;
                    }
                    tx.commit().await?;
                    Ok::<Result<InventoryItemRecord, ApiError>, sqlx::Error>(Ok(map_pg_item(&row)))
                })
                .await
                .map_err(|_| ApiError::Internal)?
            }
        }
    }

    pub async fn update_inventory_item(
        &self,
        id: i64,
        input: InventoryItemInput,
    ) -> Result<InventoryItemRecord, ApiError> {
        let now = Utc::now().naive_utc();
        match self {
            Self::Dynamo(ddb) => {
                let pid = pad_id(id);
                let pk = format!("INV_ITEM#{pid}");
                for _ in 0..DDB_CAS_ATTEMPTS {
                    let Some((mut cur, raw)): Option<(InventoryItemRecord, String)> = ddb
                        .get_json_raw(&pk, "META")
                        .await
                        .map_err(map_dynamo_err)?
                    else {
                        return Err(ApiError::BadRequest("Inventory item not found".to_string()));
                    };
                    let sku_changed = !cur.sku.eq_ignore_ascii_case(&input.sku);
                    let new_sku_key = format!("INV_SKU#{}", input.sku.to_ascii_lowercase());
                    let old_sku_key = format!("INV_SKU#{}", cur.sku.to_ascii_lowercase());
                    if sku_changed
                        && ddb
                            .exists(&new_sku_key, "UNIQUE")
                            .await
                            .map_err(map_dynamo_err)?
                    {
                        return Err(ApiError::BadRequest("SKU is already in use".to_string()));
                    }
                    if cur.current_stock != input.opening_stock {
                        return Err(ApiError::BadRequest(
                            "Stock changes must use the adjustment endpoint".to_string(),
                        ));
                    }
                    if let Some(prod_id) = input.product_id {
                        let prod_ok = input.item_type == "FINISHED_GOOD"
                            && ddb
                                .exists(&format!("PRODUCT#{}", pad_id(prod_id)), "META")
                                .await
                                .map_err(map_dynamo_err)?;
                        if !prod_ok {
                            return Err(ApiError::BadRequest(
                                "Linked product must exist and be a finished good".to_string(),
                            ));
                        }
                    }
                    cur.sku = input.sku.clone();
                    cur.name = input.name.clone();
                    cur.item_type = input.item_type.clone();
                    cur.category = input.category.clone();
                    cur.unit = input.unit.clone();
                    cur.reorder_level = input.reorder_level;
                    cur.unit_cost = input.unit_cost;
                    cur.product_id = input.product_id;
                    cur.version += 1;
                    cur.updated_at = now;
                    let mut txs = vec![ddb
                        .tx_put_json_cas(&pk, "META", Some(("INV_ITEMS", &pid)), None, &cur, &raw)
                        .map_err(map_dynamo_err)?];
                    if sku_changed {
                        txs.push(
                            ddb.tx_put_json(
                                &new_sku_key,
                                "UNIQUE",
                                None,
                                None,
                                &IdSentinel { id },
                                true,
                            )
                            .map_err(map_dynamo_err)?,
                        );
                        txs.push(
                            ddb.tx_delete(&old_sku_key, "UNIQUE")
                                .map_err(map_dynamo_err)?,
                        );
                    }
                    if ddb.transact_write(txs).await.map_err(map_dynamo_err)? {
                        return Ok(cur);
                    }
                }
                Err(ApiError::Internal)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
                    let mut tx = pool.begin().await?;
                    let existing = sqlx::query(
                        "SELECT sku, current_stock, version FROM inventory_items WHERE id = $1",
                    )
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
                    if !old_sku.eq_ignore_ascii_case(&input.sku) {
                        let taken: bool = sqlx::query_scalar(
                            "SELECT EXISTS(SELECT 1 FROM inventory_items WHERE LOWER(sku) = LOWER($1))",
                        )
                        .bind(&input.sku)
                        .fetch_one(&mut *tx)
                        .await?;
                        if taken {
                            tx.rollback().await.ok();
                            return Ok(Err(ApiError::BadRequest(
                                "SKU is already in use".to_string(),
                            )));
                        }
                    }
                    if cur_stock != input.opening_stock {
                        tx.rollback().await.ok();
                        return Ok(Err(ApiError::BadRequest(
                            "Stock changes must use the adjustment endpoint".to_string(),
                        )));
                    }
                    if let Some(prod_id) = input.product_id {
                        let prod_ok = input.item_type == "FINISHED_GOOD"
                            && sqlx::query_scalar::<_, bool>(
                                "SELECT EXISTS(SELECT 1 FROM products WHERE id = $1)",
                            )
                            .bind(prod_id)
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
                    .bind(&input.sku)
                    .bind(&input.name)
                    .bind(&input.item_type)
                    .bind(&input.category)
                    .bind(&input.unit)
                    .bind(input.reorder_level)
                    .bind(input.unit_cost)
                    .bind(input.product_id)
                    .bind(version + 1)
                    .bind(now)
                    .fetch_one(&mut *tx)
                    .await?;
                    tx.commit().await?;
                    Ok::<Result<InventoryItemRecord, ApiError>, sqlx::Error>(Ok(map_pg_item(&updated)))
                })
                .await
                .map_err(|_| ApiError::Internal)?
            }
        }
    }

    pub async fn adjust_inventory_stock(
        &self,
        item_id: i64,
        delta: Decimal,
        reason: &str,
        actor_username: &str,
    ) -> Result<InventoryItemRecord, ApiError> {
        let now = Utc::now().naive_utc();
        match self {
            Self::Dynamo(ddb) => {
                let pid = pad_id(item_id);
                let pk = format!("INV_ITEM#{pid}");
                for _ in 0..DDB_CAS_ATTEMPTS {
                    let Some((mut cur, raw)): Option<(InventoryItemRecord, String)> = ddb
                        .get_json_raw(&pk, "META")
                        .await
                        .map_err(map_dynamo_err)?
                    else {
                        return Err(ApiError::BadRequest("Inventory item not found".to_string()));
                    };
                    let next = cur.current_stock + delta;
                    if next < Decimal::ZERO || next < cur.reserved_stock {
                        return Err(ApiError::BadRequest(
                            "Adjustment cannot reduce stock below reserved quantity".to_string(),
                        ));
                    }
                    cur.current_stock = next;
                    cur.version += 1;
                    cur.updated_at = now;
                    let mid = ddb
                        .next_id("stock_movements")
                        .await
                        .map_err(map_dynamo_err)?;
                    let mov = StockMovementRecord {
                        id: mid,
                        inventory_item_id: item_id,
                        movement_type: "ADJUSTMENT".to_string(),
                        quantity_delta: delta,
                        reason: reason.to_string(),
                        reference_type: None,
                        reference_id: None,
                        actor_username: actor_username.to_string(),
                        created_at: now,
                    };
                    let mpid = pad_id(mid);
                    let txs = vec![
                        ddb.tx_put_json_cas(
                            &pk,
                            "META",
                            Some(("INV_ITEMS", &pid)),
                            None,
                            &cur,
                            &raw,
                        )
                        .map_err(map_dynamo_err)?,
                        ddb.tx_put_json(
                            &format!("INV_MOV#{mpid}"),
                            "META",
                            Some(("INV_MOVS", &mpid)),
                            None,
                            &mov,
                            true,
                        )
                        .map_err(map_dynamo_err)?,
                    ];
                    if ddb.transact_write(txs).await.map_err(map_dynamo_err)? {
                        return Ok(cur);
                    }
                }
                Err(ApiError::Internal)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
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
                    .bind(now)
                    .fetch_one(&mut *tx)
                    .await?;
                    sqlx::query(
                        "INSERT INTO stock_movements \
                         (inventory_item_id, movement_type, quantity_delta, reason, actor_username) \
                         VALUES ($1, 'ADJUSTMENT', $2, $3, $4)",
                    )
                    .bind(item_id)
                    .bind(delta)
                    .bind(reason)
                    .bind(actor_username)
                    .execute(&mut *tx)
                    .await?;
                    tx.commit().await?;
                    Ok::<Result<InventoryItemRecord, ApiError>, sqlx::Error>(Ok(map_pg_item(&updated)))
                })
                .await
                .map_err(|_| ApiError::Internal)?
            }
        }
    }

    pub async fn list_stock_movements(
        &self,
        item_id: Option<i64>,
        movement_type: Option<&str>,
    ) -> Result<Vec<StockMovementRecord>, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let mut rows: Vec<StockMovementRecord> = ddb
                    .query_gsi1_json("INV_MOVS", None, false, None)
                    .await
                    .map_err(map_dynamo_err)?;
                if let Some(iid) = item_id {
                    rows.retain(|m| m.inventory_item_id == iid);
                } else if let Some(mt) = movement_type {
                    rows.retain(|m| m.movement_type == mt);
                }
                rows.sort_by_key(|a| std::cmp::Reverse((a.created_at, a.id)));
                rows.truncate(500);
                Ok(rows)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let rows = if let Some(iid) = item_id {
                    sqlx::query(
                        "SELECT id, inventory_item_id, movement_type, quantity_delta, reason, reference_type, \
                                reference_id, actor_username, created_at \
                         FROM stock_movements WHERE inventory_item_id = $1 \
                         ORDER BY created_at DESC, id DESC LIMIT 500",
                    )
                    .bind(iid)
                    .fetch_all(&pool)
                    .await
                } else if let Some(mt) = movement_type {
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
                Ok(rows.iter().map(map_pg_movement).collect())
            }
        }
    }

    pub async fn count_low_stock_items(&self) -> Result<i64, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let items: Vec<InventoryItemRecord> = ddb
                    .query_gsi1_json("INV_ITEMS", None, true, None)
                    .await
                    .map_err(map_dynamo_err)?;
                Ok(items
                    .iter()
                    .filter(|i| i.current_stock <= i.reorder_level)
                    .count() as i64)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                sqlx::query_scalar(
                    "SELECT COUNT(*) FROM inventory_items WHERE current_stock <= reorder_level",
                )
                .fetch_one(&pool)
                .await
                .map_err(|_| ApiError::Internal)
            }
        }
    }

    // ---- Parties ----

    pub async fn get_party(&self, id: i64) -> Result<Option<PartyRecord>, ApiError> {
        match self {
            Self::Dynamo(ddb) => ddb
                .get_json(&format!("PARTY#{}", pad_id(id)), "META")
                .await
                .map_err(map_dynamo_err),
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let row = sqlx::query(
                    "SELECT id, party_type, name, business_name, phone, email, normalized_phone, \
                            normalized_email, gstin, billing_address, shipping_address, state_code, \
                            opening_balance, notes FROM parties WHERE id = $1",
                )
                .bind(id)
                .fetch_optional(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok(row.as_ref().map(map_pg_party))
            }
        }
    }

    pub async fn list_parties(
        &self,
        party_type: Option<&str>,
    ) -> Result<Vec<(PartyRecord, PartyBalances)>, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let mut parties: Vec<PartyRecord> = ddb
                    .query_gsi1_json("PARTIES", None, true, None)
                    .await
                    .map_err(map_dynamo_err)?;
                if let Some(t) = party_type {
                    parties.retain(|p| p.party_type == t || p.party_type == "BOTH");
                }
                parties.sort_by(|a, b| (&a.name, a.id).cmp(&(&b.name, b.id)));
                let invoices: Vec<MfgInvoiceRecord> = ddb
                    .query_gsi1_json("MFG_INVS", None, true, None)
                    .await
                    .map_err(map_dynamo_err)?;
                let pos: Vec<PurchaseOrderRecord> = ddb
                    .query_gsi1_json("POS", None, true, None)
                    .await
                    .map_err(map_dynamo_err)?;
                Ok(parties
                    .into_iter()
                    .map(|p| {
                        let b = compute_ddb_party_balances(&p, &invoices, &pos);
                        (p, b)
                    })
                    .collect())
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let rows = match party_type {
                    Some(t) => sqlx::query(
                        "SELECT id, party_type, name, business_name, phone, email, normalized_phone, \
                                normalized_email, gstin, billing_address, shipping_address, state_code, \
                                opening_balance, notes \
                         FROM parties WHERE party_type IN ($1, 'BOTH') ORDER BY name ASC, id ASC",
                    )
                    .bind(t)
                    .fetch_all(&pool)
                    .await,
                    None => sqlx::query(
                        "SELECT id, party_type, name, business_name, phone, email, normalized_phone, \
                                normalized_email, gstin, billing_address, shipping_address, state_code, \
                                opening_balance, notes \
                         FROM parties ORDER BY name ASC, id ASC",
                    )
                    .fetch_all(&pool)
                    .await,
                }
                .map_err(|_| ApiError::Internal)?;
                let mut out = Vec::with_capacity(rows.len());
                for row in &rows {
                    let p = map_pg_party(row);
                    let b = pg_party_balances(&pool, p.id, &p.party_type).await?;
                    out.push((p, b));
                }
                Ok(out)
            }
        }
    }

    pub async fn find_duplicate_parties(
        &self,
        norm_phone: Option<&str>,
        norm_email: Option<&str>,
        exclude_id: Option<i64>,
    ) -> Result<Vec<(PartyRecord, PartyBalances)>, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let parties: Vec<PartyRecord> = ddb
                    .query_gsi1_json("PARTIES", None, true, None)
                    .await
                    .map_err(map_dynamo_err)?;
                let invoices: Vec<MfgInvoiceRecord> = ddb
                    .query_gsi1_json("MFG_INVS", None, true, None)
                    .await
                    .map_err(map_dynamo_err)?;
                let pos: Vec<PurchaseOrderRecord> = ddb
                    .query_gsi1_json("POS", None, true, None)
                    .await
                    .map_err(map_dynamo_err)?;
                let mut seen = HashSet::new();
                let mut out = Vec::new();
                if let Some(phone) = norm_phone {
                    if let Some(p) = parties
                        .iter()
                        .find(|p| p.normalized_phone.as_deref() == Some(phone))
                    {
                        if Some(p.id) != exclude_id && seen.insert(p.id) {
                            let b = compute_ddb_party_balances(p, &invoices, &pos);
                            out.push((p.clone(), b));
                        }
                    }
                }
                if let Some(email) = norm_email {
                    if let Some(p) = parties
                        .iter()
                        .find(|p| p.normalized_email.as_deref() == Some(email))
                    {
                        if Some(p.id) != exclude_id && seen.insert(p.id) {
                            let b = compute_ddb_party_balances(p, &invoices, &pos);
                            out.push((p.clone(), b));
                        }
                    }
                }
                Ok(out)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let mut seen = HashSet::new();
                let mut out = Vec::new();
                if let Some(phone) = norm_phone {
                    if let Some(row) = sqlx::query(
                        "SELECT id, party_type, name, business_name, phone, email, normalized_phone, \
                                normalized_email, gstin, billing_address, shipping_address, state_code, \
                                opening_balance, notes FROM parties WHERE normalized_phone = $1 LIMIT 1",
                    )
                    .bind(phone)
                    .fetch_optional(&pool)
                    .await
                    .map_err(|_| ApiError::Internal)?
                    {
                        let p = map_pg_party(&row);
                        if Some(p.id) != exclude_id && seen.insert(p.id) {
                            let b = pg_party_balances(&pool, p.id, &p.party_type).await?;
                            out.push((p, b));
                        }
                    }
                }
                if let Some(email) = norm_email {
                    if let Some(row) = sqlx::query(
                        "SELECT id, party_type, name, business_name, phone, email, normalized_phone, \
                                normalized_email, gstin, billing_address, shipping_address, state_code, \
                                opening_balance, notes FROM parties WHERE normalized_email = $1 LIMIT 1",
                    )
                    .bind(email)
                    .fetch_optional(&pool)
                    .await
                    .map_err(|_| ApiError::Internal)?
                    {
                        let p = map_pg_party(&row);
                        if Some(p.id) != exclude_id && seen.insert(p.id) {
                            let b = pg_party_balances(&pool, p.id, &p.party_type).await?;
                            out.push((p, b));
                        }
                    }
                }
                Ok(out)
            }
        }
    }

    pub async fn save_party(
        &self,
        id: Option<i64>,
        input: PartyInput,
    ) -> Result<(PartyRecord, PartyBalances), ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let party_id = match id {
                    Some(existing_id) => {
                        if !ddb
                            .exists(&format!("PARTY#{}", pad_id(existing_id)), "META")
                            .await
                            .map_err(map_dynamo_err)?
                        {
                            return Err(ApiError::BadRequest("Party not found".to_string()));
                        }
                        existing_id
                    }
                    None => ddb.next_id("parties").await.map_err(map_dynamo_err)?,
                };
                let rec = PartyRecord {
                    id: party_id,
                    party_type: input.party_type,
                    name: input.name,
                    business_name: input.business_name,
                    phone: input.phone,
                    email: input.email,
                    normalized_phone: input.normalized_phone,
                    normalized_email: input.normalized_email,
                    gstin: input.gstin,
                    billing_address: input.billing_address,
                    shipping_address: input.shipping_address,
                    state_code: input.state_code,
                    opening_balance: input.opening_balance,
                    notes: input.notes,
                };
                let pid = pad_id(party_id);
                ddb.put_json(
                    &format!("PARTY#{pid}"),
                    "META",
                    Some(("PARTIES", &pid)),
                    None,
                    &rec,
                )
                .await
                .map_err(map_dynamo_err)?;
                let balances = if id.is_some() {
                    let invoices: Vec<MfgInvoiceRecord> = ddb
                        .query_gsi1_json("MFG_INVS", None, true, None)
                        .await
                        .map_err(map_dynamo_err)?;
                    let pos: Vec<PurchaseOrderRecord> = ddb
                        .query_gsi1_json("POS", None, true, None)
                        .await
                        .map_err(map_dynamo_err)?;
                    compute_ddb_party_balances(&rec, &invoices, &pos)
                } else {
                    PartyBalances {
                        receivable_sum: Decimal::ZERO,
                        payable_sum: Decimal::ZERO,
                    }
                };
                Ok((rec, balances))
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let row = match id {
                    None => sqlx::query(
                        "INSERT INTO parties \
                         (party_type, name, business_name, phone, email, normalized_phone, normalized_email, \
                          gstin, billing_address, shipping_address, state_code, opening_balance, notes) \
                         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13) \
                         RETURNING id, party_type, name, business_name, phone, email, normalized_phone, \
                                   normalized_email, gstin, billing_address, shipping_address, state_code, \
                                   opening_balance, notes",
                    )
                    .bind(&input.party_type)
                    .bind(&input.name)
                    .bind(input.business_name.as_deref())
                    .bind(input.phone.as_deref())
                    .bind(input.email.as_deref())
                    .bind(input.normalized_phone.as_deref())
                    .bind(input.normalized_email.as_deref())
                    .bind(input.gstin.as_deref())
                    .bind(input.billing_address.as_deref())
                    .bind(input.shipping_address.as_deref())
                    .bind(input.state_code.as_deref())
                    .bind(input.opening_balance)
                    .bind(input.notes.as_deref())
                    .fetch_one(&pool)
                    .await
                    .map_err(|_| ApiError::Internal)?,
                    Some(existing_id) => sqlx::query(
                        "UPDATE parties SET party_type=$2, name=$3, business_name=$4, phone=$5, email=$6, \
                         normalized_phone=$7, normalized_email=$8, gstin=$9, billing_address=$10, \
                         shipping_address=$11, state_code=$12, opening_balance=$13, notes=$14 \
                         WHERE id = $1 \
                         RETURNING id, party_type, name, business_name, phone, email, normalized_phone, \
                                   normalized_email, gstin, billing_address, shipping_address, state_code, \
                                   opening_balance, notes",
                    )
                    .bind(existing_id)
                    .bind(&input.party_type)
                    .bind(&input.name)
                    .bind(input.business_name.as_deref())
                    .bind(input.phone.as_deref())
                    .bind(input.email.as_deref())
                    .bind(input.normalized_phone.as_deref())
                    .bind(input.normalized_email.as_deref())
                    .bind(input.gstin.as_deref())
                    .bind(input.billing_address.as_deref())
                    .bind(input.shipping_address.as_deref())
                    .bind(input.state_code.as_deref())
                    .bind(input.opening_balance)
                    .bind(input.notes.as_deref())
                    .fetch_optional(&pool)
                    .await
                    .map_err(|_| ApiError::Internal)?
                    .ok_or_else(|| ApiError::BadRequest("Party not found".to_string()))?,
                };
                let p = map_pg_party(&row);
                let b = pg_party_balances(&pool, p.id, &p.party_type).await?;
                Ok((p, b))
            }
        }
    }

    pub async fn delete_party(&self, id: i64) -> Result<(), ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let pk = format!("PARTY#{}", pad_id(id));
                if !ddb.exists(&pk, "META").await.map_err(map_dynamo_err)? {
                    return Err(ApiError::BadRequest("Party not found".to_string()));
                }
                let pos: Vec<PurchaseOrderRecord> = ddb
                    .query_gsi1_json("POS", None, true, None)
                    .await
                    .map_err(map_dynamo_err)?;
                let invoices: Vec<MfgInvoiceRecord> = ddb
                    .query_gsi1_json("MFG_INVS", None, true, None)
                    .await
                    .map_err(map_dynamo_err)?;
                let expenses: Vec<ExpenseRecord> = ddb
                    .query_gsi1_json("EXPENSES", None, true, None)
                    .await
                    .map_err(map_dynamo_err)?;
                let linked = pos.iter().any(|p| p.supplier_id == id)
                    || invoices.iter().any(|i| i.party_id == Some(id))
                    || expenses.iter().any(|e| e.supplier_id == Some(id));
                if linked {
                    return Err(ApiError::BadRequest(
                        "Party is linked to purchase or billing records and cannot be deleted"
                            .to_string(),
                    ));
                }
                ddb.delete_item(&pk, "META").await.map_err(map_dynamo_err)?;
                Ok(())
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let exists: bool =
                    sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM parties WHERE id = $1)")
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
                        "Party is linked to purchase or billing records and cannot be deleted"
                            .to_string(),
                    ));
                }
                sqlx::query("DELETE FROM parties WHERE id = $1")
                    .bind(id)
                    .execute(&pool)
                    .await
                    .map_err(|_| ApiError::Internal)?;
                Ok(())
            }
        }
    }

    // ---- Purchase Orders ----

    pub async fn list_purchase_orders(
        &self,
        supplier_id: Option<i64>,
    ) -> Result<Vec<(PurchaseOrderRecord, String)>, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let mut pos: Vec<PurchaseOrderRecord> = ddb
                    .query_gsi1_json("POS", None, false, None)
                    .await
                    .map_err(map_dynamo_err)?;
                if let Some(sid) = supplier_id {
                    pos.retain(|p| p.supplier_id == sid);
                }
                pos.sort_by_key(|a| std::cmp::Reverse((a.created_at, a.id)));
                let parties: Vec<PartyRecord> = ddb
                    .query_gsi1_json("PARTIES", None, true, None)
                    .await
                    .map_err(map_dynamo_err)?;
                let names: std::collections::HashMap<i64, String> =
                    parties.into_iter().map(|p| (p.id, p.name)).collect();
                Ok(pos
                    .into_iter()
                    .map(|p| {
                        let name = names.get(&p.supplier_id).cloned().unwrap_or_default();
                        (p, name)
                    })
                    .collect())
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let rows = match supplier_id {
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
                    out.push(load_pg_po(&pool, row).await?);
                }
                Ok(out)
            }
        }
    }

    pub async fn create_purchase_order(
        &self,
        supplier_id: i64,
        expected_date: Option<NaiveDate>,
        lines: &[PoLineCreateInput],
    ) -> Result<(PurchaseOrderRecord, String), ApiError> {
        let today = ist_today();
        let now = Utc::now().naive_utc();
        let seq_key = format!("PO-{}", today.year());
        let hundred = Decimal::from(100);
        match self {
            Self::Dynamo(ddb) => {
                let party: PartyRecord = ddb
                    .get_json(&format!("PARTY#{}", pad_id(supplier_id)), "META")
                    .await
                    .map_err(map_dynamo_err)?
                    .ok_or_else(|| ApiError::BadRequest("Supplier not found".to_string()))?;
                if party.party_type != "SUPPLIER" && party.party_type != "BOTH" {
                    return Err(ApiError::BadRequest(
                        "Purchase orders require a supplier party".to_string(),
                    ));
                }
                let mut subtotal = Decimal::ZERO;
                let mut taxes = Decimal::ZERO;
                let po_id = ddb
                    .next_id("purchase_orders")
                    .await
                    .map_err(map_dynamo_err)?;
                let mut resolved_lines = Vec::with_capacity(lines.len());
                for l in lines {
                    let item: InventoryItemRecord = ddb
                        .get_json(&format!("INV_ITEM#{}", pad_id(l.inventory_item_id)), "META")
                        .await
                        .map_err(map_dynamo_err)?
                        .ok_or_else(|| {
                            ApiError::BadRequest(
                                "Purchase order inventory item not found".to_string(),
                            )
                        })?;
                    let line_sub = round2(l.quantity * l.unit_cost);
                    let line_tax = round2((line_sub * l.tax_rate_percent) / hundred);
                    subtotal += line_sub;
                    taxes += line_tax;
                    let line_id = ddb
                        .next_id("purchase_order_lines")
                        .await
                        .map_err(map_dynamo_err)?;
                    resolved_lines.push(PoLineRecord {
                        id: line_id,
                        purchase_order_id: po_id,
                        inventory_item_id: l.inventory_item_id,
                        item_name: item.name,
                        quantity: l.quantity,
                        received_quantity: Decimal::ZERO,
                        unit_cost: l.unit_cost,
                        tax_rate_percent: l.tax_rate_percent,
                    });
                }
                let seq = ddb.next_id(&seq_key).await.map_err(map_dynamo_err)?;
                let po = PurchaseOrderRecord {
                    id: po_id,
                    po_number: Some(po_number(today, seq)),
                    supplier_id,
                    status: "DRAFT".to_string(),
                    expected_date,
                    subtotal: round2(subtotal),
                    tax_total: round2(taxes),
                    grand_total: round2(subtotal + taxes),
                    created_at: now,
                    lines: resolved_lines,
                };
                let pid = pad_id(po_id);
                ddb.put_json(&format!("PO#{pid}"), "META", Some(("POS", &pid)), None, &po)
                    .await
                    .map_err(map_dynamo_err)?;
                Ok((po, party.name))
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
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
                    let mut subtotal = Decimal::ZERO;
                    let mut taxes = Decimal::ZERO;
                    let mut resolved = Vec::with_capacity(lines.len());
                    for l in lines {
                        let item_name: Option<String> =
                            sqlx::query_scalar("SELECT name FROM inventory_items WHERE id = $1")
                                .bind(l.inventory_item_id)
                                .fetch_optional(&mut *tx)
                                .await?;
                        let Some(item_name) = item_name else {
                            tx.rollback().await.ok();
                            return Ok(Err(ApiError::BadRequest(
                                "Purchase order inventory item not found".to_string(),
                            )));
                        };
                        let line_sub = round2(l.quantity * l.unit_cost);
                        let line_tax = round2((line_sub * l.tax_rate_percent) / hundred);
                        subtotal += line_sub;
                        taxes += line_tax;
                        resolved.push((
                            l.inventory_item_id,
                            item_name,
                            l.quantity,
                            l.unit_cost,
                            l.tax_rate_percent,
                        ));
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
                    .bind(expected_date)
                    .bind(round2(subtotal))
                    .bind(round2(taxes))
                    .bind(grand_total)
                    .fetch_one(&mut *tx)
                    .await?;
                    for (item_id, item_name, qty, cost, tax_rate) in resolved {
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
                load_pg_po(&pool, &row).await
            }
        }
    }

    pub async fn update_purchase_order_status(
        &self,
        id: i64,
        next: &str,
    ) -> Result<(PurchaseOrderRecord, String), ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let pid = pad_id(id);
                let pk = format!("PO#{pid}");
                for _ in 0..DDB_CAS_ATTEMPTS {
                    let Some((mut po, raw)): Option<(PurchaseOrderRecord, String)> = ddb
                        .get_json_raw(&pk, "META")
                        .await
                        .map_err(map_dynamo_err)?
                    else {
                        return Err(ApiError::BadRequest("Purchase order not found".to_string()));
                    };
                    let valid = (po.status == "DRAFT" && next == "SENT")
                        || ((po.status == "SENT" || po.status == "PARTIALLY_RECEIVED")
                            && next == "CANCELLED");
                    if !valid {
                        return Err(ApiError::BadRequest(
                            "Invalid purchase order status transition".to_string(),
                        ));
                    }
                    po.status = next.to_string();
                    let tx = ddb
                        .tx_put_json_cas(&pk, "META", Some(("POS", &pid)), None, &po, &raw)
                        .map_err(map_dynamo_err)?;
                    if ddb.transact_write(vec![tx]).await.map_err(map_dynamo_err)? {
                        let name = ddb
                            .get_json::<PartyRecord>(
                                &format!("PARTY#{}", pad_id(po.supplier_id)),
                                "META",
                            )
                            .await
                            .map_err(map_dynamo_err)?
                            .map(|p| p.name)
                            .unwrap_or_default();
                        return Ok((po, name));
                    }
                }
                Err(ApiError::Internal)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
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
                    .bind(next)
                    .fetch_one(&mut *tx)
                    .await?;
                    tx.commit().await?;
                    Ok::<Result<sqlx::postgres::PgRow, ApiError>, sqlx::Error>(Ok(updated))
                })
                .await
                .map_err(|_| ApiError::Internal)??;
                load_pg_po(&pool, &row).await
            }
        }
    }

    pub async fn receive_purchase_order(
        &self,
        id: i64,
        receipts: &[(i64, Decimal)],
        actor_username: &str,
    ) -> Result<(PurchaseOrderRecord, String), ApiError> {
        let now = Utc::now().naive_utc();
        match self {
            Self::Dynamo(ddb) => {
                let pid = pad_id(id);
                let pk = format!("PO#{pid}");
                for _ in 0..DDB_CAS_ATTEMPTS {
                    let Some((mut po, raw)): Option<(PurchaseOrderRecord, String)> = ddb
                        .get_json_raw(&pk, "META")
                        .await
                        .map_err(map_dynamo_err)?
                    else {
                        return Err(ApiError::BadRequest("Purchase order not found".to_string()));
                    };
                    if po.status != "SENT" && po.status != "PARTIALLY_RECEIVED" {
                        return Err(ApiError::BadRequest(
                            "Only sent or partially received purchase orders can be received"
                                .to_string(),
                        ));
                    }
                    let po_num = po.po_number.clone().unwrap_or_default();
                    let mut seen = HashSet::new();
                    let mut item_updates: std::collections::HashMap<
                        i64,
                        (InventoryItemRecord, String),
                    > = std::collections::HashMap::new();
                    let mut txs = Vec::new();
                    for &(line_id, qty) in receipts {
                        if !seen.insert(line_id) {
                            return Err(ApiError::BadRequest(
                                "Each purchase order line can appear only once per receipt"
                                    .to_string(),
                            ));
                        }
                        let line =
                            po.lines
                                .iter_mut()
                                .find(|l| l.id == line_id)
                                .ok_or_else(|| {
                                    ApiError::BadRequest(
                                        "Purchase order line not found".to_string(),
                                    )
                                })?;
                        if qty <= Decimal::ZERO || line.received_quantity + qty > line.quantity {
                            return Err(ApiError::BadRequest(
                                "Received quantity exceeds the outstanding purchase order quantity"
                                    .to_string(),
                            ));
                        }
                        let item_id = line.inventory_item_id;
                        line.received_quantity += qty;
                        if let std::collections::hash_map::Entry::Vacant(e) =
                            item_updates.entry(item_id)
                        {
                            let entry = ddb
                                .get_json_raw::<InventoryItemRecord>(
                                    &format!("INV_ITEM#{}", pad_id(item_id)),
                                    "META",
                                )
                                .await
                                .map_err(map_dynamo_err)?
                                .ok_or_else(|| {
                                    ApiError::BadRequest(
                                        "Purchase order inventory item no longer exists"
                                            .to_string(),
                                    )
                                })?;
                            e.insert(entry);
                        }
                        let (item, _) = item_updates.get_mut(&item_id).unwrap();
                        item.current_stock += qty;
                        item.version += 1;
                        item.updated_at = now;

                        let mid = ddb
                            .next_id("stock_movements")
                            .await
                            .map_err(map_dynamo_err)?;
                        let mov = StockMovementRecord {
                            id: mid,
                            inventory_item_id: item_id,
                            movement_type: "PURCHASE_RECEIPT".to_string(),
                            quantity_delta: qty,
                            reason: format!("Goods received against {po_num}"),
                            reference_type: Some("PURCHASE_ORDER".to_string()),
                            reference_id: Some(id),
                            actor_username: actor_username.to_string(),
                            created_at: now,
                        };
                        let mpid = pad_id(mid);
                        txs.push(
                            ddb.tx_put_json(
                                &format!("INV_MOV#{mpid}"),
                                "META",
                                Some(("INV_MOVS", &mpid)),
                                None,
                                &mov,
                                true,
                            )
                            .map_err(map_dynamo_err)?,
                        );
                    }
                    let all_done = po.lines.iter().all(|l| l.received_quantity >= l.quantity);
                    po.status = if all_done {
                        "RECEIVED"
                    } else {
                        "PARTIALLY_RECEIVED"
                    }
                    .to_string();
                    txs.push(
                        ddb.tx_put_json_cas(&pk, "META", Some(("POS", &pid)), None, &po, &raw)
                            .map_err(map_dynamo_err)?,
                    );
                    for (item_id, (item, iraw)) in item_updates {
                        let ipid = pad_id(item_id);
                        txs.push(
                            ddb.tx_put_json_cas(
                                &format!("INV_ITEM#{ipid}"),
                                "META",
                                Some(("INV_ITEMS", &ipid)),
                                None,
                                &item,
                                &iraw,
                            )
                            .map_err(map_dynamo_err)?,
                        );
                    }
                    if ddb.transact_write(txs).await.map_err(map_dynamo_err)? {
                        let name = ddb
                            .get_json::<PartyRecord>(
                                &format!("PARTY#{}", pad_id(po.supplier_id)),
                                "META",
                            )
                            .await
                            .map_err(map_dynamo_err)?
                            .map(|p| p.name)
                            .unwrap_or_default();
                        return Ok((po, name));
                    }
                }
                Err(ApiError::Internal)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let row = retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
                    let mut tx = pool.begin().await?;
                    let po_row =
                        sqlx::query("SELECT po_number, status FROM purchase_orders WHERE id = $1")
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
                    let po_num: String =
                        po_row.get::<Option<String>, _>("po_number").unwrap_or_default();
                    if status != "SENT" && status != "PARTIALLY_RECEIVED" {
                        tx.rollback().await.ok();
                        return Ok(Err(ApiError::BadRequest(
                            "Only sent or partially received purchase orders can be received"
                                .to_string(),
                        )));
                    }
                    let mut seen = HashSet::new();
                    for &(line_id, qty) in receipts {
                        if !seen.insert(line_id) {
                            tx.rollback().await.ok();
                            return Ok(Err(ApiError::BadRequest(
                                "Each purchase order line can appear only once per receipt"
                                    .to_string(),
                            )));
                        }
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
                                "Received quantity exceeds the outstanding purchase order quantity"
                                    .to_string(),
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
                        .bind(now)
                        .execute(&mut *tx)
                        .await?;
                        sqlx::query(
                            "UPDATE purchase_order_lines SET received_quantity = $2 WHERE id = $1",
                        )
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
                        .bind(actor_username)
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
                load_pg_po(&pool, &row).await
            }
        }
    }

    // ---- Billing ----

    pub async fn billing_summary(&self) -> Result<BillingSummaryTotals, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let rows: Vec<MfgInvoiceRecord> = ddb
                    .query_gsi1_json("MFG_INVS", None, true, None)
                    .await
                    .map_err(map_dynamo_err)?;
                let mut billed = Decimal::ZERO;
                let mut collected = Decimal::ZERO;
                let mut unpaid = 0i64;
                for inv in rows.into_iter().filter(|r| r.doc_type == "INVOICE") {
                    if !matches!(inv.status.as_str(), "DRAFT" | "CANCELLED" | "CREDIT_NOTE") {
                        billed += inv.total;
                    }
                    collected += inv.amount_paid;
                    if matches!(inv.status.as_str(), "ISSUED" | "PARTIALLY_PAID") {
                        unpaid += 1;
                    }
                }
                Ok(BillingSummaryTotals {
                    billed: round2(billed),
                    collected: round2(collected),
                    unpaid_invoices: unpaid,
                })
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let billed: Decimal = sqlx::query_scalar(
                    "SELECT COALESCE(SUM(total), 0) FROM manufacturing_invoices \
                     WHERE doc_type = 'INVOICE' AND status NOT IN ('DRAFT', 'CANCELLED', 'CREDIT_NOTE')",
                )
                .fetch_one(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                let collected: Decimal = sqlx::query_scalar(
                    "SELECT COALESCE(SUM(amount_paid), 0) FROM manufacturing_invoices WHERE doc_type = 'INVOICE'",
                )
                .fetch_one(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                let unpaid: i64 = sqlx::query_scalar(
                    "SELECT COUNT(*) FROM manufacturing_invoices \
                     WHERE doc_type = 'INVOICE' AND status IN ('ISSUED', 'PARTIALLY_PAID')",
                )
                .fetch_one(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok(BillingSummaryTotals {
                    billed: round2(billed),
                    collected: round2(collected),
                    unpaid_invoices: unpaid,
                })
            }
        }
    }

    pub async fn create_billing_draft(
        &self,
        input: BillingDraftInput,
    ) -> Result<MfgInvoiceRecord, ApiError> {
        let now = Utc::now().naive_utc();
        let seq_key = format!("INV-{}", fiscal_year_start(input.invoice_date));
        match self {
            Self::Dynamo(ddb) => {
                let seq = ddb.next_id(&seq_key).await.map_err(map_dynamo_err)?;
                let id = ddb.next_id("mfg_invoices").await.map_err(map_dynamo_err)?;
                let inv = MfgInvoiceRecord {
                    id,
                    invoice_number: Some(fiscal_number("INV", input.invoice_date, seq)),
                    estimate_id: input.estimate_id,
                    doc_type: "INVOICE".to_string(),
                    party_id: Some(input.party_id),
                    customer_name: input.customer_name,
                    customer_gstin: input.customer_gstin,
                    customer_state_code: input.customer_state_code,
                    billing_address: input.billing_address,
                    shipping_address: input.shipping_address,
                    order_id: input.order_id,
                    job_id: input.job_id,
                    invoice_date: input.invoice_date,
                    tax_mode: Some(input.tax_mode),
                    line_items_json: input.line_items_json,
                    subtotal: input.subtotal,
                    discount_total: input.discount_total,
                    cgst: input.cgst,
                    sgst: input.sgst,
                    igst: input.igst,
                    total: input.grand_total,
                    amount_paid: Decimal::ZERO,
                    balance_due: input.grand_total,
                    status: "DRAFT".to_string(),
                    created_at: now,
                };
                let pid = pad_id(id);
                let mut txs = vec![ddb
                    .tx_put_json(
                        &format!("MFG_INV#{pid}"),
                        "META",
                        Some(("MFG_INVS", &pid)),
                        None,
                        &inv,
                        true,
                    )
                    .map_err(map_dynamo_err)?];
                if let Some(eid) = input.estimate_id {
                    txs.push(
                        ddb.tx_put_json(
                            &format!("MFG_EST_INV#{}", pad_id(eid)),
                            "UNIQUE",
                            None,
                            None,
                            &IdSentinel { id },
                            true,
                        )
                        .map_err(map_dynamo_err)?,
                    );
                }
                if !ddb.transact_write(txs).await.map_err(map_dynamo_err)? {
                    return Err(ApiError::BadRequest(
                        "Only accepted estimates without an existing invoice can be converted"
                            .to_string(),
                    ));
                }
                Ok(inv)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
                    let mut tx = pool.begin().await?;
                    if let Some(eid) = input.estimate_id {
                        let has_inv: bool = sqlx::query_scalar(
                            "SELECT EXISTS(SELECT 1 FROM manufacturing_invoices WHERE estimate_id = $1)",
                        )
                        .bind(eid)
                        .fetch_one(&mut *tx)
                        .await?;
                        if has_inv {
                            tx.rollback().await.ok();
                            return Ok(Err(ApiError::BadRequest(
                                "Only accepted estimates without an existing invoice can be converted"
                                    .to_string(),
                            )));
                        }
                    }
                    let seq = next_sequence_value(&mut tx, &seq_key).await?;
                    let inv_num = fiscal_number("INV", input.invoice_date, seq);
                    let row = sqlx::query(
                        "INSERT INTO manufacturing_invoices \
                         (invoice_number, estimate_id, doc_type, party_id, customer_name, customer_gstin, \
                          customer_state_code, billing_address, shipping_address, order_id, job_id, \
                          invoice_date, tax_mode, line_items_json, subtotal, discount_total, cgst, sgst, \
                          igst, total, amount_paid, balance_due, status) \
                         VALUES ($1,$2,'INVOICE',$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,0,$19,'DRAFT') \
                         RETURNING id, invoice_number, estimate_id, doc_type, party_id, customer_name, \
                                   customer_gstin, customer_state_code, billing_address, shipping_address, \
                                   order_id, job_id, invoice_date, tax_mode, line_items_json, subtotal, \
                                   discount_total, cgst, sgst, igst, total, amount_paid, balance_due, status, created_at",
                    )
                    .bind(&inv_num)
                    .bind(input.estimate_id)
                    .bind(input.party_id)
                    .bind(&input.customer_name)
                    .bind(input.customer_gstin.as_deref())
                    .bind(input.customer_state_code.as_deref())
                    .bind(input.billing_address.as_deref())
                    .bind(input.shipping_address.as_deref())
                    .bind(input.order_id)
                    .bind(input.job_id)
                    .bind(input.invoice_date)
                    .bind(&input.tax_mode)
                    .bind(&input.line_items_json)
                    .bind(input.subtotal)
                    .bind(input.discount_total)
                    .bind(input.cgst)
                    .bind(input.sgst)
                    .bind(input.igst)
                    .bind(input.grand_total)
                    .fetch_one(&mut *tx)
                    .await?;
                    tx.commit().await?;
                    Ok::<Result<MfgInvoiceRecord, ApiError>, sqlx::Error>(Ok(map_pg_invoice(&row)))
                })
                .await
                .map_err(|_| ApiError::Internal)?
            }
        }
    }

    pub async fn get_estimate_for_conversion(
        &self,
        estimate_id: i64,
    ) -> Result<(MfgEstimateRecord, bool, Option<i64>), ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let epid = pad_id(estimate_id);
                let est: MfgEstimateRecord = ddb
                    .get_json(&format!("MFG_EST#{epid}"), "META")
                    .await
                    .map_err(map_dynamo_err)?
                    .ok_or_else(|| ApiError::BadRequest("Estimate not found".to_string()))?;
                let has_inv = ddb
                    .exists(&format!("MFG_EST_INV#{epid}"), "UNIQUE")
                    .await
                    .map_err(map_dynamo_err)?;
                let job_id: Option<i64> = ddb
                    .get_json::<IdSentinel>(&format!("MFG_EST_JOB#{epid}"), "UNIQUE")
                    .await
                    .map_err(map_dynamo_err)?
                    .map(|s| s.id);
                Ok((est, has_inv, job_id))
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let row = sqlx::query(
                    "SELECT id, estimate_number, quote_id, customer_name, customer_gstin, expiry_date, \
                            tax_mode, line_items_json, subtotal, cgst, sgst, igst, total, status, \
                            created_at, updated_at FROM manufacturing_estimates WHERE id = $1",
                )
                .bind(estimate_id)
                .fetch_optional(&pool)
                .await
                .map_err(|_| ApiError::Internal)?
                .ok_or_else(|| ApiError::BadRequest("Estimate not found".to_string()))?;
                let has_inv: bool = sqlx::query_scalar(
                    "SELECT EXISTS(SELECT 1 FROM manufacturing_invoices WHERE estimate_id = $1)",
                )
                .bind(estimate_id)
                .fetch_one(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                let job_id: Option<i64> =
                    sqlx::query_scalar("SELECT id FROM manufacturing_jobs WHERE estimate_id = $1")
                        .bind(estimate_id)
                        .fetch_optional(&pool)
                        .await
                        .map_err(|_| ApiError::Internal)?;
                Ok((
                    crate::dao::manufacturing::map_pg_estimate(&row),
                    has_inv,
                    job_id,
                ))
            }
        }
    }

    pub async fn update_billing_draft(
        &self,
        id: i64,
        input: BillingDraftInput,
    ) -> Result<MfgInvoiceRecord, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let pid = pad_id(id);
                let pk = format!("MFG_INV#{pid}");
                for _ in 0..DDB_CAS_ATTEMPTS {
                    let Some((mut inv, raw)): Option<(MfgInvoiceRecord, String)> = ddb
                        .get_json_raw(&pk, "META")
                        .await
                        .map_err(map_dynamo_err)?
                    else {
                        return Err(ApiError::BadRequest("Invoice not found".to_string()));
                    };
                    if inv.doc_type != "INVOICE" || inv.status != "DRAFT" {
                        return Err(ApiError::BadRequest(
                            "Only draft invoices can be edited or issued".to_string(),
                        ));
                    }
                    inv.party_id = Some(input.party_id);
                    inv.customer_name = input.customer_name.clone();
                    inv.customer_gstin = input.customer_gstin.clone();
                    inv.customer_state_code = input.customer_state_code.clone();
                    inv.billing_address = input.billing_address.clone();
                    inv.shipping_address = input.shipping_address.clone();
                    inv.order_id = input.order_id;
                    inv.job_id = input.job_id;
                    inv.invoice_date = input.invoice_date;
                    inv.tax_mode = Some(input.tax_mode.clone());
                    inv.line_items_json = input.line_items_json.clone();
                    inv.subtotal = input.subtotal;
                    inv.discount_total = input.discount_total;
                    inv.cgst = input.cgst;
                    inv.sgst = input.sgst;
                    inv.igst = input.igst;
                    inv.total = input.grand_total;
                    inv.balance_due = round2(input.grand_total - inv.amount_paid);
                    let tx = ddb
                        .tx_put_json_cas(&pk, "META", Some(("MFG_INVS", &pid)), None, &inv, &raw)
                        .map_err(map_dynamo_err)?;
                    if ddb.transact_write(vec![tx]).await.map_err(map_dynamo_err)? {
                        return Ok(inv);
                    }
                }
                Err(ApiError::Internal)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
                    let mut tx = pool.begin().await?;
                    let existing = sqlx::query(
                        "SELECT doc_type, status, amount_paid FROM manufacturing_invoices WHERE id = $1",
                    )
                    .bind(id)
                    .fetch_optional(&mut *tx)
                    .await?;
                    let Some(ex) = existing else {
                        tx.rollback().await.ok();
                        return Ok(Err(ApiError::BadRequest("Invoice not found".to_string())));
                    };
                    let doc_type: String = ex.get("doc_type");
                    let status: String = ex.get("status");
                    if doc_type != "INVOICE" || status != "DRAFT" {
                        tx.rollback().await.ok();
                        return Ok(Err(ApiError::BadRequest(
                            "Only draft invoices can be edited or issued".to_string(),
                        )));
                    }
                    let amount_paid: Decimal = ex.get("amount_paid");
                    let updated = sqlx::query(
                        "UPDATE manufacturing_invoices SET party_id=$2, customer_name=$3, customer_gstin=$4, \
                         customer_state_code=$5, billing_address=$6, shipping_address=$7, order_id=$8, \
                         job_id=$9, invoice_date=$10, tax_mode=$11, line_items_json=$12, subtotal=$13, \
                         discount_total=$14, cgst=$15, sgst=$16, igst=$17, total=$18, balance_due=$19 \
                         WHERE id = $1 \
                         RETURNING id, invoice_number, estimate_id, doc_type, party_id, customer_name, \
                                   customer_gstin, customer_state_code, billing_address, shipping_address, \
                                   order_id, job_id, invoice_date, tax_mode, line_items_json, subtotal, \
                                   discount_total, cgst, sgst, igst, total, amount_paid, balance_due, status, created_at",
                    )
                    .bind(id)
                    .bind(input.party_id)
                    .bind(&input.customer_name)
                    .bind(input.customer_gstin.as_deref())
                    .bind(input.customer_state_code.as_deref())
                    .bind(input.billing_address.as_deref())
                    .bind(input.shipping_address.as_deref())
                    .bind(input.order_id)
                    .bind(input.job_id)
                    .bind(input.invoice_date)
                    .bind(&input.tax_mode)
                    .bind(&input.line_items_json)
                    .bind(input.subtotal)
                    .bind(input.discount_total)
                    .bind(input.cgst)
                    .bind(input.sgst)
                    .bind(input.igst)
                    .bind(input.grand_total)
                    .bind(round2(input.grand_total - amount_paid))
                    .fetch_one(&mut *tx)
                    .await?;
                    tx.commit().await?;
                    Ok::<Result<MfgInvoiceRecord, ApiError>, sqlx::Error>(Ok(map_pg_invoice(&updated)))
                })
                .await
                .map_err(|_| ApiError::Internal)?
            }
        }
    }

    pub async fn issue_billing_invoice(&self, id: i64) -> Result<MfgInvoiceRecord, ApiError> {
        let now = Utc::now().naive_utc();
        match self {
            Self::Dynamo(ddb) => {
                let pid = pad_id(id);
                let pk = format!("MFG_INV#{pid}");
                for _ in 0..DDB_CAS_ATTEMPTS {
                    let Some((mut inv, raw)): Option<(MfgInvoiceRecord, String)> = ddb
                        .get_json_raw(&pk, "META")
                        .await
                        .map_err(map_dynamo_err)?
                    else {
                        return Err(ApiError::BadRequest("Invoice not found".to_string()));
                    };
                    if inv.doc_type != "INVOICE" || inv.status != "DRAFT" {
                        return Err(ApiError::BadRequest(
                            "Only draft invoices can be edited or issued".to_string(),
                        ));
                    }
                    if inv.party_id.is_none() || inv.customer_state_code.is_none() {
                        return Err(ApiError::BadRequest(
                            "Invoice customer must have a GST state code".to_string(),
                        ));
                    }
                    inv.status = "ISSUED".to_string();
                    inv.balance_due = round2(inv.total - inv.amount_paid);
                    let mut txs = vec![ddb
                        .tx_put_json_cas(&pk, "META", Some(("MFG_INVS", &pid)), None, &inv, &raw)
                        .map_err(map_dynamo_err)?];
                    if let Some(eid) = inv.estimate_id {
                        let epid = pad_id(eid);
                        let epk = format!("MFG_EST#{epid}");
                        let has_job = ddb
                            .exists(&format!("MFG_EST_JOB#{epid}"), "UNIQUE")
                            .await
                            .map_err(map_dynamo_err)?;
                        if let Some((mut est, eraw)) = ddb
                            .get_json_raw::<MfgEstimateRecord>(&epk, "META")
                            .await
                            .map_err(map_dynamo_err)?
                        {
                            est.status = if has_job {
                                "JOB_AND_INVOICED"
                            } else {
                                "INVOICED"
                            }
                            .to_string();
                            est.updated_at = now;
                            let qid = est.quote_id;
                            txs.push(
                                ddb.tx_put_json_cas(
                                    &epk,
                                    "META",
                                    Some(("MFG_ESTS", &epid)),
                                    None,
                                    &est,
                                    &eraw,
                                )
                                .map_err(map_dynamo_err)?,
                            );
                            let qpid = pad_id(qid);
                            let qpk = format!("MFG_QUOTE#{qpid}");
                            if let Some((mut q, qraw)) = ddb
                                .get_json_raw::<MfgQuoteRecord>(&qpk, "META")
                                .await
                                .map_err(map_dynamo_err)?
                            {
                                q.status = "WON".to_string();
                                txs.push(
                                    ddb.tx_put_json_cas(
                                        &qpk,
                                        "META",
                                        Some(("MFG_QUOTES", &qpid)),
                                        None,
                                        &q,
                                        &qraw,
                                    )
                                    .map_err(map_dynamo_err)?,
                                );
                            }
                        }
                    }
                    if ddb.transact_write(txs).await.map_err(map_dynamo_err)? {
                        return Ok(inv);
                    }
                }
                Err(ApiError::Internal)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
                    let mut tx = pool.begin().await?;
                    let ex = sqlx::query(
                        "SELECT doc_type, status, party_id, customer_state_code, estimate_id, total, amount_paid \
                         FROM manufacturing_invoices WHERE id = $1",
                    )
                    .bind(id)
                    .fetch_optional(&mut *tx)
                    .await?;
                    let Some(ex) = ex else {
                        tx.rollback().await.ok();
                        return Ok(Err(ApiError::BadRequest("Invoice not found".to_string())));
                    };
                    let doc_type: String = ex.get("doc_type");
                    let status: String = ex.get("status");
                    if doc_type != "INVOICE" || status != "DRAFT" {
                        tx.rollback().await.ok();
                        return Ok(Err(ApiError::BadRequest(
                            "Only draft invoices can be edited or issued".to_string(),
                        )));
                    }
                    let party_id: Option<i64> = ex.get("party_id");
                    let state_code: Option<String> = ex.get("customer_state_code");
                    if party_id.is_none() || state_code.is_none() {
                        tx.rollback().await.ok();
                        return Ok(Err(ApiError::BadRequest(
                            "Invoice customer must have a GST state code".to_string(),
                        )));
                    }
                    let total: Decimal = ex.get("total");
                    let amount_paid: Decimal = ex.get("amount_paid");
                    let updated = sqlx::query(
                        "UPDATE manufacturing_invoices SET status = 'ISSUED', balance_due = $2 WHERE id = $1 \
                         RETURNING id, invoice_number, estimate_id, doc_type, party_id, customer_name, \
                                   customer_gstin, customer_state_code, billing_address, shipping_address, \
                                   order_id, job_id, invoice_date, tax_mode, line_items_json, subtotal, \
                                   discount_total, cgst, sgst, igst, total, amount_paid, balance_due, status, created_at",
                    )
                    .bind(id)
                    .bind(round2(total - amount_paid))
                    .fetch_one(&mut *tx)
                    .await?;
                    if let Some(estimate_id) = ex.get::<Option<i64>, _>("estimate_id") {
                        let has_job: bool = sqlx::query_scalar(
                            "SELECT EXISTS(SELECT 1 FROM manufacturing_jobs WHERE estimate_id = $1)",
                        )
                        .bind(estimate_id)
                        .fetch_one(&mut *tx)
                        .await?;
                        let est_status = if has_job { "JOB_AND_INVOICED" } else { "INVOICED" };
                        let quote_id: Option<i64> = sqlx::query_scalar(
                            "UPDATE manufacturing_estimates SET status = $2 WHERE id = $1 RETURNING quote_id",
                        )
                        .bind(estimate_id)
                        .bind(est_status)
                        .fetch_optional(&mut *tx)
                        .await?;
                        if let Some(qid) = quote_id {
                            sqlx::query(
                                "UPDATE manufacturing_quote_requests SET status = 'WON' WHERE id = $1",
                            )
                            .bind(qid)
                            .execute(&mut *tx)
                            .await?;
                        }
                    }
                    tx.commit().await?;
                    Ok::<Result<MfgInvoiceRecord, ApiError>, sqlx::Error>(Ok(map_pg_invoice(&updated)))
                })
                .await
                .map_err(|_| ApiError::Internal)?
            }
        }
    }

    pub async fn update_billing_invoice_status(
        &self,
        id: i64,
        next: &str,
    ) -> Result<MfgInvoiceRecord, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let pid = pad_id(id);
                let pk = format!("MFG_INV#{pid}");
                for _ in 0..DDB_CAS_ATTEMPTS {
                    let Some((mut inv, raw)): Option<(MfgInvoiceRecord, String)> = ddb
                        .get_json_raw(&pk, "META")
                        .await
                        .map_err(map_dynamo_err)?
                    else {
                        return Err(ApiError::BadRequest("Invoice not found".to_string()));
                    };
                    let valid = (inv.status == "DRAFT" && next == "CANCELLED")
                        || (matches!(inv.status.as_str(), "ISSUED" | "PARTIALLY_PAID" | "PAID")
                            && matches!(next, "CANCELLED" | "CREDIT_NOTE"));
                    if !valid || (next == "CANCELLED" && inv.amount_paid > Decimal::ZERO) {
                        return Err(ApiError::BadRequest(
                            "Invalid invoice status transition".to_string(),
                        ));
                    }
                    inv.status = next.to_string();
                    let tx = ddb
                        .tx_put_json_cas(&pk, "META", Some(("MFG_INVS", &pid)), None, &inv, &raw)
                        .map_err(map_dynamo_err)?;
                    if ddb.transact_write(vec![tx]).await.map_err(map_dynamo_err)? {
                        return Ok(inv);
                    }
                }
                Err(ApiError::Internal)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
                    let mut tx = pool.begin().await?;
                    let ex = sqlx::query(
                        "SELECT status, amount_paid FROM manufacturing_invoices WHERE id = $1",
                    )
                    .bind(id)
                    .fetch_optional(&mut *tx)
                    .await?;
                    let Some(ex) = ex else {
                        tx.rollback().await.ok();
                        return Ok(Err(ApiError::BadRequest("Invoice not found".to_string())));
                    };
                    let cur: String = ex.get("status");
                    let paid: Decimal = ex.get("amount_paid");
                    let valid = (cur == "DRAFT" && next == "CANCELLED")
                        || (matches!(cur.as_str(), "ISSUED" | "PARTIALLY_PAID" | "PAID")
                            && matches!(next, "CANCELLED" | "CREDIT_NOTE"));
                    if !valid || (next == "CANCELLED" && paid > Decimal::ZERO) {
                        tx.rollback().await.ok();
                        return Ok(Err(ApiError::BadRequest(
                            "Invalid invoice status transition".to_string(),
                        )));
                    }
                    let updated = sqlx::query(
                        "UPDATE manufacturing_invoices SET status = $2 WHERE id = $1 \
                         RETURNING id, invoice_number, estimate_id, doc_type, party_id, customer_name, \
                                   customer_gstin, customer_state_code, billing_address, shipping_address, \
                                   order_id, job_id, invoice_date, tax_mode, line_items_json, subtotal, \
                                   discount_total, cgst, sgst, igst, total, amount_paid, balance_due, status, created_at",
                    )
                    .bind(id)
                    .bind(next)
                    .fetch_one(&mut *tx)
                    .await?;
                    tx.commit().await?;
                    Ok::<Result<MfgInvoiceRecord, ApiError>, sqlx::Error>(Ok(map_pg_invoice(&updated)))
                })
                .await
                .map_err(|_| ApiError::Internal)?
            }
        }
    }

    pub async fn record_billing_payment(
        &self,
        input: BillingPaymentInput,
    ) -> Result<BillingPaymentRecord, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let ipid = pad_id(input.invoice_id);
                let ipk = format!("MFG_INV#{ipid}");
                for _ in 0..DDB_CAS_ATTEMPTS {
                    let Some((mut inv, iraw)): Option<(MfgInvoiceRecord, String)> = ddb
                        .get_json_raw(&ipk, "META")
                        .await
                        .map_err(map_dynamo_err)?
                    else {
                        return Err(ApiError::BadRequest("Invoice not found".to_string()));
                    };
                    if inv.status != "ISSUED" && inv.status != "PARTIALLY_PAID" {
                        return Err(ApiError::BadRequest(
                            "Payments can only be recorded against issued, unpaid invoices"
                                .to_string(),
                        ));
                    }
                    if input.amount > inv.balance_due {
                        return Err(ApiError::BadRequest(
                            "Payment amount exceeds invoice balance".to_string(),
                        ));
                    }
                    let new_paid = round2(inv.amount_paid + input.amount);
                    let new_balance = round2(inv.total - new_paid);
                    inv.amount_paid = new_paid;
                    inv.balance_due = new_balance;
                    inv.status = if new_balance == Decimal::ZERO {
                        "PAID"
                    } else {
                        "PARTIALLY_PAID"
                    }
                    .to_string();
                    let pay_id = ddb
                        .next_id("billing_payments")
                        .await
                        .map_err(map_dynamo_err)?;
                    let pay = BillingPaymentRecord {
                        id: pay_id,
                        invoice_id: input.invoice_id,
                        party_id: inv.party_id,
                        payment_date: input.payment_date,
                        amount: input.amount,
                        method: input.method.clone(),
                        reference_no: input.reference_no.clone(),
                        notes: input.notes.clone(),
                        actor_username: input.actor_username.clone(),
                    };
                    let ppid = pad_id(pay_id);
                    let txs = vec![
                        ddb.tx_put_json_cas(
                            &ipk,
                            "META",
                            Some(("MFG_INVS", &ipid)),
                            None,
                            &inv,
                            &iraw,
                        )
                        .map_err(map_dynamo_err)?,
                        ddb.tx_put_json(
                            &format!("BILL_PAY#{ppid}"),
                            "META",
                            Some(("BILL_PAYS", &ppid)),
                            None,
                            &pay,
                            true,
                        )
                        .map_err(map_dynamo_err)?,
                    ];
                    if ddb.transact_write(txs).await.map_err(map_dynamo_err)? {
                        return Ok(pay);
                    }
                }
                Err(ApiError::Internal)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
                    let mut tx = pool.begin().await?;
                    let ex = sqlx::query(
                        "SELECT status, party_id, total, amount_paid, balance_due \
                         FROM manufacturing_invoices WHERE id = $1",
                    )
                    .bind(input.invoice_id)
                    .fetch_optional(&mut *tx)
                    .await?;
                    let Some(ex) = ex else {
                        tx.rollback().await.ok();
                        return Ok(Err(ApiError::BadRequest("Invoice not found".to_string())));
                    };
                    let status: String = ex.get("status");
                    if status != "ISSUED" && status != "PARTIALLY_PAID" {
                        tx.rollback().await.ok();
                        return Ok(Err(ApiError::BadRequest(
                            "Payments can only be recorded against issued, unpaid invoices"
                                .to_string(),
                        )));
                    }
                    let balance_due: Decimal = ex.get("balance_due");
                    if input.amount > balance_due {
                        tx.rollback().await.ok();
                        return Ok(Err(ApiError::BadRequest(
                            "Payment amount exceeds invoice balance".to_string(),
                        )));
                    }
                    let party_id: Option<i64> = ex.get("party_id");
                    let total: Decimal = ex.get("total");
                    let old_paid: Decimal = ex.get("amount_paid");
                    let new_paid = round2(old_paid + input.amount);
                    let new_balance = round2(total - new_paid);
                    let new_status = if new_balance == Decimal::ZERO {
                        "PAID"
                    } else {
                        "PARTIALLY_PAID"
                    };
                    sqlx::query(
                        "UPDATE manufacturing_invoices SET amount_paid = $2, balance_due = $3, status = $4 WHERE id = $1",
                    )
                    .bind(input.invoice_id)
                    .bind(new_paid)
                    .bind(new_balance)
                    .bind(new_status)
                    .execute(&mut *tx)
                    .await?;
                    let pay_row = sqlx::query(
                        "INSERT INTO billing_payments \
                         (invoice_id, party_id, payment_date, amount, method, reference_no, notes, actor_username) \
                         VALUES ($1,$2,$3,$4,$5,$6,$7,$8) \
                         RETURNING id, invoice_id, party_id, payment_date, amount, method, reference_no, notes, actor_username",
                    )
                    .bind(input.invoice_id)
                    .bind(party_id)
                    .bind(input.payment_date)
                    .bind(input.amount)
                    .bind(&input.method)
                    .bind(input.reference_no.as_deref())
                    .bind(input.notes.as_deref())
                    .bind(&input.actor_username)
                    .fetch_one(&mut *tx)
                    .await?;
                    tx.commit().await?;
                    Ok::<Result<BillingPaymentRecord, ApiError>, sqlx::Error>(Ok(map_pg_payment(&pay_row)))
                })
                .await
                .map_err(|_| ApiError::Internal)?
            }
        }
    }

    pub async fn list_billing_payments(
        &self,
        invoice_id: Option<i64>,
    ) -> Result<Vec<BillingPaymentRecord>, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let mut rows: Vec<BillingPaymentRecord> = ddb
                    .query_gsi1_json("BILL_PAYS", None, false, None)
                    .await
                    .map_err(map_dynamo_err)?;
                if let Some(iid) = invoice_id {
                    rows.retain(|p| p.invoice_id == iid);
                }
                rows.sort_by_key(|a| std::cmp::Reverse((a.payment_date, a.id)));
                Ok(rows)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let rows = match invoice_id {
                    Some(iid) => sqlx::query(
                        "SELECT id, invoice_id, party_id, payment_date, amount, method, reference_no, notes, actor_username \
                         FROM billing_payments WHERE invoice_id = $1 ORDER BY payment_date DESC, id DESC",
                    )
                    .bind(iid)
                    .fetch_all(&pool)
                    .await,
                    None => sqlx::query(
                        "SELECT id, invoice_id, party_id, payment_date, amount, method, reference_no, notes, actor_username \
                         FROM billing_payments ORDER BY payment_date DESC, id DESC",
                    )
                    .fetch_all(&pool)
                    .await,
                }
                .map_err(|_| ApiError::Internal)?;
                Ok(rows.iter().map(map_pg_payment).collect())
            }
        }
    }

    pub async fn list_expenses(&self) -> Result<Vec<ExpenseRecord>, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let mut rows: Vec<ExpenseRecord> = ddb
                    .query_gsi1_json("EXPENSES", None, false, None)
                    .await
                    .map_err(map_dynamo_err)?;
                rows.sort_by_key(|a| std::cmp::Reverse((a.expense_date, a.id)));
                Ok(rows)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let rows = sqlx::query(
                    "SELECT id, expense_date, category, supplier_id, amount, gst_amount, payment_method, \
                            reference_no, notes, actor_username \
                     FROM business_expenses ORDER BY expense_date DESC, id DESC",
                )
                .fetch_all(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok(rows.iter().map(map_pg_expense).collect())
            }
        }
    }

    pub async fn create_expense(&self, input: ExpenseInput) -> Result<ExpenseRecord, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                if let Some(sid) = input.supplier_id {
                    let party: Option<PartyRecord> = ddb
                        .get_json(&format!("PARTY#{}", pad_id(sid)), "META")
                        .await
                        .map_err(map_dynamo_err)?;
                    match party.as_ref().map(|p| p.party_type.as_str()) {
                        Some("SUPPLIER") | Some("BOTH") => {}
                        _ => {
                            return Err(ApiError::BadRequest(
                                "Expense supplier must be a supplier party".to_string(),
                            ));
                        }
                    }
                }
                let id = ddb
                    .next_id("business_expenses")
                    .await
                    .map_err(map_dynamo_err)?;
                let rec = ExpenseRecord {
                    id,
                    expense_date: input.expense_date,
                    category: input.category,
                    supplier_id: input.supplier_id,
                    amount: input.amount,
                    gst_amount: input.gst_amount,
                    payment_method: input.payment_method,
                    reference_no: input.reference_no,
                    notes: input.notes,
                    actor_username: input.actor_username,
                };
                let pid = pad_id(id);
                ddb.put_json(
                    &format!("EXPENSE#{pid}"),
                    "META",
                    Some(("EXPENSES", &pid)),
                    None,
                    &rec,
                )
                .await
                .map_err(map_dynamo_err)?;
                Ok(rec)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                if let Some(sid) = input.supplier_id {
                    let ptype: Option<String> =
                        sqlx::query_scalar("SELECT party_type FROM parties WHERE id = $1")
                            .bind(sid)
                            .fetch_optional(&pool)
                            .await
                            .map_err(|_| ApiError::Internal)?;
                    match ptype.as_deref() {
                        Some("SUPPLIER") | Some("BOTH") => {}
                        _ => {
                            return Err(ApiError::BadRequest(
                                "Expense supplier must be a supplier party".to_string(),
                            ));
                        }
                    }
                }
                let row = sqlx::query(
                    "INSERT INTO business_expenses \
                     (expense_date, category, supplier_id, amount, gst_amount, payment_method, reference_no, notes, actor_username) \
                     VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9) \
                     RETURNING id, expense_date, category, supplier_id, amount, gst_amount, payment_method, \
                               reference_no, notes, actor_username",
                )
                .bind(input.expense_date)
                .bind(&input.category)
                .bind(input.supplier_id)
                .bind(input.amount)
                .bind(input.gst_amount)
                .bind(&input.payment_method)
                .bind(input.reference_no.as_deref())
                .bind(input.notes.as_deref())
                .bind(&input.actor_username)
                .fetch_one(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok(map_pg_expense(&row))
            }
        }
    }

    // ---- Admin Search ----

    pub async fn admin_search(
        &self,
        role: Role,
        query: &str,
    ) -> Result<Vec<AdminSearchResultDto>, ApiError> {
        let q_lower = query.to_lowercase();
        let admin = role.is_admin();
        let mut results = Vec::new();
        match self {
            Self::Dynamo(ddb) => {
                if admin || matches!(role, Role::Inventory | Role::ReadOnly) {
                    let mut products: Vec<ProductRecord> = ddb
                        .query_gsi1_json("PRODUCTS", None, true, None)
                        .await
                        .map_err(map_dynamo_err)?;
                    products.sort_by_key(|a| std::cmp::Reverse(a.id));
                    for p in products
                        .into_iter()
                        .filter(|p| {
                            p.name.to_lowercase().contains(&q_lower)
                                || contains_lower(p.description.as_deref(), &q_lower)
                                || contains_lower(p.category.as_deref(), &q_lower)
                        })
                        .take(5)
                    {
                        results.push(AdminSearchResultDto {
                            kind: "Product",
                            title: p.name,
                            detail: p.category,
                            href: format!("/admin?product={}", p.id),
                        });
                    }
                }
                if admin || matches!(role, Role::Sales | Role::ReadOnly) {
                    let mut orders: Vec<OrderRecord> = ddb
                        .query_gsi1_json("ORDERS", None, false, None)
                        .await
                        .map_err(map_dynamo_err)?;
                    orders.sort_by_key(|a| std::cmp::Reverse(a.id));
                    for o in orders
                        .iter()
                        .filter(|o| {
                            contains_lower(o.customer_email.as_deref(), &q_lower)
                                || o.status.to_lowercase().contains(&q_lower)
                        })
                        .take(5)
                    {
                        results.push(AdminSearchResultDto {
                            kind: "Order",
                            title: format!("Order #{}", o.id),
                            detail: Some(o.status.clone()),
                            href: format!("/admin/sales?order={}", o.id),
                        });
                    }
                    if query.len() <= 18 && query.bytes().all(|b| b.is_ascii_digit()) {
                        if let Ok(order_id) = query.parse::<i64>() {
                            if let Some(o) = ddb
                                .get_json::<OrderRecord>(
                                    &format!("ORDER#{}", pad_id(order_id)),
                                    "META",
                                )
                                .await
                                .map_err(map_dynamo_err)?
                            {
                                results.push(AdminSearchResultDto {
                                    kind: "Order",
                                    title: format!("Order #{}", o.id),
                                    detail: Some(o.status),
                                    href: format!("/admin/sales?order={}", o.id),
                                });
                            }
                        }
                    }
                }
                if admin || matches!(role, Role::Sales | Role::Manufacturing | Role::ReadOnly) {
                    let mut quotes: Vec<MfgQuoteRecord> = ddb
                        .query_gsi1_json("MFG_QUOTES", None, false, None)
                        .await
                        .map_err(map_dynamo_err)?;
                    quotes.sort_by_key(|a| std::cmp::Reverse(a.id));
                    for q in quotes
                        .into_iter()
                        .filter(|q| {
                            q.name.to_lowercase().contains(&q_lower)
                                || contains_lower(q.company.as_deref(), &q_lower)
                                || q.product_type.to_lowercase().contains(&q_lower)
                                || q.email.to_lowercase().contains(&q_lower)
                        })
                        .take(5)
                    {
                        results.push(AdminSearchResultDto {
                            kind: "Quote",
                            title: q.product_type,
                            detail: Some(format!("{} · {}", q.status, q.name)),
                            href: "/admin/manufacturing?tab=quotes".to_string(),
                        });
                    }
                }
                if admin || matches!(role, Role::Manufacturing | Role::Finance | Role::ReadOnly) {
                    let mut ests: Vec<MfgEstimateRecord> = ddb
                        .query_gsi1_json("MFG_ESTS", None, false, None)
                        .await
                        .map_err(map_dynamo_err)?;
                    ests.sort_by_key(|a| std::cmp::Reverse(a.id));
                    for e in ests
                        .into_iter()
                        .filter(|e| {
                            contains_lower(e.estimate_number.as_deref(), &q_lower)
                                || e.customer_name.to_lowercase().contains(&q_lower)
                        })
                        .take(5)
                    {
                        results.push(AdminSearchResultDto {
                            kind: "Estimate",
                            title: e.estimate_number.unwrap_or_default(),
                            detail: Some(format!("{} · {}", e.customer_name, e.status)),
                            href: "/admin/manufacturing?tab=estimates".to_string(),
                        });
                    }
                }
                if admin || matches!(role, Role::Manufacturing | Role::Inventory | Role::ReadOnly) {
                    let mut jobs: Vec<MfgJobRecord> = ddb
                        .query_gsi1_json("MFG_JOBS", None, false, None)
                        .await
                        .map_err(map_dynamo_err)?;
                    jobs.sort_by_key(|a| std::cmp::Reverse(a.id));
                    for j in jobs
                        .into_iter()
                        .filter(|j| contains_lower(j.job_number.as_deref(), &q_lower))
                        .take(5)
                    {
                        results.push(AdminSearchResultDto {
                            kind: "Job",
                            title: j.job_number.unwrap_or_default(),
                            detail: Some(j.status),
                            href: "/admin/manufacturing?tab=jobs".to_string(),
                        });
                    }
                }
                if admin || matches!(role, Role::Finance | Role::ReadOnly) {
                    let mut invs: Vec<MfgInvoiceRecord> = ddb
                        .query_gsi1_json("MFG_INVS", None, false, None)
                        .await
                        .map_err(map_dynamo_err)?;
                    invs.sort_by_key(|a| std::cmp::Reverse(a.id));
                    for i in invs
                        .into_iter()
                        .filter(|i| {
                            contains_lower(i.invoice_number.as_deref(), &q_lower)
                                || i.customer_name.to_lowercase().contains(&q_lower)
                        })
                        .take(5)
                    {
                        results.push(AdminSearchResultDto {
                            kind: "Invoice",
                            title: i.invoice_number.unwrap_or_default(),
                            detail: Some(format!("{} · {}", i.customer_name, i.status)),
                            href: format!("/admin/invoices/{}", i.id),
                        });
                    }
                }
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let pattern = format!("%{q_lower}%");
                if admin || matches!(role, Role::Inventory | Role::ReadOnly) {
                    let rows = sqlx::query(
                        "SELECT id, name, category FROM products \
                         WHERE LOWER(COALESCE(name, '')) LIKE $1 \
                            OR LOWER(COALESCE(description, '')) LIKE $1 \
                            OR LOWER(COALESCE(category, '')) LIKE $1 \
                         ORDER BY id DESC LIMIT 5",
                    )
                    .bind(&pattern)
                    .fetch_all(&pool)
                    .await
                    .map_err(|_| ApiError::Internal)?;
                    for row in rows {
                        let id: i64 = row.get("id");
                        results.push(AdminSearchResultDto {
                            kind: "Product",
                            title: row.get("name"),
                            detail: row.get("category"),
                            href: format!("/admin?product={id}"),
                        });
                    }
                }
                if admin || matches!(role, Role::Sales | Role::ReadOnly) {
                    let rows = sqlx::query(
                        "SELECT id, status FROM orders \
                         WHERE LOWER(COALESCE(customer_email, '')) LIKE $1 \
                            OR LOWER(COALESCE(status, '')) LIKE $1 \
                         ORDER BY id DESC LIMIT 5",
                    )
                    .bind(&pattern)
                    .fetch_all(&pool)
                    .await
                    .map_err(|_| ApiError::Internal)?;
                    for row in rows {
                        let id: i64 = row.get("id");
                        results.push(AdminSearchResultDto {
                            kind: "Order",
                            title: format!("Order #{id}"),
                            detail: row.get("status"),
                            href: format!("/admin/sales?order={id}"),
                        });
                    }
                    if query.len() <= 18 && query.bytes().all(|b| b.is_ascii_digit()) {
                        if let Ok(order_id) = query.parse::<i64>() {
                            if let Some(row) =
                                sqlx::query("SELECT id, status FROM orders WHERE id = $1")
                                    .bind(order_id)
                                    .fetch_optional(&pool)
                                    .await
                                    .map_err(|_| ApiError::Internal)?
                            {
                                let id: i64 = row.get("id");
                                results.push(AdminSearchResultDto {
                                    kind: "Order",
                                    title: format!("Order #{id}"),
                                    detail: row.get("status"),
                                    href: format!("/admin/sales?order={id}"),
                                });
                            }
                        }
                    }
                }
                if admin || matches!(role, Role::Sales | Role::Manufacturing | Role::ReadOnly) {
                    let rows = sqlx::query(
                        "SELECT product_type, status, name FROM manufacturing_quote_requests \
                         WHERE LOWER(COALESCE(name, '')) LIKE $1 \
                            OR LOWER(COALESCE(company, '')) LIKE $1 \
                            OR LOWER(COALESCE(product_type, '')) LIKE $1 \
                            OR LOWER(COALESCE(email, '')) LIKE $1 \
                         ORDER BY id DESC LIMIT 5",
                    )
                    .bind(&pattern)
                    .fetch_all(&pool)
                    .await
                    .map_err(|_| ApiError::Internal)?;
                    for row in rows {
                        let status: String = row.get("status");
                        let name: String = row.get("name");
                        results.push(AdminSearchResultDto {
                            kind: "Quote",
                            title: row.get("product_type"),
                            detail: Some(format!("{status} · {name}")),
                            href: "/admin/manufacturing?tab=quotes".to_string(),
                        });
                    }
                }
                if admin || matches!(role, Role::Manufacturing | Role::Finance | Role::ReadOnly) {
                    let rows = sqlx::query(
                        "SELECT estimate_number, customer_name, status FROM manufacturing_estimates \
                         WHERE LOWER(COALESCE(estimate_number, '')) LIKE $1 \
                            OR LOWER(COALESCE(customer_name, '')) LIKE $1 \
                         ORDER BY id DESC LIMIT 5",
                    )
                    .bind(&pattern)
                    .fetch_all(&pool)
                    .await
                    .map_err(|_| ApiError::Internal)?;
                    for row in rows {
                        let customer: String = row.get("customer_name");
                        let status: String = row.get("status");
                        results.push(AdminSearchResultDto {
                            kind: "Estimate",
                            title: row
                                .get::<Option<String>, _>("estimate_number")
                                .unwrap_or_default(),
                            detail: Some(format!("{customer} · {status}")),
                            href: "/admin/manufacturing?tab=estimates".to_string(),
                        });
                    }
                }
                if admin || matches!(role, Role::Manufacturing | Role::Inventory | Role::ReadOnly) {
                    let rows = sqlx::query(
                        "SELECT job_number, status FROM manufacturing_jobs \
                         WHERE LOWER(COALESCE(job_number, '')) LIKE $1 \
                         ORDER BY id DESC LIMIT 5",
                    )
                    .bind(&pattern)
                    .fetch_all(&pool)
                    .await
                    .map_err(|_| ApiError::Internal)?;
                    for row in rows {
                        results.push(AdminSearchResultDto {
                            kind: "Job",
                            title: row
                                .get::<Option<String>, _>("job_number")
                                .unwrap_or_default(),
                            detail: row.get("status"),
                            href: "/admin/manufacturing?tab=jobs".to_string(),
                        });
                    }
                }
                if admin || matches!(role, Role::Finance | Role::ReadOnly) {
                    let rows = sqlx::query(
                        "SELECT id, invoice_number, customer_name, status FROM manufacturing_invoices \
                         WHERE LOWER(COALESCE(invoice_number, '')) LIKE $1 \
                            OR LOWER(COALESCE(customer_name, '')) LIKE $1 \
                         ORDER BY id DESC LIMIT 5",
                    )
                    .bind(&pattern)
                    .fetch_all(&pool)
                    .await
                    .map_err(|_| ApiError::Internal)?;
                    for row in rows {
                        let id: i64 = row.get("id");
                        let customer: String = row.get("customer_name");
                        let status: String = row.get("status");
                        results.push(AdminSearchResultDto {
                            kind: "Invoice",
                            title: row
                                .get::<Option<String>, _>("invoice_number")
                                .unwrap_or_default(),
                            detail: Some(format!("{customer} · {status}")),
                            href: format!("/admin/invoices/{id}"),
                        });
                    }
                }
            }
        }
        results.truncate(25);
        Ok(results)
    }
}

fn compute_ddb_party_balances(
    party: &PartyRecord,
    invoices: &[MfgInvoiceRecord],
    pos: &[PurchaseOrderRecord],
) -> PartyBalances {
    let receivable_sum: Decimal = invoices
        .iter()
        .filter(|i| {
            i.party_id == Some(party.id) && matches!(i.status.as_str(), "ISSUED" | "PARTIALLY_PAID")
        })
        .map(|i| i.balance_due)
        .sum();
    let payable_sum: Decimal = if party.party_type == "SUPPLIER" || party.party_type == "BOTH" {
        pos.iter()
            .filter(|p| {
                p.supplier_id == party.id
                    && matches!(
                        p.status.as_str(),
                        "SENT" | "PARTIALLY_RECEIVED" | "RECEIVED"
                    )
            })
            .map(|p| p.grand_total)
            .sum()
    } else {
        Decimal::ZERO
    };
    PartyBalances {
        receivable_sum,
        payable_sum,
    }
}

async fn pg_party_balances(
    pool: &PgPool,
    id: i64,
    party_type: &str,
) -> Result<PartyBalances, ApiError> {
    let receivable_sum: Decimal = sqlx::query_scalar(
        "SELECT COALESCE(SUM(balance_due), 0) FROM manufacturing_invoices \
         WHERE party_id = $1 AND status IN ('ISSUED', 'PARTIALLY_PAID')",
    )
    .bind(id)
    .fetch_one(pool)
    .await
    .map_err(|_| ApiError::Internal)?;
    let payable_sum: Decimal = if party_type == "SUPPLIER" || party_type == "BOTH" {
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
    Ok(PartyBalances {
        receivable_sum,
        payable_sum,
    })
}

async fn load_pg_po(
    pool: &PgPool,
    row: &sqlx::postgres::PgRow,
) -> Result<(PurchaseOrderRecord, String), ApiError> {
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
        .map(|l| PoLineRecord {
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
    Ok((
        PurchaseOrderRecord {
            id,
            po_number: row.get("po_number"),
            supplier_id,
            status: row.get("status"),
            expected_date: row.get("expected_date"),
            subtotal: row.get("subtotal"),
            tax_total: row.get("tax_total"),
            grand_total: row.get("grand_total"),
            created_at: row.get("created_at"),
            lines,
        },
        supplier_name,
    ))
}
