use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post, put},
    Json, Router,
};
use chrono::{NaiveDate, NaiveDateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::Row;

use crate::{
    auth::{resolve_auth_user, Role},
    db::{is_sqlx_occ_retryable, retry_occ, DEFAULT_OCC_MAX_ATTEMPTS},
    error::ApiError,
    sequences::{fiscal_number, fiscal_year_start, ist_today, job_number, next_sequence_value},
    state::AppState,
};

const EST_READ_ROLES: &[Role] = &[
    Role::Admin,
    Role::SuperAdmin,
    Role::Manufacturing,
    Role::Finance,
    Role::ReadOnly,
];
const EST_WRITE_ROLES: &[Role] = &[Role::Admin, Role::SuperAdmin, Role::Manufacturing];
const JOB_READ_ROLES: &[Role] = &[
    Role::Admin,
    Role::SuperAdmin,
    Role::Manufacturing,
    Role::Inventory,
    Role::ReadOnly,
];
const JOB_WRITE_ROLES: &[Role] = &[
    Role::Admin,
    Role::SuperAdmin,
    Role::Manufacturing,
    Role::Inventory,
];
const INV_READ_ROLES: &[Role] = &[Role::Admin, Role::SuperAdmin, Role::Finance, Role::ReadOnly];
const INV_WRITE_ROLES: &[Role] = &[Role::Admin, Role::SuperAdmin, Role::Finance];
const JOB_PIPELINE: &[&str] = &["NOT_STARTED", "IN_PRODUCTION", "QC", "READY", "DELIVERED"];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EstimateLineDto {
    pub description: String,
    pub hsn_sac: Option<String>,
    pub quantity: Decimal,
    pub rate: Decimal,
    pub gst_rate: Decimal,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EstimateCreateRequest {
    pub quote_id: Option<i64>,
    pub customer_name: Option<String>,
    pub customer_gstin: Option<String>,
    pub expiry_date: Option<NaiveDate>,
    pub tax_mode: Option<String>,
    pub line_items: Option<Vec<EstimateLineDto>>,
}

#[derive(Debug, Deserialize)]
pub struct EstimateStatusRequest {
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobUpdateRequest {
    pub status: Option<String>,
    pub target_delivery_date: Option<NaiveDate>,
    pub actual_delivery_date: Option<NaiveDate>,
    pub material_notes: Option<String>,
    pub estimated_material_cost: Option<Decimal>,
    pub actual_material_cost: Option<Decimal>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EstimateResponseDto {
    pub id: i64,
    pub estimate_number: Option<String>,
    pub quote_id: i64,
    pub customer_name: String,
    pub customer_gstin: Option<String>,
    pub expiry_date: Option<NaiveDate>,
    pub tax_mode: String,
    pub line_items: Vec<EstimateLineDto>,
    pub subtotal: Decimal,
    pub cgst: Decimal,
    pub sgst: Decimal,
    pub igst: Decimal,
    pub total: Decimal,
    pub status: String,
    pub created_at: NaiveDateTime,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobDto {
    pub id: i64,
    pub job_number: Option<String>,
    pub estimate_id: i64,
    pub status: String,
    pub target_delivery_date: Option<NaiveDate>,
    pub actual_delivery_date: Option<NaiveDate>,
    pub material_notes: Option<String>,
    pub estimated_material_cost: Option<Decimal>,
    pub actual_material_cost: Option<Decimal>,
    pub updated_at: NaiveDateTime,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManufacturingInvoiceDto {
    pub id: i64,
    pub invoice_number: Option<String>,
    pub estimate_id: Option<i64>,
    pub customer_name: String,
    pub customer_gstin: Option<String>,
    pub tax_mode: Option<String>,
    pub line_items: Vec<EstimateLineDto>,
    pub subtotal: Decimal,
    pub cgst: Decimal,
    pub sgst: Decimal,
    pub igst: Decimal,
    pub total: Decimal,
    pub status: String,
    pub created_at: NaiveDateTime,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/admin/manufacturing/estimates",
            get(list_estimates).post(create_estimate),
        )
        .route(
            "/api/admin/manufacturing/estimates/{id}",
            put(update_estimate),
        )
        .route(
            "/api/admin/manufacturing/estimates/{id}/status",
            put(update_estimate_status),
        )
        .route(
            "/api/admin/manufacturing/estimates/{id}/convert-to-job",
            post(convert_to_job),
        )
        .route(
            "/api/admin/manufacturing/estimates/{id}/convert-to-invoice",
            post(convert_to_invoice),
        )
        .route("/api/admin/manufacturing/jobs", get(list_jobs))
        .route("/api/admin/manufacturing/jobs/{id}", put(update_job))
        .route("/api/admin/manufacturing/invoices", get(list_invoices))
        .route("/api/admin/manufacturing/invoices/{id}", get(get_invoice))
}

fn round2(val: Decimal) -> Decimal {
    val.round_dp_with_strategy(2, rust_decimal::RoundingStrategy::MidpointAwayFromZero)
}

pub struct ComputedTaxTotals {
    pub tax_mode: String,
    pub subtotal: Decimal,
    pub cgst: Decimal,
    pub sgst: Decimal,
    pub igst: Decimal,
    pub total: Decimal,
}

pub fn compute_estimate_totals(
    tax_mode_raw: &str,
    items: &[EstimateLineDto],
) -> Result<ComputedTaxTotals, ApiError> {
    let tax_mode = tax_mode_raw.trim().to_ascii_uppercase();
    if tax_mode != "IGST" && tax_mode != "CGST_SGST" {
        return Err(ApiError::BadRequest(
            "Tax mode must be IGST or CGST_SGST".to_string(),
        ));
    }
    if items.is_empty() || items.len() > 50 {
        return Err(ApiError::BadRequest(
            "lineItems must contain 1 to 50 entries".to_string(),
        ));
    }
    let hundred = Decimal::from(100);
    let two = Decimal::from(2);
    let mut subtotal = Decimal::ZERO;
    let mut total_tax = Decimal::ZERO;
    for line in items {
        if line.description.trim().is_empty()
            || line.description.len() > 200
            || line.hsn_sac.as_deref().map(str::len).unwrap_or(0) > 8
            || line.quantity <= Decimal::ZERO
            || line.rate < Decimal::ZERO
            || line.gst_rate < Decimal::ZERO
            || line.gst_rate > hundred
        {
            return Err(ApiError::BadRequest(
                "Invalid estimate line quantity, rate, or GST rate".to_string(),
            ));
        }
        let line_sub = round2(line.quantity * line.rate);
        subtotal += line_sub;
        total_tax += round2((line_sub * line.gst_rate) / hundred);
    }
    subtotal = round2(subtotal);
    total_tax = round2(total_tax);
    let cgst = if tax_mode == "IGST" {
        Decimal::ZERO
    } else {
        round2(total_tax / two)
    };
    let sgst = if tax_mode == "IGST" {
        Decimal::ZERO
    } else {
        round2(total_tax - cgst)
    };
    let igst = if tax_mode == "IGST" {
        total_tax
    } else {
        Decimal::ZERO
    };
    Ok(ComputedTaxTotals {
        tax_mode,
        subtotal,
        cgst,
        sgst,
        igst,
        total: round2(subtotal + total_tax),
    })
}

pub fn is_valid_job_transition(current: &str, next: &str) -> bool {
    if next == "CANCELLED" {
        return current != "DELIVERED" && current != "CANCELLED";
    }
    if current == "DELIVERED" || current == "CANCELLED" {
        return false;
    }
    let (Some(cur_idx), Some(next_idx)) = (
        JOB_PIPELINE.iter().position(|s| *s == current),
        JOB_PIPELINE.iter().position(|s| *s == next),
    ) else {
        return false;
    };
    next_idx == cur_idx || next_idx == cur_idx + 1
}

fn map_estimate(row: &sqlx::postgres::PgRow) -> Result<EstimateResponseDto, ApiError> {
    let raw_items: String = row.get("line_items_json");
    let line_items = serde_json::from_str(&raw_items).map_err(|_| ApiError::Internal)?;
    Ok(EstimateResponseDto {
        id: row.get("id"),
        estimate_number: row.get("estimate_number"),
        quote_id: row.get("quote_id"),
        customer_name: row.get("customer_name"),
        customer_gstin: row.get("customer_gstin"),
        expiry_date: row.get("expiry_date"),
        tax_mode: row.get("tax_mode"),
        line_items,
        subtotal: row.get("subtotal"),
        cgst: row.get("cgst"),
        sgst: row.get("sgst"),
        igst: row.get("igst"),
        total: row.get("total"),
        status: row.get("status"),
        created_at: row.get("created_at"),
    })
}

fn map_job(row: &sqlx::postgres::PgRow) -> JobDto {
    JobDto {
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

fn map_mfg_invoice(row: &sqlx::postgres::PgRow) -> Result<ManufacturingInvoiceDto, ApiError> {
    let raw_items: String = row.get("line_items_json");
    let line_items = serde_json::from_str(&raw_items).map_err(|_| ApiError::Internal)?;
    Ok(ManufacturingInvoiceDto {
        id: row.get("id"),
        invoice_number: row.get("invoice_number"),
        estimate_id: row.get("estimate_id"),
        customer_name: row.get("customer_name"),
        customer_gstin: row.get("customer_gstin"),
        tax_mode: row.get("tax_mode"),
        line_items,
        subtotal: row.get("subtotal"),
        cgst: row.get("cgst"),
        sgst: row.get("sgst"),
        igst: row.get("igst"),
        total: row.get("total"),
        status: row.get("status"),
        created_at: row.get("created_at"),
    })
}

async fn list_estimates(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<EstimateResponseDto>>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(EST_READ_ROLES)?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let rows = sqlx::query(
        "SELECT id, estimate_number, quote_id, customer_name, customer_gstin, expiry_date, tax_mode, \
                line_items_json, subtotal, cgst, sgst, igst, total, status, created_at \
         FROM manufacturing_estimates ORDER BY created_at DESC, id DESC",
    )
    .fetch_all(&pool)
    .await
    .map_err(|_| ApiError::Internal)?;
    rows.iter()
        .map(map_estimate)
        .collect::<Result<Vec<_>, _>>()
        .map(Json)
}

async fn create_estimate(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<EstimateCreateRequest>,
) -> Result<(StatusCode, Json<EstimateResponseDto>), ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(EST_WRITE_ROLES)?;
    let quote_id = req
        .quote_id
        .ok_or_else(|| ApiError::BadRequest("quoteId is required".to_string()))?;
    let customer_name = req
        .customer_name
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_string();
    if customer_name.is_empty() || customer_name.len() > 160 {
        return Err(ApiError::BadRequest(
            "customerName is required (max 160 chars)".to_string(),
        ));
    }
    let customer_gstin = req
        .customer_gstin
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    let items = req
        .line_items
        .ok_or_else(|| ApiError::BadRequest("lineItems is required".to_string()))?;
    let totals = compute_estimate_totals(req.tax_mode.as_deref().unwrap_or(""), &items)?;
    let items_json = serde_json::to_string(&items).map_err(|_| ApiError::Internal)?;
    let today = ist_today();
    let seq_key = format!("EST-{}", fiscal_year_start(today));

    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let estimate = retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
        let mut tx = pool.begin().await?;
        let quote_status: Option<String> =
            sqlx::query_scalar("SELECT status FROM manufacturing_quote_requests WHERE id = $1")
                .bind(quote_id)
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
                       tax_mode, line_items_json, subtotal, cgst, sgst, igst, total, status, created_at",
        )
        .bind(&est_number)
        .bind(quote_id)
        .bind(&customer_name)
        .bind(customer_gstin.as_deref())
        .bind(req.expiry_date)
        .bind(&totals.tax_mode)
        .bind(&items_json)
        .bind(totals.subtotal)
        .bind(totals.cgst)
        .bind(totals.sgst)
        .bind(totals.igst)
        .bind(totals.total)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok::<Result<EstimateResponseDto, ApiError>, sqlx::Error>(map_estimate(&row))
    })
    .await
    .map_err(|_| ApiError::Internal)??;

    Ok((StatusCode::CREATED, Json(estimate)))
}

async fn update_estimate(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<EstimateCreateRequest>,
) -> Result<Json<EstimateResponseDto>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(EST_WRITE_ROLES)?;
    let quote_id = req
        .quote_id
        .ok_or_else(|| ApiError::BadRequest("quoteId is required".to_string()))?;
    let customer_name = req
        .customer_name
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_string();
    if customer_name.is_empty() || customer_name.len() > 160 {
        return Err(ApiError::BadRequest(
            "customerName is required (max 160 chars)".to_string(),
        ));
    }
    let customer_gstin = req
        .customer_gstin
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    let items = req
        .line_items
        .ok_or_else(|| ApiError::BadRequest("lineItems is required".to_string()))?;
    let totals = compute_estimate_totals(req.tax_mode.as_deref().unwrap_or(""), &items)?;
    let items_json = serde_json::to_string(&items).map_err(|_| ApiError::Internal)?;

    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let estimate = retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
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
        if status != "DRAFT" || existing_quote_id != quote_id {
            tx.rollback().await.ok();
            return Ok(Err(ApiError::BadRequest(
                "Only draft estimates can be edited without changing their quote".to_string(),
            )));
        }
        let updated = sqlx::query(
            "UPDATE manufacturing_estimates \
             SET customer_name = $2, customer_gstin = $3, expiry_date = $4, tax_mode = $5, \
                 line_items_json = $6, subtotal = $7, cgst = $8, sgst = $9, igst = $10, \
                 total = $11, updated_at = $12 \
             WHERE id = $1 \
             RETURNING id, estimate_number, quote_id, customer_name, customer_gstin, expiry_date, \
                       tax_mode, line_items_json, subtotal, cgst, sgst, igst, total, status, created_at",
        )
        .bind(id)
        .bind(&customer_name)
        .bind(customer_gstin.as_deref())
        .bind(req.expiry_date)
        .bind(&totals.tax_mode)
        .bind(&items_json)
        .bind(totals.subtotal)
        .bind(totals.cgst)
        .bind(totals.sgst)
        .bind(totals.igst)
        .bind(totals.total)
        .bind(Utc::now().naive_utc())
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok::<Result<EstimateResponseDto, ApiError>, sqlx::Error>(map_estimate(&updated))
    })
    .await
    .map_err(|_| ApiError::Internal)??;

    Ok(Json(estimate))
}

