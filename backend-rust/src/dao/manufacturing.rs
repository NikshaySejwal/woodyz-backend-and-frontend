use std::collections::HashMap;

use chrono::{NaiveDate, Utc};
use rust_decimal::Decimal;
use sqlx::{PgPool, Row};

use crate::{
    dao::{
        dynamo_client::pad_id,
        map_dynamo_err,
        models::{
            IdSentinel, MfgCatalogItemRecord, MfgEstimateRecord, MfgInvoiceRecord, MfgJobRecord,
            MfgPageContentRecord, MfgQuoteRecord,
        },
        Dao,
    },
    db::{is_sqlx_occ_retryable, retry_occ, DEFAULT_OCC_MAX_ATTEMPTS},
    error::ApiError,
    sequences::{fiscal_number, fiscal_year_start, ist_today, job_number, next_sequence_value},
};

const DDB_CAS_ATTEMPTS: usize = 5;

pub(crate) fn map_pg_quote(row: &sqlx::postgres::PgRow) -> MfgQuoteRecord {
    MfgQuoteRecord {
        id: row.get("id"),
        name: row.get("name"),
        email: row.get("email"),
        phone: row.get("phone"),
        company: row.get("company"),
        product_type: row.get("product_type"),
        quantity: row.get("quantity"),
        required_delivery_date: row.get("required_delivery_date"),
        material_preference: row.get("material_preference"),
        process_preference: row.get("process_preference"),
        message: row.get("message"),
        status: row.get("status"),
        created_at: row.get("created_at"),
        assigned_owner: row.get("assigned_owner"),
        next_follow_up_date: row.get("next_follow_up_date"),
        internal_notes: row.get("internal_notes"),
    }
}

pub(crate) fn map_pg_estimate(row: &sqlx::postgres::PgRow) -> MfgEstimateRecord {
    let created_at = row.get("created_at");
    MfgEstimateRecord {
        id: row.get("id"),
        estimate_number: row.get("estimate_number"),
        quote_id: row.get("quote_id"),
        customer_name: row.get("customer_name"),
        customer_gstin: row.get("customer_gstin"),
        expiry_date: row.get("expiry_date"),
        tax_mode: row.get("tax_mode"),
        line_items_json: row.get("line_items_json"),
        subtotal: row.get("subtotal"),
        cgst: row.get("cgst"),
        sgst: row.get("sgst"),
        igst: row.get("igst"),
        total: row.get("total"),
        status: row.get("status"),
        created_at,
        updated_at: row.try_get("updated_at").unwrap_or(created_at),
    }
}

pub(crate) fn map_pg_job(row: &sqlx::postgres::PgRow) -> MfgJobRecord {
    MfgJobRecord {
        id: row.get("id"),
        job_number: row.get("job_number"),
        estimate_id: row.get("estimate_id"),
        status: row.get("status"),
        target_delivery_date: row.get("target_delivery_date"),
        actual_delivery_date: row.get("actual_delivery_date"),
        material_notes: row.get("material_notes"),
        estimated_material_cost: row.get("estimated_material_cost"),
        actual_material_cost: row.get("actual_material_cost"),
        updated_at: row.get("updated_at"),
    }
}

pub(crate) fn map_pg_invoice(row: &sqlx::postgres::PgRow) -> MfgInvoiceRecord {
    MfgInvoiceRecord {
        id: row.get("id"),
        invoice_number: row.get("invoice_number"),
        estimate_id: row.get("estimate_id"),
        doc_type: row.get("doc_type"),
        party_id: row.get("party_id"),
        customer_name: row.get("customer_name"),
        customer_gstin: row.get("customer_gstin"),
        customer_state_code: row.get("customer_state_code"),
        billing_address: row.get("billing_address"),
        shipping_address: row.get("shipping_address"),
        order_id: row.get("order_id"),
        job_id: row.get("job_id"),
        invoice_date: row.get("invoice_date"),
        tax_mode: row.get("tax_mode"),
        line_items_json: row.get("line_items_json"),
        subtotal: row.get("subtotal"),
        discount_total: row.get("discount_total"),
        cgst: row.get("cgst"),
        sgst: row.get("sgst"),
        igst: row.get("igst"),
        total: row.get("total"),
        amount_paid: row.get("amount_paid"),
        balance_due: row.get("balance_due"),
        status: row.get("status"),
        created_at: row.get("created_at"),
    }
}

pub struct NewQuoteInput {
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
}

pub struct NewEstimateInput {
    pub quote_id: i64,
    pub customer_name: String,
    pub customer_gstin: Option<String>,
    pub expiry_date: Option<NaiveDate>,
    pub tax_mode: String,
    pub line_items_json: String,
    pub subtotal: Decimal,
    pub cgst: Decimal,
    pub sgst: Decimal,
    pub igst: Decimal,
    pub total: Decimal,
}

pub struct CatalogItemInput {
    pub name: String,
    pub description: String,
    pub min_order_quantity: i32,
    pub materials: Vec<String>,
    pub base_price_min: Decimal,
    pub base_price_max: Decimal,
    pub lead_time: String,
    pub published: bool,
}

pub struct JobUpdateInput {
    pub status: String,
    pub target_delivery_date: Option<NaiveDate>,
    pub actual_delivery_date: Option<NaiveDate>,
    pub material_notes: Option<String>,
    pub estimated_material_cost: Option<Decimal>,
    pub actual_material_cost: Option<Decimal>,
}

impl Dao {
    // ---- Quotes ----