async fn update_estimate_status(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<EstimateStatusRequest>,
) -> Result<Json<EstimateResponseDto>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(EST_WRITE_ROLES)?;
    let next = req
        .status
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase();
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;

    let estimate = retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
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
                       tax_mode, line_items_json, subtotal, cgst, sgst, igst, total, status, created_at",
        )
        .bind(id)
        .bind(&next)
        .bind(Utc::now().naive_utc())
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
        Ok::<Result<EstimateResponseDto, ApiError>, sqlx::Error>(map_estimate(&updated))
    })
    .await
    .map_err(|_| ApiError::Internal)??;

    Ok(Json(estimate))
}

async fn convert_to_job(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(estimate_id): Path<i64>,
) -> Result<(StatusCode, Json<JobDto>), ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(EST_WRITE_ROLES)?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;

    let job = retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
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
        .bind(Utc::now().naive_utc())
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
        .bind(Utc::now().naive_utc())
        .execute(&mut *tx)
        .await?;
        sqlx::query("UPDATE manufacturing_quote_requests SET status = 'WON' WHERE id = $1")
            .bind(quote_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok::<Result<JobDto, ApiError>, sqlx::Error>(Ok(map_job(&job_row)))
    })
    .await
    .map_err(|_| ApiError::Internal)??;

    Ok((StatusCode::CREATED, Json(job)))
}