    pub async fn create_mfg_quote(&self, q: NewQuoteInput) -> Result<MfgQuoteRecord, ApiError> {
        let now = Utc::now().naive_utc();
        match self {
            Self::Dynamo(ddb) => {
                let id = ddb.next_id("mfg_quotes").await.map_err(map_dynamo_err)?;
                let rec = MfgQuoteRecord {
                    id,
                    name: q.name,
                    email: q.email,
                    phone: q.phone,
                    company: q.company,
                    product_type: q.product_type,
                    quantity: q.quantity,
                    required_delivery_date: q.required_delivery_date,
                    material_preference: q.material_preference,
                    process_preference: q.process_preference,
                    message: q.message,
                    status: "NEW".to_string(),
                    created_at: now,
                    assigned_owner: None,
                    next_follow_up_date: None,
                    internal_notes: None,
                };
                let pid = pad_id(id);
                ddb.put_json(
                    &format!("MFG_QUOTE#{pid}"),
                    "META",
                    Some(("MFG_QUOTES", &pid)),
                    None,
                    &rec,
                )
                .await
                .map_err(map_dynamo_err)?;
                Ok(rec)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let row = sqlx::query(
                    "INSERT INTO manufacturing_quote_requests \
                     (name, email, phone, company, product_type, quantity, required_delivery_date, \
                      material_preference, process_preference, message, status) \
                     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, 'NEW') \
                     RETURNING id, name, email, phone, company, product_type, quantity, required_delivery_date, \
                               material_preference, process_preference, message, status, created_at, \
                               assigned_owner, next_follow_up_date, internal_notes",
                )
                .bind(&q.name)
                .bind(&q.email)
                .bind(&q.phone)
                .bind(q.company.as_deref())
                .bind(&q.product_type)
                .bind(q.quantity)
                .bind(q.required_delivery_date)
                .bind(q.material_preference.as_deref())
                .bind(q.process_preference.as_deref())
                .bind(&q.message)
                .fetch_one(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok(map_pg_quote(&row))
            }
        }
    }

    pub async fn list_latest_mfg_quotes(
        &self,
        limit: i64,
    ) -> Result<Vec<MfgQuoteRecord>, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let mut rows: Vec<MfgQuoteRecord> = ddb
                    .query_gsi1_json("MFG_QUOTES", None, false, Some(limit.max(1) as i32))
                    .await
                    .map_err(map_dynamo_err)?;
                rows.sort_by_key(|a| std::cmp::Reverse((a.created_at, a.id)));
                Ok(rows)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let rows = sqlx::query(
                    "SELECT id, name, email, phone, company, product_type, quantity, required_delivery_date, \
                            material_preference, process_preference, message, status, created_at, \
                            assigned_owner, next_follow_up_date, internal_notes \
                     FROM manufacturing_quote_requests ORDER BY created_at DESC, id DESC LIMIT $1",
                )
                .bind(limit)
                .fetch_all(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok(rows.iter().map(map_pg_quote).collect())
            }
        }
    }

    pub async fn get_mfg_quote(&self, id: i64) -> Result<Option<MfgQuoteRecord>, ApiError> {
        match self {
            Self::Dynamo(ddb) => ddb
                .get_json(&format!("MFG_QUOTE#{}", pad_id(id)), "META")
                .await
                .map_err(map_dynamo_err),
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let row = sqlx::query(
                    "SELECT id, name, email, phone, company, product_type, quantity, required_delivery_date, \
                            material_preference, process_preference, message, status, created_at, \
                            assigned_owner, next_follow_up_date, internal_notes \
                     FROM manufacturing_quote_requests WHERE id = $1",
                )
                .bind(id)
                .fetch_optional(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok(row.as_ref().map(map_pg_quote))
            }
        }
    }

    pub async fn update_mfg_quote(
        &self,
        id: i64,
        status: &str,
        assigned_owner: Option<&str>,
        next_follow_up_date: Option<NaiveDate>,
        internal_notes: Option<&str>,
    ) -> Result<MfgQuoteRecord, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let pid = pad_id(id);
                let pk = format!("MFG_QUOTE#{pid}");
                for _ in 0..DDB_CAS_ATTEMPTS {
                    let Some((mut rec, raw)): Option<(MfgQuoteRecord, String)> = ddb
                        .get_json_raw(&pk, "META")
                        .await
                        .map_err(map_dynamo_err)?
                    else {
                        return Err(ApiError::NotFound("Quote not found".to_string()));
                    };
                    rec.status = status.to_string();
                    rec.assigned_owner = assigned_owner.map(ToString::to_string);
                    rec.next_follow_up_date = next_follow_up_date;
                    rec.internal_notes = internal_notes.map(ToString::to_string);
                    let tx = ddb
                        .tx_put_json_cas(&pk, "META", Some(("MFG_QUOTES", &pid)), None, &rec, &raw)
                        .map_err(map_dynamo_err)?;
                    if ddb.transact_write(vec![tx]).await.map_err(map_dynamo_err)? {
                        return Ok(rec);
                    }
                }
                Err(ApiError::Internal)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let row = sqlx::query(
                    "UPDATE manufacturing_quote_requests \
                     SET status = $2, assigned_owner = $3, next_follow_up_date = $4, internal_notes = $5 \
                     WHERE id = $1 \
                     RETURNING id, name, email, phone, company, product_type, quantity, required_delivery_date, \
                               material_preference, process_preference, message, status, created_at, \
                               assigned_owner, next_follow_up_date, internal_notes",
                )
                .bind(id)
                .bind(status)
                .bind(assigned_owner)
                .bind(next_follow_up_date)
                .bind(internal_notes)
                .fetch_optional(&pool)
                .await
                .map_err(|_| ApiError::Internal)?
                .ok_or_else(|| ApiError::NotFound("Quote not found".to_string()))?;
                Ok(map_pg_quote(&row))
            }
        }
    }

    // ---- Manufacturing Page Content ----

    pub async fn get_mfg_page_content(&self) -> Result<Option<MfgPageContentRecord>, ApiError> {
        match self {
            Self::Dynamo(ddb) => ddb
                .get_json("MFG_CONTENT", "1")
                .await
                .map_err(map_dynamo_err),
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let row = sqlx::query(
                    "SELECT draft_json, published_json, updated_by, updated_at \
                     FROM manufacturing_page_content WHERE id = 1",
                )
                .fetch_optional(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok(row.map(|r| MfgPageContentRecord {
                    draft_json: r.get("draft_json"),
                    published_json: r.get("published_json"),
                    updated_by: r.get("updated_by"),
                    updated_at: r.get("updated_at"),
                }))
            }
        }
    }

    pub async fn upsert_mfg_page_content(
        &self,
        draft_json: &str,
        publish: bool,
        updated_by: &str,
    ) -> Result<MfgPageContentRecord, ApiError> {
        let now = Utc::now().naive_utc();
        match self {
            Self::Dynamo(ddb) => {
                let existing: Option<MfgPageContentRecord> = ddb
                    .get_json("MFG_CONTENT", "1")
                    .await
                    .map_err(map_dynamo_err)?;
                let published_json = if publish {
                    Some(draft_json.to_string())
                } else {
                    existing.and_then(|e| e.published_json)
                };
                let rec = MfgPageContentRecord {
                    draft_json: Some(draft_json.to_string()),
                    published_json,
                    updated_by: Some(updated_by.to_string()),
                    updated_at: Some(now),
                };
                ddb.put_json("MFG_CONTENT", "1", None, None, &rec)
                    .await
                    .map_err(map_dynamo_err)?;
                Ok(rec)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let row = sqlx::query(
                    "INSERT INTO manufacturing_page_content (id, draft_json, published_json, updated_by, updated_at) \
                     VALUES (1, $1, CASE WHEN $2 THEN $1 ELSE NULL END, $3, $4) \
                     ON CONFLICT (id) DO UPDATE SET \
                       draft_json = EXCLUDED.draft_json, \
                       published_json = CASE WHEN $2 THEN EXCLUDED.draft_json ELSE manufacturing_page_content.published_json END, \
                       updated_by = EXCLUDED.updated_by, \
                       updated_at = EXCLUDED.updated_at \
                     RETURNING draft_json, published_json, updated_by, updated_at",
                )
                .bind(draft_json)
                .bind(publish)
                .bind(updated_by)
                .bind(now)
                .fetch_one(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok(MfgPageContentRecord {
                    draft_json: row.get("draft_json"),
                    published_json: row.get("published_json"),
                    updated_by: row.get("updated_by"),
                    updated_at: row.get("updated_at"),
                })
            }
        }
    }

    // ---- Manufacturing Catalog ----

    pub async fn list_mfg_catalog_items(
        &self,
        published_only: bool,
    ) -> Result<Vec<MfgCatalogItemRecord>, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let mut items: Vec<MfgCatalogItemRecord> = ddb
                    .query_gsi1_json("MFG_CAT", None, true, None)
                    .await
                    .map_err(map_dynamo_err)?;
                if published_only {
                    items.retain(|i| i.published);
                }
                items.sort_by(|a, b| (&a.name, a.id).cmp(&(&b.name, b.id)));
                Ok(items)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                load_pg_catalog_items(&pool, published_only).await
            }
        }
    }

    pub async fn create_mfg_catalog_item(
        &self,
        item: CatalogItemInput,
    ) -> Result<MfgCatalogItemRecord, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let id = ddb.next_id("mfg_catalog").await.map_err(map_dynamo_err)?;
                let rec = MfgCatalogItemRecord {
                    id,
                    name: item.name,
                    description: item.description,
                    min_order_quantity: item.min_order_quantity,
                    materials: item.materials,
                    base_price_min: item.base_price_min,
                    base_price_max: item.base_price_max,
                    lead_time: item.lead_time,
                    published: item.published,
                };
                let pid = pad_id(id);
                ddb.put_json(
                    &format!("MFG_CAT#{pid}"),
                    "META",
                    Some(("MFG_CAT", &pid)),
                    None,
                    &rec,
                )
                .await
                .map_err(map_dynamo_err)?;
                Ok(rec)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let id = retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
                    let mut tx = pool.begin().await?;
                    let id: i64 = sqlx::query_scalar(
                        "INSERT INTO manufacturing_catalog_items \
                         (name, description, minimum_order_quantity, base_price_min, base_price_max, lead_time, published) \
                         VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id",
                    )
                    .bind(&item.name)
                    .bind(&item.description)
                    .bind(item.min_order_quantity)
                    .bind(item.base_price_min)
                    .bind(item.base_price_max)
                    .bind(&item.lead_time)
                    .bind(item.published)
                    .fetch_one(&mut *tx)
                    .await?;
                    for mat in &item.materials {
                        sqlx::query(
                            "INSERT INTO manufacturing_catalog_materials (catalog_item_id, material) VALUES ($1, $2)",
                        )
                        .bind(id)
                        .bind(mat)
                        .execute(&mut *tx)
                        .await?;
                    }
                    tx.commit().await?;
                    Ok::<i64, sqlx::Error>(id)
                })
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok(MfgCatalogItemRecord {
                    id,
                    name: item.name,
                    description: item.description,
                    min_order_quantity: item.min_order_quantity,
                    materials: item.materials,
                    base_price_min: item.base_price_min,
                    base_price_max: item.base_price_max,
                    lead_time: item.lead_time,
                    published: item.published,
                })
            }
        }
    }

    pub async fn update_mfg_catalog_item(
        &self,
        id: i64,
        item: CatalogItemInput,
    ) -> Result<Option<MfgCatalogItemRecord>, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let pid = pad_id(id);
                let pk = format!("MFG_CAT#{pid}");
                if !ddb.exists(&pk, "META").await.map_err(map_dynamo_err)? {
                    return Ok(None);
                }
                let rec = MfgCatalogItemRecord {
                    id,
                    name: item.name,
                    description: item.description,
                    min_order_quantity: item.min_order_quantity,
                    materials: item.materials,
                    base_price_min: item.base_price_min,
                    base_price_max: item.base_price_max,
                    lead_time: item.lead_time,
                    published: item.published,
                };
                ddb.put_json(&pk, "META", Some(("MFG_CAT", &pid)), None, &rec)
                    .await
                    .map_err(map_dynamo_err)?;
                Ok(Some(rec))
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let found =
                    retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
                        let mut tx = pool.begin().await?;
                        let res = sqlx::query(
                            "UPDATE manufacturing_catalog_items \
                             SET name = $2, description = $3, minimum_order_quantity = $4, \
                                 base_price_min = $5, base_price_max = $6, lead_time = $7, published = $8 \
                             WHERE id = $1",
                        )
                        .bind(id)
                        .bind(&item.name)
                        .bind(&item.description)
                        .bind(item.min_order_quantity)
                        .bind(item.base_price_min)
                        .bind(item.base_price_max)
                        .bind(&item.lead_time)
                        .bind(item.published)
                        .execute(&mut *tx)
                        .await?;
                        if res.rows_affected() == 0 {
                            tx.rollback().await.ok();
                            return Ok::<bool, sqlx::Error>(false);
                        }
                        sqlx::query(
                            "DELETE FROM manufacturing_catalog_materials WHERE catalog_item_id = $1",
                        )
                        .bind(id)
                        .execute(&mut *tx)
                        .await?;
                        for mat in &item.materials {
                            sqlx::query(
                                "INSERT INTO manufacturing_catalog_materials (catalog_item_id, material) VALUES ($1, $2)",
                            )
                            .bind(id)
                            .bind(mat)
                            .execute(&mut *tx)
                            .await?;
                        }
                        tx.commit().await?;
                        Ok(true)
                    })
                    .await
                    .map_err(|_| ApiError::Internal)?;
                if !found {
                    return Ok(None);
                }
                Ok(Some(MfgCatalogItemRecord {
                    id,
                    name: item.name,
                    description: item.description,
                    min_order_quantity: item.min_order_quantity,
                    materials: item.materials,
                    base_price_min: item.base_price_min,
                    base_price_max: item.base_price_max,
                    lead_time: item.lead_time,
                    published: item.published,
                }))
            }
        }
    }

    pub async fn delete_mfg_catalog_item(&self, id: i64) -> Result<bool, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let pk = format!("MFG_CAT#{}", pad_id(id));
                if !ddb.exists(&pk, "META").await.map_err(map_dynamo_err)? {
                    return Ok(false);
                }
                ddb.delete_item(&pk, "META").await.map_err(map_dynamo_err)?;
                Ok(true)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
                    let mut tx = pool.begin().await?;
                    sqlx::query(
                        "DELETE FROM manufacturing_catalog_materials WHERE catalog_item_id = $1",
                    )
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
                    let res = sqlx::query("DELETE FROM manufacturing_catalog_items WHERE id = $1")
                        .bind(id)
                        .execute(&mut *tx)
                        .await?;
                    tx.commit().await?;
                    Ok::<bool, sqlx::Error>(res.rows_affected() > 0)
                })
                .await
                .map_err(|_| ApiError::Internal)
            }
        }
    }

    // ---- Estimates / Jobs / Manufacturing Invoices ----

    pub async fn list_mfg_estimates(&self) -> Result<Vec<MfgEstimateRecord>, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let mut rows: Vec<MfgEstimateRecord> = ddb
                    .query_gsi1_json("MFG_ESTS", None, false, None)
                    .await
                    .map_err(map_dynamo_err)?;
                rows.sort_by_key(|a| std::cmp::Reverse((a.created_at, a.id)));
                Ok(rows)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let rows = sqlx::query(
                    "SELECT id, estimate_number, quote_id, customer_name, customer_gstin, expiry_date, \
                            tax_mode, line_items_json, subtotal, cgst, sgst, igst, total, status, \
                            created_at, updated_at \
                     FROM manufacturing_estimates ORDER BY created_at DESC, id DESC",
                )
                .fetch_all(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok(rows.iter().map(map_pg_estimate).collect())
            }
        }
    }

    pub async fn create_mfg_estimate(
        &self,
        input: NewEstimateInput,
    ) -> Result<MfgEstimateRecord, ApiError> {
        let today = ist_today();
        let seq_key = format!("EST-{}", fiscal_year_start(today));
        match self {
            Self::Dynamo(ddb) => {
                let quote: MfgQuoteRecord = ddb
                    .get_json(&format!("MFG_QUOTE#{}", pad_id(input.quote_id)), "META")
                    .await
                    .map_err(map_dynamo_err)?
                    .ok_or_else(|| ApiError::BadRequest("Quote not found".to_string()))?;
                if quote.status != "QUALIFIED" {
                    return Err(ApiError::BadRequest(
                        "Only qualified quotes can be estimated".to_string(),
                    ));
                }
                let seq = ddb.next_id(&seq_key).await.map_err(map_dynamo_err)?;
                let id = ddb.next_id("mfg_estimates").await.map_err(map_dynamo_err)?;
                let now = Utc::now().naive_utc();
                let rec = MfgEstimateRecord {
                    id,
                    estimate_number: Some(fiscal_number("EST", today, seq)),
                    quote_id: input.quote_id,
                    customer_name: input.customer_name,
                    customer_gstin: input.customer_gstin,
                    expiry_date: input.expiry_date,
                    tax_mode: input.tax_mode,
                    line_items_json: input.line_items_json,
                    subtotal: input.subtotal,
                    cgst: input.cgst,
                    sgst: input.sgst,
                    igst: input.igst,
                    total: input.total,
                    status: "DRAFT".to_string(),
                    created_at: now,
                    updated_at: now,
                };
                let pid = pad_id(id);
                ddb.put_json(
                    &format!("MFG_EST#{pid}"),
                    "META",
                    Some(("MFG_ESTS", &pid)),
                    None,
                    &rec,
                )
                .await
                .map_err(map_dynamo_err)?;
                Ok(rec)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
                    let mut tx = pool.begin().await?;
                    let quote_status: Option<String> = sqlx::query_scalar(
                        "SELECT status FROM manufacturing_quote_requests WHERE id = $1",
                    )
                    .bind(input.quote_id)
                    .fetch_optional(&mut *tx)
                    .await?;
                    match quote_status.as_deref() {
                        None => {
                            tx.rollback().await.ok();
                            return Ok(Err(ApiError::BadRequest("Quote not found".to_string())));
                        }
                        Some("QUALIFIED") => {}
                        Some(_) => {
                            tx.rollback().await.ok();
                            return Ok(Err(ApiError::BadRequest(
                                "Only qualified quotes can be estimated".to_string(),
                            )));
                        }
                    }
                    let seq = next_sequence_value(&mut tx, &seq_key).await?;
                    let est_number = fiscal_number("EST", today, seq);
                    let row = sqlx::query(
                        "INSERT INTO manufacturing_estimates \
                         (estimate_number, quote_id, customer_name, customer_gstin, expiry_date, tax_mode, \
                          line_items_json, subtotal, cgst, sgst, igst, total, status) \
                         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, 'DRAFT') \
                         RETURNING id, estimate_number, quote_id, customer_name, customer_gstin, expiry_date, \
                                   tax_mode, line_items_json, subtotal, cgst, sgst, igst, total, status, created_at, updated_at",
                    )
                    .bind(&est_number)
                    .bind(input.quote_id)
                    .bind(&input.customer_name)
                    .bind(input.customer_gstin.as_deref())
                    .bind(input.expiry_date)
                    .bind(&input.tax_mode)
                    .bind(&input.line_items_json)
                    .bind(input.subtotal)
                    .bind(input.cgst)
                    .bind(input.sgst)
                    .bind(input.igst)
                    .bind(input.total)
                    .fetch_one(&mut *tx)
                    .await?;
                    tx.commit().await?;
                    Ok::<Result<MfgEstimateRecord, ApiError>, sqlx::Error>(Ok(map_pg_estimate(&row)))
                })
                .await
                .map_err(|_| ApiError::Internal)?
            }
        }
    }

    pub async fn update_mfg_estimate(
        &self,
        id: i64,
        input: NewEstimateInput,
    ) -> Result<MfgEstimateRecord, ApiError> {
        let now = Utc::now().naive_utc();
        match self {
            Self::Dynamo(ddb) => {
                let pid = pad_id(id);
                let pk = format!("MFG_EST#{pid}");
                for _ in 0..DDB_CAS_ATTEMPTS {
                    let Some((mut rec, raw)): Option<(MfgEstimateRecord, String)> = ddb
                        .get_json_raw(&pk, "META")
                        .await
                        .map_err(map_dynamo_err)?
                    else {
                        return Err(ApiError::BadRequest("Estimate not found".to_string()));
                    };
                    if rec.status != "DRAFT" || rec.quote_id != input.quote_id {
                        return Err(ApiError::BadRequest(
                            "Only draft estimates can be edited without changing their quote"
                                .to_string(),
                        ));
                    }
                    rec.customer_name = input.customer_name.clone();
                    rec.customer_gstin = input.customer_gstin.clone();
                    rec.expiry_date = input.expiry_date;
                    rec.tax_mode = input.tax_mode.clone();
                    rec.line_items_json = input.line_items_json.clone();
                    rec.subtotal = input.subtotal;
                    rec.cgst = input.cgst;
                    rec.sgst = input.sgst;
                    rec.igst = input.igst;
                    rec.total = input.total;
                    rec.updated_at = now;
                    let tx = ddb
                        .tx_put_json_cas(&pk, "META", Some(("MFG_ESTS", &pid)), None, &rec, &raw)
                        .map_err(map_dynamo_err)?;
                    if ddb.transact_write(vec![tx]).await.map_err(map_dynamo_err)? {
                        return Ok(rec);
                    }
                }
                Err(ApiError::Internal)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
                    let mut tx = pool.begin().await?;
                    let existing =
                        sqlx::query("SELECT quote_id, status FROM manufacturing_estimates WHERE id = $1")
                            .bind(id)
                            .fetch_optional(&mut *tx)
                            .await?;
                    let Some(row) = existing else {
                        tx.rollback().await.ok();
                        return Ok(Err(ApiError::BadRequest("Estimate not found".to_string())));
                    };
                    let status: String = row.get("status");
                    let existing_quote_id: i64 = row.get("quote_id");
                    if status != "DRAFT" || existing_quote_id != input.quote_id {
                        tx.rollback().await.ok();
                        return Ok(Err(ApiError::BadRequest(
                            "Only draft estimates can be edited without changing their quote"
                                .to_string(),
                        )));
                    }
                    let updated = sqlx::query(
                        "UPDATE manufacturing_estimates \
                         SET customer_name = $2, customer_gstin = $3, expiry_date = $4, tax_mode = $5, \
                             line_items_json = $6, subtotal = $7, cgst = $8, sgst = $9, igst = $10, \
                             total = $11, updated_at = $12 \
                         WHERE id = $1 \
                         RETURNING id, estimate_number, quote_id, customer_name, customer_gstin, expiry_date, \
                                   tax_mode, line_items_json, subtotal, cgst, sgst, igst, total, status, created_at, updated_at",
                    )
                    .bind(id)
                    .bind(&input.customer_name)
                    .bind(input.customer_gstin.as_deref())
                    .bind(input.expiry_date)
                    .bind(&input.tax_mode)
                    .bind(&input.line_items_json)
                    .bind(input.subtotal)
                    .bind(input.cgst)
                    .bind(input.sgst)
                    .bind(input.igst)
                    .bind(input.total)
                    .bind(now)
                    .fetch_one(&mut *tx)
                    .await?;
                    tx.commit().await?;
                    Ok::<Result<MfgEstimateRecord, ApiError>, sqlx::Error>(Ok(map_pg_estimate(&updated)))
                })
                .await
                .map_err(|_| ApiError::Internal)?
            }
        }
    }

    pub async fn update_mfg_estimate_status(
        &self,
        id: i64,
        next: &str,
    ) -> Result<MfgEstimateRecord, ApiError> {
        let now = Utc::now().naive_utc();
        match self {
            Self::Dynamo(ddb) => {
                let pid = pad_id(id);
                let pk = format!("MFG_EST#{pid}");
                for _ in 0..DDB_CAS_ATTEMPTS {
                    let Some((mut rec, raw)): Option<(MfgEstimateRecord, String)> = ddb
                        .get_json_raw(&pk, "META")
                        .await
                        .map_err(map_dynamo_err)?
                    else {
                        return Err(ApiError::BadRequest("Estimate not found".to_string()));
                    };
                    let valid = (rec.status == "DRAFT" && next == "SENT")
                        || (rec.status == "SENT" && (next == "ACCEPTED" || next == "DECLINED"));
                    if !valid {
                        return Err(ApiError::BadRequest(
                            "Invalid estimate status transition".to_string(),
                        ));
                    }
                    rec.status = next.to_string();
                    rec.updated_at = now;
                    let mut txs = vec![ddb
                        .tx_put_json_cas(&pk, "META", Some(("MFG_ESTS", &pid)), None, &rec, &raw)
                        .map_err(map_dynamo_err)?];
                    if next == "SENT" {
                        let qpid = pad_id(rec.quote_id);
                        let qpk = format!("MFG_QUOTE#{qpid}");
                        if let Some((mut q, qraw)) = ddb
                            .get_json_raw::<MfgQuoteRecord>(&qpk, "META")
                            .await
                            .map_err(map_dynamo_err)?
                        {
                            q.status = "ESTIMATE_SENT".to_string();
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
                    if ddb.transact_write(txs).await.map_err(map_dynamo_err)? {
                        return Ok(rec);
                    }
                }
                Err(ApiError::Internal)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
                    let mut tx = pool.begin().await?;
                    let existing =
                        sqlx::query("SELECT quote_id, status FROM manufacturing_estimates WHERE id = $1")
                            .bind(id)
                            .fetch_optional(&mut *tx)
                            .await?;
                    let Some(row) = existing else {
                        tx.rollback().await.ok();
                        return Ok(Err(ApiError::BadRequest("Estimate not found".to_string())));
                    };
                    let current: String = row.get("status");
                    let quote_id: i64 = row.get("quote_id");
                    let valid = (current == "DRAFT" && next == "SENT")
                        || (current == "SENT" && (next == "ACCEPTED" || next == "DECLINED"));
                    if !valid {
                        tx.rollback().await.ok();
                        return Ok(Err(ApiError::BadRequest(
                            "Invalid estimate status transition".to_string(),
                        )));
                    }
                    let updated = sqlx::query(
                        "UPDATE manufacturing_estimates SET status = $2, updated_at = $3 WHERE id = $1 \
                         RETURNING id, estimate_number, quote_id, customer_name, customer_gstin, expiry_date, \
                                   tax_mode, line_items_json, subtotal, cgst, sgst, igst, total, status, created_at, updated_at",
                    )
                    .bind(id)
                    .bind(next)
                    .bind(now)
                    .fetch_one(&mut *tx)
                    .await?;
                    if next == "SENT" {
                        sqlx::query(
                            "UPDATE manufacturing_quote_requests SET status = 'ESTIMATE_SENT' WHERE id = $1",
                        )
                        .bind(quote_id)
                        .execute(&mut *tx)
                        .await?;
                    }
                    tx.commit().await?;
                    Ok::<Result<MfgEstimateRecord, ApiError>, sqlx::Error>(Ok(map_pg_estimate(&updated)))
                })
                .await
                .map_err(|_| ApiError::Internal)?
            }
        }
    }

    pub async fn convert_estimate_to_job(
        &self,
        estimate_id: i64,
    ) -> Result<MfgJobRecord, ApiError> {
        let now = Utc::now().naive_utc();
        match self {
            Self::Dynamo(ddb) => {
                let epid = pad_id(estimate_id);
                let epk = format!("MFG_EST#{epid}");
                let sentinel_pk = format!("MFG_EST_JOB#{epid}");
                let inv_sentinel_pk = format!("MFG_EST_INV#{epid}");
                for _ in 0..DDB_CAS_ATTEMPTS {
                    let Some((mut est, eraw)): Option<(MfgEstimateRecord, String)> = ddb
                        .get_json_raw(&epk, "META")
                        .await
                        .map_err(map_dynamo_err)?
                    else {
                        return Err(ApiError::BadRequest("Estimate not found".to_string()));
                    };
                    if est.status != "ACCEPTED" && est.status != "INVOICED" {
                        return Err(ApiError::BadRequest(
                            "Only accepted estimates can be converted".to_string(),
                        ));
                    }
                    if ddb
                        .exists(&sentinel_pk, "UNIQUE")
                        .await
                        .map_err(map_dynamo_err)?
                    {
                        return Err(ApiError::BadRequest(
                            "Estimate already has a manufacturing job".to_string(),
                        ));
                    }
                    let has_inv = ddb
                        .exists(&inv_sentinel_pk, "UNIQUE")
                        .await
                        .map_err(map_dynamo_err)?;
                    let seq = ddb.next_id("JOB").await.map_err(map_dynamo_err)?;
                    let jid = ddb.next_id("mfg_jobs").await.map_err(map_dynamo_err)?;
                    let job = MfgJobRecord {
                        id: jid,
                        job_number: Some(job_number(seq)),
                        estimate_id,
                        status: "NOT_STARTED".to_string(),
                        target_delivery_date: None,
                        actual_delivery_date: None,
                        material_notes: None,
                        estimated_material_cost: None,
                        actual_material_cost: None,
                        updated_at: now,
                    };
                    est.status = if has_inv {
                        "JOB_AND_INVOICED"
                    } else {
                        "CONVERTED_TO_JOB"
                    }
                    .to_string();
                    est.updated_at = now;
                    let jpid = pad_id(jid);
                    let mut txs = vec![
                        ddb.tx_put_json(
                            &format!("MFG_JOB#{jpid}"),
                            "META",
                            Some(("MFG_JOBS", &jpid)),
                            None,
                            &job,
                            true,
                        )
                        .map_err(map_dynamo_err)?,
                        ddb.tx_put_json(
                            &sentinel_pk,
                            "UNIQUE",
                            None,
                            None,
                            &IdSentinel { id: jid },
                            true,
                        )
                        .map_err(map_dynamo_err)?,
                        ddb.tx_put_json_cas(
                            &epk,
                            "META",
                            Some(("MFG_ESTS", &epid)),
                            None,
                            &est,
                            &eraw,
                        )
                        .map_err(map_dynamo_err)?,
                    ];
                    let qpid = pad_id(est.quote_id);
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
                    if ddb.transact_write(txs).await.map_err(map_dynamo_err)? {
                        return Ok(job);
                    }
                }
                Err(ApiError::Internal)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
                    let mut tx = pool.begin().await?;
                    let existing =
                        sqlx::query("SELECT quote_id, status FROM manufacturing_estimates WHERE id = $1")
                            .bind(estimate_id)
                            .fetch_optional(&mut *tx)
                            .await?;
                    let Some(row) = existing else {
                        tx.rollback().await.ok();
                        return Ok(Err(ApiError::BadRequest("Estimate not found".to_string())));
                    };
                    let status: String = row.get("status");
                    let quote_id: i64 = row.get("quote_id");
                    if status != "ACCEPTED" && status != "INVOICED" {
                        tx.rollback().await.ok();
                        return Ok(Err(ApiError::BadRequest(
                            "Only accepted estimates can be converted".to_string(),
                        )));
                    }
                    let has_job: bool = sqlx::query_scalar(
                        "SELECT EXISTS(SELECT 1 FROM manufacturing_jobs WHERE estimate_id = $1)",
                    )
                    .bind(estimate_id)
                    .fetch_one(&mut *tx)
                    .await?;
                    if has_job {
                        tx.rollback().await.ok();
                        return Ok(Err(ApiError::BadRequest(
                            "Estimate already has a manufacturing job".to_string(),
                        )));
                    }
                    let has_inv: bool = sqlx::query_scalar(
                        "SELECT EXISTS(SELECT 1 FROM manufacturing_invoices WHERE estimate_id = $1)",
                    )
                    .bind(estimate_id)
                    .fetch_one(&mut *tx)
                    .await?;
                    let seq = next_sequence_value(&mut tx, "JOB").await?;
                    let jnum = job_number(seq);
                    let job_row = sqlx::query(
                        "INSERT INTO manufacturing_jobs (job_number, estimate_id, status, updated_at) \
                         VALUES ($1, $2, 'NOT_STARTED', $3) \
                         RETURNING id, job_number, estimate_id, status, target_delivery_date, \
                                   actual_delivery_date, material_notes, estimated_material_cost, \
                                   actual_material_cost, updated_at",
                    )
                    .bind(&jnum)
                    .bind(estimate_id)
                    .bind(now)
                    .fetch_one(&mut *tx)
                    .await?;
                    let next_est_status = if has_inv {
                        "JOB_AND_INVOICED"
                    } else {
                        "CONVERTED_TO_JOB"
                    };
                    sqlx::query(
                        "UPDATE manufacturing_estimates SET status = $2, updated_at = $3 WHERE id = $1",
                    )
                    .bind(estimate_id)
                    .bind(next_est_status)
                    .bind(now)
                    .execute(&mut *tx)
                    .await?;
                    sqlx::query("UPDATE manufacturing_quote_requests SET status = 'WON' WHERE id = $1")
                        .bind(quote_id)
                        .execute(&mut *tx)
                        .await?;
                    tx.commit().await?;
                    Ok::<Result<MfgJobRecord, ApiError>, sqlx::Error>(Ok(map_pg_job(&job_row)))
                })
                .await
                .map_err(|_| ApiError::Internal)?
            }
        }
    }

    pub async fn convert_estimate_to_invoice(
        &self,
        estimate_id: i64,
    ) -> Result<MfgInvoiceRecord, ApiError> {
        let today = ist_today();
        let now = Utc::now().naive_utc();
        let seq_key = format!("INV-{}", fiscal_year_start(today));
        match self {
            Self::Dynamo(ddb) => {
                let epid = pad_id(estimate_id);
                let epk = format!("MFG_EST#{epid}");
                let inv_sentinel = format!("MFG_EST_INV#{epid}");
                let job_sentinel = format!("MFG_EST_JOB#{epid}");
                for _ in 0..DDB_CAS_ATTEMPTS {
                    let Some((mut est, eraw)): Option<(MfgEstimateRecord, String)> = ddb
                        .get_json_raw(&epk, "META")
                        .await
                        .map_err(map_dynamo_err)?
                    else {
                        return Err(ApiError::BadRequest("Estimate not found".to_string()));
                    };
                    if est.status != "ACCEPTED" && est.status != "CONVERTED_TO_JOB" {
                        return Err(ApiError::BadRequest(
                            "Only accepted estimates can be converted".to_string(),
                        ));
                    }
                    if ddb
                        .exists(&inv_sentinel, "UNIQUE")
                        .await
                        .map_err(map_dynamo_err)?
                    {
                        return Err(ApiError::BadRequest(
                            "Estimate already has an invoice".to_string(),
                        ));
                    }
                    let has_job = ddb
                        .exists(&job_sentinel, "UNIQUE")
                        .await
                        .map_err(map_dynamo_err)?;
                    let seq = ddb.next_id(&seq_key).await.map_err(map_dynamo_err)?;
                    let inv_id = ddb.next_id("mfg_invoices").await.map_err(map_dynamo_err)?;
                    let inv = MfgInvoiceRecord {
                        id: inv_id,
                        invoice_number: Some(fiscal_number("INV", today, seq)),
                        estimate_id: Some(estimate_id),
                        doc_type: "INVOICE".to_string(),
                        party_id: None,
                        customer_name: est.customer_name.clone(),
                        customer_gstin: est.customer_gstin.clone(),
                        customer_state_code: None,
                        billing_address: None,
                        shipping_address: None,
                        order_id: None,
                        job_id: None,
                        invoice_date: today,
                        tax_mode: Some(est.tax_mode.clone()),
                        line_items_json: est.line_items_json.clone(),
                        subtotal: est.subtotal,
                        discount_total: Decimal::ZERO,
                        cgst: est.cgst,
                        sgst: est.sgst,
                        igst: est.igst,
                        total: est.total,
                        amount_paid: Decimal::ZERO,
                        balance_due: est.total,
                        status: "ISSUED".to_string(),
                        created_at: now,
                    };
                    est.status = if has_job {
                        "JOB_AND_INVOICED"
                    } else {
                        "INVOICED"
                    }
                    .to_string();
                    est.updated_at = now;
                    let ipid = pad_id(inv_id);
                    let mut txs = vec![
                        ddb.tx_put_json(
                            &format!("MFG_INV#{ipid}"),
                            "META",
                            Some(("MFG_INVS", &ipid)),
                            None,
                            &inv,
                            true,
                        )
                        .map_err(map_dynamo_err)?,
                        ddb.tx_put_json(
                            &inv_sentinel,
                            "UNIQUE",
                            None,
                            None,
                            &IdSentinel { id: inv_id },
                            true,
                        )
                        .map_err(map_dynamo_err)?,
                        ddb.tx_put_json_cas(
                            &epk,
                            "META",
                            Some(("MFG_ESTS", &epid)),
                            None,
                            &est,
                            &eraw,
                        )
                        .map_err(map_dynamo_err)?,
                    ];
                    let qpid = pad_id(est.quote_id);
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
                    let existing = sqlx::query(
                        "SELECT quote_id, customer_name, customer_gstin, tax_mode, line_items_json, \
                                subtotal, cgst, sgst, igst, total, status \
                         FROM manufacturing_estimates WHERE id = $1",
                    )
                    .bind(estimate_id)
                    .fetch_optional(&mut *tx)
                    .await?;
                    let Some(row) = existing else {
                        tx.rollback().await.ok();
                        return Ok(Err(ApiError::BadRequest("Estimate not found".to_string())));
                    };
                    let status: String = row.get("status");
                    let quote_id: i64 = row.get("quote_id");
                    if status != "ACCEPTED" && status != "CONVERTED_TO_JOB" {
                        tx.rollback().await.ok();
                        return Ok(Err(ApiError::BadRequest(
                            "Only accepted estimates can be converted".to_string(),
                        )));
                    }
                    let has_inv: bool = sqlx::query_scalar(
                        "SELECT EXISTS(SELECT 1 FROM manufacturing_invoices WHERE estimate_id = $1)",
                    )
                    .bind(estimate_id)
                    .fetch_one(&mut *tx)
                    .await?;
                    if has_inv {
                        tx.rollback().await.ok();
                        return Ok(Err(ApiError::BadRequest(
                            "Estimate already has an invoice".to_string(),
                        )));
                    }
                    let has_job: bool = sqlx::query_scalar(
                        "SELECT EXISTS(SELECT 1 FROM manufacturing_jobs WHERE estimate_id = $1)",
                    )
                    .bind(estimate_id)
                    .fetch_one(&mut *tx)
                    .await?;
                    let seq = next_sequence_value(&mut tx, &seq_key).await?;
                    let inv_number = fiscal_number("INV", today, seq);
                    let total: Decimal = row.get("total");
                    let inv_row = sqlx::query(
                        "INSERT INTO manufacturing_invoices \
                         (invoice_number, estimate_id, doc_type, customer_name, customer_gstin, tax_mode, \
                          line_items_json, subtotal, cgst, sgst, igst, total, discount_total, amount_paid, \
                          balance_due, status, invoice_date) \
                         VALUES ($1, $2, 'INVOICE', $3, $4, $5, $6, $7, $8, $9, $10, $11, 0, 0, $11, 'ISSUED', $12) \
                         RETURNING id, invoice_number, estimate_id, doc_type, party_id, customer_name, \
                                   customer_gstin, customer_state_code, billing_address, shipping_address, \
                                   order_id, job_id, invoice_date, tax_mode, line_items_json, subtotal, \
                                   discount_total, cgst, sgst, igst, total, amount_paid, balance_due, status, created_at",
                    )
                    .bind(&inv_number)
                    .bind(estimate_id)
                    .bind(row.get::<String, _>("customer_name"))
                    .bind(row.get::<Option<String>, _>("customer_gstin"))
                    .bind(row.get::<String, _>("tax_mode"))
                    .bind(row.get::<String, _>("line_items_json"))
                    .bind(row.get::<Decimal, _>("subtotal"))
                    .bind(row.get::<Decimal, _>("cgst"))
                    .bind(row.get::<Decimal, _>("sgst"))
                    .bind(row.get::<Decimal, _>("igst"))
                    .bind(total)
                    .bind(today)
                    .fetch_one(&mut *tx)
                    .await?;
                    let next_est_status = if has_job {
                        "JOB_AND_INVOICED"
                    } else {
                        "INVOICED"
                    };
                    sqlx::query(
                        "UPDATE manufacturing_estimates SET status = $2, updated_at = $3 WHERE id = $1",
                    )
                    .bind(estimate_id)
                    .bind(next_est_status)
                    .bind(now)
                    .execute(&mut *tx)
                    .await?;
                    sqlx::query("UPDATE manufacturing_quote_requests SET status = 'WON' WHERE id = $1")
                        .bind(quote_id)
                        .execute(&mut *tx)
                        .await?;
                    tx.commit().await?;
                    Ok::<Result<MfgInvoiceRecord, ApiError>, sqlx::Error>(Ok(map_pg_invoice(&inv_row)))
                })
                .await
                .map_err(|_| ApiError::Internal)?
            }
        }
    }

    pub async fn list_mfg_jobs(&self) -> Result<Vec<MfgJobRecord>, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let mut rows: Vec<MfgJobRecord> = ddb
                    .query_gsi1_json("MFG_JOBS", None, false, None)
                    .await
                    .map_err(map_dynamo_err)?;
                rows.sort_by_key(|a| std::cmp::Reverse((a.updated_at, a.id)));
                Ok(rows)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let rows = sqlx::query(
                    "SELECT id, job_number, estimate_id, status, target_delivery_date, actual_delivery_date, \
                            material_notes, estimated_material_cost, actual_material_cost, updated_at \
                     FROM manufacturing_jobs ORDER BY updated_at DESC, id DESC",
                )
                .fetch_all(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok(rows.iter().map(map_pg_job).collect())
            }
        }
    }

    pub async fn get_mfg_job(&self, id: i64) -> Result<Option<MfgJobRecord>, ApiError> {
        match self {
            Self::Dynamo(ddb) => ddb
                .get_json(&format!("MFG_JOB#{}", pad_id(id)), "META")
                .await
                .map_err(map_dynamo_err),
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let row = sqlx::query(
                    "SELECT id, job_number, estimate_id, status, target_delivery_date, actual_delivery_date, \
                            material_notes, estimated_material_cost, actual_material_cost, updated_at \
                     FROM manufacturing_jobs WHERE id = $1",
                )
                .bind(id)
                .fetch_optional(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok(row.as_ref().map(map_pg_job))
            }
        }
    }

    pub async fn update_mfg_job(
        &self,
        id: i64,
        input: JobUpdateInput,
        validate_transition: impl Fn(&str, &str) -> bool,
    ) -> Result<MfgJobRecord, ApiError> {
        let now = Utc::now().naive_utc();
        match self {
            Self::Dynamo(ddb) => {
                let pid = pad_id(id);
                let pk = format!("MFG_JOB#{pid}");
                for _ in 0..DDB_CAS_ATTEMPTS {
                    let Some((mut job, raw)): Option<(MfgJobRecord, String)> = ddb
                        .get_json_raw(&pk, "META")
                        .await
                        .map_err(map_dynamo_err)?
                    else {
                        return Err(ApiError::BadRequest(
                            "Manufacturing job not found".to_string(),
                        ));
                    };
                    if !validate_transition(&job.status, &input.status) {
                        return Err(ApiError::BadRequest(
                            "Invalid job status transition".to_string(),
                        ));
                    }
                    job.status = input.status.clone();
                    job.target_delivery_date = input.target_delivery_date;
                    job.actual_delivery_date = input.actual_delivery_date;
                    job.material_notes = input.material_notes.clone();
                    job.estimated_material_cost = input.estimated_material_cost;
                    job.actual_material_cost = input.actual_material_cost;
                    job.updated_at = now;
                    let tx = ddb
                        .tx_put_json_cas(&pk, "META", Some(("MFG_JOBS", &pid)), None, &job, &raw)
                        .map_err(map_dynamo_err)?;
                    if ddb.transact_write(vec![tx]).await.map_err(map_dynamo_err)? {
                        return Ok(job);
                    }
                }
                Err(ApiError::Internal)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let current: Option<String> =
                    sqlx::query_scalar("SELECT status FROM manufacturing_jobs WHERE id = $1")
                        .bind(id)
                        .fetch_optional(&pool)
                        .await
                        .map_err(|_| ApiError::Internal)?;
                let Some(cur_status) = current else {
                    return Err(ApiError::BadRequest(
                        "Manufacturing job not found".to_string(),
                    ));
                };
                if !validate_transition(&cur_status, &input.status) {
                    return Err(ApiError::BadRequest(
                        "Invalid job status transition".to_string(),
                    ));
                }
                let row = sqlx::query(
                    "UPDATE manufacturing_jobs \
                     SET status = $2, target_delivery_date = $3, actual_delivery_date = $4, \
                         material_notes = $5, estimated_material_cost = $6, actual_material_cost = $7, \
                         updated_at = $8 \
                     WHERE id = $1 \
                     RETURNING id, job_number, estimate_id, status, target_delivery_date, actual_delivery_date, \
                               material_notes, estimated_material_cost, actual_material_cost, updated_at",
                )
                .bind(id)
                .bind(&input.status)
                .bind(input.target_delivery_date)
                .bind(input.actual_delivery_date)
                .bind(input.material_notes.as_deref())
                .bind(input.estimated_material_cost)
                .bind(input.actual_material_cost)
                .bind(now)
                .fetch_one(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok(map_pg_job(&row))
            }
        }
    }

    pub async fn list_mfg_invoices(
        &self,
        doc_type: Option<&str>,
    ) -> Result<Vec<MfgInvoiceRecord>, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let mut rows: Vec<MfgInvoiceRecord> = ddb
                    .query_gsi1_json("MFG_INVS", None, false, None)
                    .await
                    .map_err(map_dynamo_err)?;
                if let Some(dt) = doc_type {
                    rows.retain(|r| r.doc_type == dt);
                }
                rows.sort_by_key(|a| std::cmp::Reverse((a.created_at, a.id)));
                Ok(rows)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let rows = match doc_type {
                    Some(dt) => sqlx::query(
                        "SELECT id, invoice_number, estimate_id, doc_type, party_id, customer_name, \
                                customer_gstin, customer_state_code, billing_address, shipping_address, \
                                order_id, job_id, invoice_date, tax_mode, line_items_json, subtotal, \
                                discount_total, cgst, sgst, igst, total, amount_paid, balance_due, status, created_at \
                         FROM manufacturing_invoices WHERE doc_type = $1 ORDER BY created_at DESC, id DESC",
                    )
                    .bind(dt)
                    .fetch_all(&pool)
                    .await,
                    None => sqlx::query(
                        "SELECT id, invoice_number, estimate_id, doc_type, party_id, customer_name, \
                                customer_gstin, customer_state_code, billing_address, shipping_address, \
                                order_id, job_id, invoice_date, tax_mode, line_items_json, subtotal, \
                                discount_total, cgst, sgst, igst, total, amount_paid, balance_due, status, created_at \
                         FROM manufacturing_invoices ORDER BY created_at DESC, id DESC",
                    )
                    .fetch_all(&pool)
                    .await,
                }
                .map_err(|_| ApiError::Internal)?;
                Ok(rows.iter().map(map_pg_invoice).collect())
            }
        }
    }

    pub async fn get_mfg_invoice(&self, id: i64) -> Result<Option<MfgInvoiceRecord>, ApiError> {
        match self {
            Self::Dynamo(ddb) => ddb
                .get_json(&format!("MFG_INV#{}", pad_id(id)), "META")
                .await
                .map_err(map_dynamo_err),
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let row = sqlx::query(
                    "SELECT id, invoice_number, estimate_id, doc_type, party_id, customer_name, \
                            customer_gstin, customer_state_code, billing_address, shipping_address, \
                            order_id, job_id, invoice_date, tax_mode, line_items_json, subtotal, \
                            discount_total, cgst, sgst, igst, total, amount_paid, balance_due, status, created_at \
                     FROM manufacturing_invoices WHERE id = $1",
                )
                .bind(id)
                .fetch_optional(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok(row.as_ref().map(map_pg_invoice))
            }
        }
    }
}