async fn convert_to_invoice(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(estimate_id): Path<i64>,
) -> Result<(StatusCode, Json<ManufacturingInvoiceDto>), ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(INV_WRITE_ROLES)?;
    let today = ist_today();
    let seq_key = format!("INV-{}", fiscal_year_start(today));
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;

    let invoice = retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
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
             RETURNING id, invoice_number, estimate_id, customer_name, customer_gstin, tax_mode, \
                       line_items_json, subtotal, cgst, sgst, igst, total, status, created_at",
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
        .bind(Utc::now().naive_utc())
        .execute(&mut *tx)
        .await?;
        sqlx::query("UPDATE manufacturing_quote_requests SET status = 'WON' WHERE id = $1")
            .bind(quote_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok::<Result<ManufacturingInvoiceDto, ApiError>, sqlx::Error>(map_mfg_invoice(&inv_row))
    })
    .await
    .map_err(|_| ApiError::Internal)??;

    Ok((StatusCode::CREATED, Json(invoice)))
}

async fn list_jobs(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<JobDto>>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(JOB_READ_ROLES)?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let rows = sqlx::query(
        "SELECT id, job_number, estimate_id, status, target_delivery_date, actual_delivery_date, \
                material_notes, estimated_material_cost, actual_material_cost, updated_at \
         FROM manufacturing_jobs ORDER BY updated_at DESC, id DESC",
    )
    .fetch_all(&pool)
    .await
    .map_err(|_| ApiError::Internal)?;
    Ok(Json(rows.iter().map(map_job).collect()))
}

async fn update_job(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(update): Json<JobUpdateRequest>,
) -> Result<Json<JobDto>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(JOB_WRITE_ROLES)?;
    let next = update
        .status
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase();
    if update
        .estimated_material_cost
        .map(|c| c < Decimal::ZERO)
        .unwrap_or(false)
        || update
            .actual_material_cost
            .map(|c| c < Decimal::ZERO)
            .unwrap_or(false)
    {
        return Err(ApiError::BadRequest(
            "Material costs cannot be negative".to_string(),
        ));
    }
    if update.material_notes.as_deref().map(str::len).unwrap_or(0) > 5000 {
        return Err(ApiError::BadRequest(
            "materialNotes exceeds 5000 chars".to_string(),
        ));
    }

    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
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
    if !is_valid_job_transition(&cur_status, &next) {
        return Err(ApiError::BadRequest(
            "Invalid job status transition".to_string(),
        ));
    }

    let actual_date = update.actual_delivery_date.or_else(|| {
        if next == "DELIVERED" {
            Some(ist_today())
        } else {
            None
        }
    });
    let notes = update
        .material_notes
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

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
    .bind(&next)
    .bind(update.target_delivery_date)
    .bind(actual_date)
    .bind(notes)
    .bind(update.estimated_material_cost)
    .bind(update.actual_material_cost)
    .bind(Utc::now().naive_utc())
    .fetch_one(&pool)
    .await
    .map_err(|_| ApiError::Internal)?;

    Ok(Json(map_job(&row)))
}