async fn load_pg_catalog_items(
    pool: &PgPool,
    published_only: bool,
) -> Result<Vec<MfgCatalogItemRecord>, ApiError> {
    let sql = if published_only {
        "SELECT id, name, description, minimum_order_quantity, base_price_min, base_price_max, lead_time, published \
         FROM manufacturing_catalog_items WHERE published = TRUE ORDER BY name ASC, id ASC"
    } else {
        "SELECT id, name, description, minimum_order_quantity, base_price_min, base_price_max, lead_time, published \
         FROM manufacturing_catalog_items ORDER BY name ASC, id ASC"
    };
    let rows = sqlx::query(sql)
        .fetch_all(pool)
        .await
        .map_err(|_| ApiError::Internal)?;
    let mat_rows = sqlx::query(
        "SELECT catalog_item_id, material FROM manufacturing_catalog_materials ORDER BY catalog_item_id ASC",
    )
    .fetch_all(pool)
    .await
    .map_err(|_| ApiError::Internal)?;
    let mut materials_by_id: HashMap<i64, Vec<String>> = HashMap::new();
    for m in mat_rows {
        let item_id: i64 = m.get("catalog_item_id");
        let mat: String = m.get("material");
        materials_by_id.entry(item_id).or_default().push(mat);
    }
    Ok(rows
        .iter()
        .map(|row| {
            let id: i64 = row.get("id");
            MfgCatalogItemRecord {
                id,
                name: row.get("name"),
                description: row.get("description"),
                min_order_quantity: row.get("minimum_order_quantity"),
                materials: materials_by_id.remove(&id).unwrap_or_default(),
                base_price_min: row.get("base_price_min"),
                base_price_max: row.get("base_price_max"),
                lead_time: row.get("lead_time"),
                published: row.get("published"),
            }
        })
        .collect())
}