async fn list_invoices(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<ManufacturingInvoiceDto>>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(INV_READ_ROLES)?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let rows = sqlx::query(
        "SELECT id, invoice_number, estimate_id, customer_name, customer_gstin, tax_mode, \
                line_items_json, subtotal, cgst, sgst, igst, total, status, created_at \
         FROM manufacturing_invoices ORDER BY created_at DESC, id DESC",
    )
    .fetch_all(&pool)
    .await
    .map_err(|_| ApiError::Internal)?;
    rows.iter()
        .map(map_mfg_invoice)
        .collect::<Result<Vec<_>, _>>()
        .map(Json)
}

async fn get_invoice(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<Json<ManufacturingInvoiceDto>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(INV_READ_ROLES)?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let row = sqlx::query(
        "SELECT id, invoice_number, estimate_id, customer_name, customer_gstin, tax_mode, \
                line_items_json, subtotal, cgst, sgst, igst, total, status, created_at \
         FROM manufacturing_invoices WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(&pool)
    .await
    .map_err(|_| ApiError::Internal)?
    .ok_or_else(|| ApiError::NotFound("Invoice not found".to_string()))?;
    Ok(Json(map_mfg_invoice(&row)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_exact_gst_split_for_odd_paise() {
        let items = vec![EstimateLineDto {
            description: "Plaque".to_string(),
            hsn_sac: Some("4420".to_string()),
            quantity: Decimal::ONE,
            rate: Decimal::new(10005, 2), // 100.05
            gst_rate: Decimal::from(5),   // tax = 5.0025 -> 5.00, 100.05 * 18% -> 18.01
        }];
        let mut items_18 = items;
        items_18[0].gst_rate = Decimal::from(18);
        let intra = compute_estimate_totals("CGST_SGST", &items_18).unwrap();
        assert_eq!(intra.cgst + intra.sgst, Decimal::new(1801, 2));
        assert_eq!(intra.igst, Decimal::ZERO);
        assert_eq!(intra.total, Decimal::new(11806, 2));

        let inter = compute_estimate_totals("IGST", &items_18).unwrap();
        assert_eq!(inter.cgst, Decimal::ZERO);
        assert_eq!(inter.sgst, Decimal::ZERO);
        assert_eq!(inter.igst, Decimal::new(1801, 2));
    }

    #[test]
    fn enforces_job_pipeline_transitions() {
        assert!(is_valid_job_transition("NOT_STARTED", "IN_PRODUCTION"));
        assert!(!is_valid_job_transition("NOT_STARTED", "READY"));
        assert!(is_valid_job_transition("QC", "CANCELLED"));
        assert!(!is_valid_job_transition("DELIVERED", "CANCELLED"));
        assert!(!is_valid_job_transition("CANCELLED", "READY"));
    }
}
