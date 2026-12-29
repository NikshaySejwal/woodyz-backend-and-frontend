use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post, put},
    Json, Router,
};
use chrono::{NaiveDate, NaiveDateTime};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::{PgPool, Row};

use crate::{
    auth::{resolve_auth_user, Role},
    db::{is_sqlx_occ_retryable, retry_occ, DEFAULT_OCC_MAX_ATTEMPTS},
    error::ApiError,
    routes::inventory::is_valid_gst_rate,
    routes::manufacturing_ops::EstimateLineDto,
    sequences::{fiscal_number, fiscal_year_start, ist_today, next_sequence_value},
    state::AppState,
};

const BILLING_READ_ROLES: &[Role] = &[Role::Admin, Role::SuperAdmin, Role::Finance, Role::ReadOnly];
const BILLING_WRITE_ROLES: &[Role] = &[Role::Admin, Role::SuperAdmin, Role::Finance];
const COMPANY_NAME: &str = "Woodyz Manufacturing Private Limited";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BillingLineDto {
    pub description: String,
    pub hsn_sac: Option<String>,
    pub quantity: Decimal,
    pub unit_price: Decimal,
    pub discount_amount: Decimal,
    pub tax_rate_percent: Decimal,
    pub taxable_amount: Option<Decimal>,
    pub cgst_amount: Option<Decimal>,
    pub sgst_amount: Option<Decimal>,
    pub igst_amount: Option<Decimal>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BillingPreviewDto {
    pub tax_mode: String,
    pub lines: Vec<BillingLineDto>,
    pub subtotal: Decimal,
    pub discount_total: Decimal,
    pub cgst: Decimal,
    pub sgst: Decimal,
    pub igst: Decimal,
    pub grand_total: Decimal,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BillingInvoiceRequest {
    pub party_id: Option<i64>,
    pub order_id: Option<i64>,
    pub job_id: Option<i64>,
    pub invoice_date: Option<NaiveDate>,
    pub lines: Option<Vec<BillingLineDto>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EstimateConversionRequest {
    pub party_id: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct BillingStatusRequest {
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BillingPaymentRequest {
    pub payment_date: Option<NaiveDate>,
    pub amount: Option<Decimal>,
    pub method: Option<String>,
    pub reference_no: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpenseRequest {
    pub expense_date: Option<NaiveDate>,
    pub category: Option<String>,
    pub supplier_id: Option<i64>,
    pub amount: Option<Decimal>,
    pub gst_amount: Option<Decimal>,
    pub payment_method: Option<String>,
    pub reference_no: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BillingInvoiceResponseDto {
    pub id: i64,
    pub invoice_number: Option<String>,
    pub doc_type: String,
    pub party_id: Option<i64>,
    pub customer_name: String,
    pub customer_gstin: Option<String>,
    pub customer_state_code: Option<String>,
    pub billing_address: Option<String>,
    pub shipping_address: Option<String>,
    pub order_id: Option<i64>,
    pub job_id: Option<i64>,
    pub invoice_date: NaiveDate,
    pub line_items: Vec<Value>,
    pub subtotal: Decimal,
    pub discount_total: Decimal,
    pub cgst: Decimal,
    pub sgst: Decimal,
    pub igst: Decimal,
    pub total: Decimal,
    pub amount_paid: Decimal,
    pub balance_due: Decimal,
    pub tax_mode: Option<String>,
    pub status: String,
    pub created_at: NaiveDateTime,
    pub company_name: &'static str,
    pub company_gstin: String,
    pub company_state_code: String,
    pub company_billing_address: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BillingPaymentDto {
    pub id: i64,
    pub invoice_id: i64,
    pub party_id: Option<i64>,
    pub payment_date: NaiveDate,
    pub amount: Decimal,
    pub method: String,
    pub reference_no: Option<String>,
    pub notes: Option<String>,
    pub actor_username: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpenseDto {
    pub id: i64,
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

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/admin/billing/summary", get(billing_summary))
        .route(
            "/api/admin/billing/invoices",
            get(list_invoices).post(create_draft),
        )
        .route(
            "/api/admin/billing/invoices/{id}",
            get(get_invoice).put(update_draft),
        )
        .route("/api/admin/billing/preview", post(preview))
        .route(
            "/api/admin/billing/estimates/{id}/convert-to-invoice",
            post(convert_estimate),
        )
        .route(
            "/api/admin/billing/invoices/{id}/issue",
            post(issue_invoice),
        )
        .route(
            "/api/admin/billing/invoices/{id}/status",
            put(update_invoice_status),
        )
        .route(
            "/api/admin/billing/invoices/{id}/payments",
            get(list_invoice_payments).post(record_payment),
        )
        .route("/api/admin/billing/payments", get(list_payments))
        .route(
            "/api/admin/billing/expenses",
            get(list_expenses).post(create_expense),
        )
}

fn round2(val: Decimal) -> Decimal {
    val.round_dp_with_strategy(2, rust_decimal::RoundingStrategy::MidpointAwayFromZero)
}

fn is_valid_payment_method(method: &str) -> bool {
    matches!(
        method,
        "UPI" | "BANK_TRANSFER" | "CASH" | "CARD" | "GATEWAY"
    )
}

fn is_two_digit_state(code: &str) -> bool {
    code.len() == 2 && code.bytes().all(|b| b.is_ascii_digit())
}

fn trim_opt(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
}

fn require_company_gst(state: &AppState) -> Result<(&str, &str, &str), ApiError> {
    let sc = state.config.company_gst_state_code.as_deref().unwrap_or("");
    let gstin = state.config.company_gstin.as_deref().unwrap_or("");
    let addr = state
        .config
        .company_billing_address
        .as_deref()
        .unwrap_or("");
    if !is_two_digit_state(sc) || gstin.trim().is_empty() || addr.trim().is_empty() {
        return Err(ApiError::ServiceUnavailable);
    }
    Ok((sc, gstin, addr))
}

pub fn calculate_billing_preview(
    company_state_code: &str,
    party_state_code: &str,
    requested_lines: &[BillingLineDto],
) -> Result<BillingPreviewDto, ApiError> {
    if !is_two_digit_state(party_state_code) {
        return Err(ApiError::BadRequest(
            "Customer must have a two-digit GST state code".to_string(),
        ));
    }
    if requested_lines.is_empty() {
        return Err(ApiError::BadRequest("lines cannot be empty".to_string()));
    }
    let interstate = company_state_code != party_state_code;
    let tax_mode = if interstate { "IGST" } else { "CGST_SGST" }.to_string();
    let hundred = Decimal::from(100);
    let two = Decimal::from(2);
    let mut subtotal = Decimal::ZERO;
    let mut discount_total = Decimal::ZERO;
    let mut cgst = Decimal::ZERO;
    let mut sgst = Decimal::ZERO;
    let mut igst = Decimal::ZERO;
    let mut lines = Vec::with_capacity(requested_lines.len());

    for raw in requested_lines {
        if raw.description.trim().is_empty()
            || raw.description.len() > 200
            || raw.hsn_sac.as_deref().map(str::len).unwrap_or(0) > 8
            || raw.quantity <= Decimal::ZERO
            || raw.unit_price < Decimal::ZERO
            || raw.discount_amount < Decimal::ZERO
            || !is_valid_gst_rate(raw.tax_rate_percent)
        {
            return Err(ApiError::BadRequest(
                "Invoice line quantity, price, discount, or GST rate is invalid".to_string(),
            ));
        }
        let gross = round2(raw.quantity * raw.unit_price);
        if raw.discount_amount > gross {
            return Err(ApiError::BadRequest(
                "Line discount cannot exceed its gross amount".to_string(),
            ));
        }
        let taxable = round2(gross - raw.discount_amount);
        let tax = round2((taxable * raw.tax_rate_percent) / hundred);
        let line_cgst = if interstate {
            Decimal::ZERO
        } else {
            round2(tax / two)
        };
        let line_sgst = if interstate {
            Decimal::ZERO
        } else {
            round2(tax - line_cgst)
        };
        let line_igst = if interstate { tax } else { Decimal::ZERO };

        let mut line = raw.clone();
        line.taxable_amount = Some(taxable);
        line.cgst_amount = Some(line_cgst);
        line.sgst_amount = Some(line_sgst);
        line.igst_amount = Some(line_igst);
        subtotal += gross;
        discount_total += raw.discount_amount;
        cgst += line_cgst;
        sgst += line_sgst;
        igst += line_igst;
        lines.push(line);
    }

    let grand_total = round2(subtotal - discount_total + cgst + sgst + igst);
    Ok(BillingPreviewDto {
        tax_mode,
        lines,
        subtotal: round2(subtotal),
        discount_total: round2(discount_total),
        cgst: round2(cgst),
        sgst: round2(sgst),
        igst: round2(igst),
        grand_total,
    })
}

fn map_invoice(
    state: &AppState,
    row: &sqlx::postgres::PgRow,
) -> Result<BillingInvoiceResponseDto, ApiError> {
    let raw_lines: String = row.get("line_items_json");
    let line_items: Vec<Value> =
        serde_json::from_str(&raw_lines).map_err(|_| ApiError::Internal)?;
    Ok(BillingInvoiceResponseDto {
        id: row.get("id"),
        invoice_number: row.get("invoice_number"),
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
        line_items,
        subtotal: row.get("subtotal"),
        discount_total: row.get("discount_total"),
        cgst: row.get("cgst"),
        sgst: row.get("sgst"),
        igst: row.get("igst"),
        total: row.get("total"),
        amount_paid: row.get("amount_paid"),
        balance_due: row.get("balance_due"),
        tax_mode: row.get("tax_mode"),
        status: row.get("status"),
        created_at: row.get("created_at"),
        company_name: COMPANY_NAME,
        company_gstin: state.config.company_gstin.clone().unwrap_or_default(),
        company_state_code: state
            .config
            .company_gst_state_code
            .clone()
            .unwrap_or_default(),
        company_billing_address: state
            .config
            .company_billing_address
            .clone()
            .unwrap_or_default(),
    })
}

fn map_payment(row: &sqlx::postgres::PgRow) -> BillingPaymentDto {
    BillingPaymentDto {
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

fn map_expense(row: &sqlx::postgres::PgRow) -> ExpenseDto {
    ExpenseDto {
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

struct CustomerParty {
    id: i64,
    display_name: String,
    gstin: Option<String>,
    state_code: Option<String>,
    billing_address: Option<String>,
    shipping_address: Option<String>,
}

async fn load_customer(pool: &PgPool, party_id: i64) -> Result<CustomerParty, ApiError> {
    let row = sqlx::query(
        "SELECT id, party_type, name, business_name, gstin, state_code, billing_address, shipping_address \
         FROM parties WHERE id = $1",
    )
    .bind(party_id)
    .fetch_optional(pool)
    .await
    .map_err(|_| ApiError::Internal)?
    .ok_or_else(|| ApiError::BadRequest("Customer party not found".to_string()))?;
    let ptype: String = row.get("party_type");
    if ptype != "CUSTOMER" && ptype != "BOTH" {
        return Err(ApiError::BadRequest(
            "Invoice recipient must be a customer party".to_string(),
        ));
    }
    let business_name: Option<String> = row.get("business_name");
    let name: String = row.get("name");
    Ok(CustomerParty {
        id: row.get("id"),
        display_name: trim_opt(business_name.as_deref()).unwrap_or(name),
        gstin: row.get("gstin"),
        state_code: row.get("state_code"),
        billing_address: row.get("billing_address"),
        shipping_address: row.get("shipping_address"),
    })
}

async fn billing_summary(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(BILLING_READ_ROLES)?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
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

    Ok(Json(json!({
        "billed": round2(billed),
        "collected": round2(collected),
        "unpaidInvoices": unpaid,
    })))
}

async fn list_invoices(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<BillingInvoiceResponseDto>>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(BILLING_READ_ROLES)?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let rows = sqlx::query(
        "SELECT id, invoice_number, doc_type, party_id, customer_name, customer_gstin, \
                customer_state_code, billing_address, shipping_address, order_id, job_id, \
                invoice_date, line_items_json, subtotal, discount_total, cgst, sgst, igst, \
                total, amount_paid, balance_due, tax_mode, status, created_at \
         FROM manufacturing_invoices WHERE doc_type = 'INVOICE' ORDER BY created_at DESC, id DESC",
    )
    .fetch_all(&pool)
    .await
    .map_err(|_| ApiError::Internal)?;
    rows.iter()
        .map(|r| map_invoice(&state, r))
        .collect::<Result<Vec<_>, _>>()
        .map(Json)
}

async fn get_invoice(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<Json<BillingInvoiceResponseDto>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(BILLING_READ_ROLES)?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let row = sqlx::query(
        "SELECT id, invoice_number, doc_type, party_id, customer_name, customer_gstin, \
                customer_state_code, billing_address, shipping_address, order_id, job_id, \
                invoice_date, line_items_json, subtotal, discount_total, cgst, sgst, igst, \
                total, amount_paid, balance_due, tax_mode, status, created_at \
         FROM manufacturing_invoices WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(&pool)
    .await
    .map_err(|_| ApiError::Internal)?
    .ok_or_else(|| ApiError::BadRequest("Invoice not found".to_string()))?;
    Ok(Json(map_invoice(&state, &row)?))
}

async fn preview(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<BillingInvoiceRequest>,
) -> Result<Json<BillingPreviewDto>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(BILLING_WRITE_ROLES)?;
    let (company_sc, _, _) = require_company_gst(&state)?;
    let party_id = req
        .party_id
        .ok_or_else(|| ApiError::BadRequest("partyId is required".to_string()))?;
    let lines = req
        .lines
        .ok_or_else(|| ApiError::BadRequest("lines cannot be empty".to_string()))?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let party = load_customer(&pool, party_id).await?;
    Ok(Json(calculate_billing_preview(
        company_sc,
        party.state_code.as_deref().unwrap_or(""),
        &lines,
    )?))
}

async fn create_draft(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<BillingInvoiceRequest>,
) -> Result<(StatusCode, Json<BillingInvoiceResponseDto>), ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(BILLING_WRITE_ROLES)?;
    let (company_sc, _, _) = require_company_gst(&state)?;
    let party_id = req
        .party_id
        .ok_or_else(|| ApiError::BadRequest("partyId is required".to_string()))?;
    let lines = req
        .lines
        .ok_or_else(|| ApiError::BadRequest("lines cannot be empty".to_string()))?;
    let inv_date = req.invoice_date.unwrap_or_else(ist_today);
    let seq_key = format!("INV-{}", fiscal_year_start(inv_date));
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let party = load_customer(&pool, party_id).await?;
    let totals = calculate_billing_preview(
        company_sc,
        party.state_code.as_deref().unwrap_or(""),
        &lines,
    )?;
    let lines_json = serde_json::to_string(&totals.lines).map_err(|_| ApiError::Internal)?;

    let row = retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
        let mut tx = pool.begin().await?;
        let seq = next_sequence_value(&mut tx, &seq_key).await?;
        let inv_num = fiscal_number("INV", inv_date, seq);
        let row = sqlx::query(
            "INSERT INTO manufacturing_invoices \
             (invoice_number, doc_type, party_id, customer_name, customer_gstin, customer_state_code, \
              billing_address, shipping_address, order_id, job_id, invoice_date, tax_mode, \
              line_items_json, subtotal, discount_total, cgst, sgst, igst, total, amount_paid, \
              balance_due, status) \
             VALUES ($1,'INVOICE',$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,0,$18,'DRAFT') \
             RETURNING id, invoice_number, doc_type, party_id, customer_name, customer_gstin, \
                       customer_state_code, billing_address, shipping_address, order_id, job_id, \
                       invoice_date, line_items_json, subtotal, discount_total, cgst, sgst, igst, \
                       total, amount_paid, balance_due, tax_mode, status, created_at",
        )
        .bind(&inv_num)
        .bind(party.id)
        .bind(&party.display_name)
        .bind(party.gstin.as_deref())
        .bind(party.state_code.as_deref())
        .bind(party.billing_address.as_deref())
        .bind(party.shipping_address.as_deref())
        .bind(req.order_id)
        .bind(req.job_id)
        .bind(inv_date)
        .bind(&totals.tax_mode)
        .bind(&lines_json)
        .bind(totals.subtotal)
        .bind(totals.discount_total)
        .bind(totals.cgst)
        .bind(totals.sgst)
        .bind(totals.igst)
        .bind(totals.grand_total)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok::<sqlx::postgres::PgRow, sqlx::Error>(row)
    })
    .await
    .map_err(|_| ApiError::Internal)?;

    Ok((StatusCode::CREATED, Json(map_invoice(&state, &row)?)))
}

async fn update_draft(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<BillingInvoiceRequest>,
) -> Result<Json<BillingInvoiceResponseDto>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(BILLING_WRITE_ROLES)?;
    let (company_sc, _, _) = require_company_gst(&state)?;
    let party_id = req
        .party_id
        .ok_or_else(|| ApiError::BadRequest("partyId is required".to_string()))?;
    let lines = req
        .lines
        .ok_or_else(|| ApiError::BadRequest("lines cannot be empty".to_string()))?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let party = load_customer(&pool, party_id).await?;
    let totals = calculate_billing_preview(
        company_sc,
        party.state_code.as_deref().unwrap_or(""),
        &lines,
    )?;
    let lines_json = serde_json::to_string(&totals.lines).map_err(|_| ApiError::Internal)?;
    let inv_date = req.invoice_date.unwrap_or_else(ist_today);

    let row = retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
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
             RETURNING id, invoice_number, doc_type, party_id, customer_name, customer_gstin, \
                       customer_state_code, billing_address, shipping_address, order_id, job_id, \
                       invoice_date, line_items_json, subtotal, discount_total, cgst, sgst, igst, \
                       total, amount_paid, balance_due, tax_mode, status, created_at",
        )
        .bind(id)
        .bind(party.id)
        .bind(&party.display_name)
        .bind(party.gstin.as_deref())
        .bind(party.state_code.as_deref())
        .bind(party.billing_address.as_deref())
        .bind(party.shipping_address.as_deref())
        .bind(req.order_id)
        .bind(req.job_id)
        .bind(inv_date)
        .bind(&totals.tax_mode)
        .bind(&lines_json)
        .bind(totals.subtotal)
        .bind(totals.discount_total)
        .bind(totals.cgst)
        .bind(totals.sgst)
        .bind(totals.igst)
        .bind(totals.grand_total)
        .bind(round2(totals.grand_total - amount_paid))
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok::<Result<sqlx::postgres::PgRow, ApiError>, sqlx::Error>(Ok(updated))
    })
    .await
    .map_err(|_| ApiError::Internal)??;

    Ok(Json(map_invoice(&state, &row)?))
}

async fn convert_estimate(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(estimate_id): Path<i64>,
    Json(req): Json<EstimateConversionRequest>,
) -> Result<(StatusCode, Json<BillingInvoiceResponseDto>), ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(BILLING_WRITE_ROLES)?;
    let (company_sc, _, _) = require_company_gst(&state)?;
    let party_id = req
        .party_id
        .ok_or_else(|| ApiError::BadRequest("partyId is required".to_string()))?;
    let today = ist_today();
    let seq_key = format!("INV-{}", fiscal_year_start(today));
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let party = load_customer(&pool, party_id).await?;

    let row = retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
        let mut tx = pool.begin().await?;
        let est = sqlx::query(
            "SELECT status, customer_gstin, line_items_json FROM manufacturing_estimates WHERE id = $1",
        )
        .bind(estimate_id)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(est) = est else {
            tx.rollback().await.ok();
            return Ok(Err(ApiError::BadRequest("Estimate not found".to_string())));
        };
        let status: String = est.get("status");
        let has_inv: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM manufacturing_invoices WHERE estimate_id = $1)",
        )
        .bind(estimate_id)
        .fetch_one(&mut *tx)
        .await?;
        if (status != "ACCEPTED" && status != "CONVERTED_TO_JOB") || has_inv {
            tx.rollback().await.ok();
            return Ok(Err(ApiError::BadRequest(
                "Only accepted estimates without an existing invoice can be converted".to_string(),
            )));
        }
        let est_gstin: Option<String> = est.get("customer_gstin");
        if let Some(ref eg) = est_gstin {
            if !eg.trim().is_empty()
                && !party
                    .gstin
                    .as_deref()
                    .map(|pg| pg.eq_ignore_ascii_case(eg))
                    .unwrap_or(false)
            {
                tx.rollback().await.ok();
                return Ok(Err(ApiError::BadRequest(
                    "Selected party GSTIN does not match the estimate".to_string(),
                )));
            }
        }
        let raw_items: String = est.get("line_items_json");
        let est_lines: Vec<EstimateLineDto> =
            serde_json::from_str(&raw_items).map_err(|_| sqlx::Error::Protocol("invalid estimate JSON".into()))?;
        let billing_lines: Vec<BillingLineDto> = est_lines
            .into_iter()
            .map(|l| BillingLineDto {
                description: l.description,
                hsn_sac: l.hsn_sac,
                quantity: l.quantity,
                unit_price: l.rate,
                discount_amount: Decimal::ZERO,
                tax_rate_percent: l.gst_rate,
                taxable_amount: None,
                cgst_amount: None,
                sgst_amount: None,
                igst_amount: None,
            })
            .collect();
        let totals = match calculate_billing_preview(
            company_sc,
            party.state_code.as_deref().unwrap_or(""),
            &billing_lines,
        ) {
            Ok(t) => t,
            Err(e) => {
                tx.rollback().await.ok();
                return Ok(Err(e));
            }
        };
        let lines_json = serde_json::to_string(&totals.lines)
            .map_err(|_| sqlx::Error::Protocol("serialize error".into()))?;
        let job_id: Option<i64> =
            sqlx::query_scalar("SELECT id FROM manufacturing_jobs WHERE estimate_id = $1")
                .bind(estimate_id)
                .fetch_optional(&mut *tx)
                .await?;
        let seq = next_sequence_value(&mut tx, &seq_key).await?;
        let inv_num = fiscal_number("INV", today, seq);
        let inserted = sqlx::query(
            "INSERT INTO manufacturing_invoices \
             (invoice_number, estimate_id, doc_type, party_id, customer_name, customer_gstin, \
              customer_state_code, billing_address, shipping_address, job_id, invoice_date, \
              tax_mode, line_items_json, subtotal, discount_total, cgst, sgst, igst, total, \
              amount_paid, balance_due, status) \
             VALUES ($1,$2,'INVOICE',$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,0,$18,'DRAFT') \
             RETURNING id, invoice_number, doc_type, party_id, customer_name, customer_gstin, \
                       customer_state_code, billing_address, shipping_address, order_id, job_id, \
                       invoice_date, line_items_json, subtotal, discount_total, cgst, sgst, igst, \
                       total, amount_paid, balance_due, tax_mode, status, created_at",
        )
        .bind(&inv_num)
        .bind(estimate_id)
        .bind(party.id)
        .bind(&party.display_name)
        .bind(party.gstin.as_deref())
        .bind(party.state_code.as_deref())
        .bind(party.billing_address.as_deref())
        .bind(party.shipping_address.as_deref())
        .bind(job_id)
        .bind(today)
        .bind(&totals.tax_mode)
        .bind(&lines_json)
        .bind(totals.subtotal)
        .bind(totals.discount_total)
        .bind(totals.cgst)
        .bind(totals.sgst)
        .bind(totals.igst)
        .bind(totals.grand_total)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok::<Result<sqlx::postgres::PgRow, ApiError>, sqlx::Error>(Ok(inserted))
    })
    .await
    .map_err(|_| ApiError::Internal)??;

    Ok((StatusCode::CREATED, Json(map_invoice(&state, &row)?)))
}

async fn issue_invoice(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<Json<BillingInvoiceResponseDto>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(BILLING_WRITE_ROLES)?;
    let _ = require_company_gst(&state)?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;

    let row = retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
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
             RETURNING id, invoice_number, doc_type, party_id, customer_name, customer_gstin, \
                       customer_state_code, billing_address, shipping_address, order_id, job_id, \
                       invoice_date, line_items_json, subtotal, discount_total, cgst, sgst, igst, \
                       total, amount_paid, balance_due, tax_mode, status, created_at",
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
                sqlx::query("UPDATE manufacturing_quote_requests SET status = 'WON' WHERE id = $1")
                    .bind(qid)
                    .execute(&mut *tx)
                    .await?;
            }
        }
        tx.commit().await?;
        Ok::<Result<sqlx::postgres::PgRow, ApiError>, sqlx::Error>(Ok(updated))
    })
    .await
    .map_err(|_| ApiError::Internal)??;

    Ok(Json(map_invoice(&state, &row)?))
}

async fn update_invoice_status(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<BillingStatusRequest>,
) -> Result<Json<BillingInvoiceResponseDto>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(BILLING_WRITE_ROLES)?;
    let next = req
        .status
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase();
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;

    let row = retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
        let mut tx = pool.begin().await?;
        let ex =
            sqlx::query("SELECT status, amount_paid FROM manufacturing_invoices WHERE id = $1")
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
                && matches!(next.as_str(), "CANCELLED" | "CREDIT_NOTE"));
        if !valid || (next == "CANCELLED" && paid > Decimal::ZERO) {
            tx.rollback().await.ok();
            return Ok(Err(ApiError::BadRequest(
                "Invalid invoice status transition".to_string(),
            )));
        }
        let updated = sqlx::query(
            "UPDATE manufacturing_invoices SET status = $2 WHERE id = $1 \
             RETURNING id, invoice_number, doc_type, party_id, customer_name, customer_gstin, \
                       customer_state_code, billing_address, shipping_address, order_id, job_id, \
                       invoice_date, line_items_json, subtotal, discount_total, cgst, sgst, igst, \
                       total, amount_paid, balance_due, tax_mode, status, created_at",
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

    Ok(Json(map_invoice(&state, &row)?))
}

async fn record_payment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(invoice_id): Path<i64>,
    Json(req): Json<BillingPaymentRequest>,
) -> Result<(StatusCode, Json<BillingPaymentDto>), ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(BILLING_WRITE_ROLES)?;
    let payment_date = req
        .payment_date
        .ok_or_else(|| ApiError::BadRequest("paymentDate is required".to_string()))?;
    let amount = req
        .amount
        .filter(|a| *a > Decimal::ZERO)
        .map(round2)
        .ok_or_else(|| ApiError::BadRequest("Payment amount must be positive".to_string()))?;
    let method = req
        .method
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase();
    if !is_valid_payment_method(&method) {
        return Err(ApiError::BadRequest("Invalid payment method".to_string()));
    }
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;

    let payment = retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
        let mut tx = pool.begin().await?;
        let ex = sqlx::query(
            "SELECT status, party_id, total, amount_paid, balance_due \
             FROM manufacturing_invoices WHERE id = $1",
        )
        .bind(invoice_id)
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
                "Payments can only be recorded against issued, unpaid invoices".to_string(),
            )));
        }
        let balance_due: Decimal = ex.get("balance_due");
        if amount > balance_due {
            tx.rollback().await.ok();
            return Ok(Err(ApiError::BadRequest(
                "Payment amount exceeds invoice balance".to_string(),
            )));
        }
        let party_id: Option<i64> = ex.get("party_id");
        let total: Decimal = ex.get("total");
        let old_paid: Decimal = ex.get("amount_paid");
        let new_paid = round2(old_paid + amount);
        let new_balance = round2(total - new_paid);
        let new_status = if new_balance == Decimal::ZERO {
            "PAID"
        } else {
            "PARTIALLY_PAID"
        };

        sqlx::query(
            "UPDATE manufacturing_invoices SET amount_paid = $2, balance_due = $3, status = $4 WHERE id = $1",
        )
        .bind(invoice_id)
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
        .bind(invoice_id)
        .bind(party_id)
        .bind(payment_date)
        .bind(amount)
        .bind(&method)
        .bind(trim_opt(req.reference_no.as_deref()))
        .bind(trim_opt(req.notes.as_deref()))
        .bind(&actor.username)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok::<Result<BillingPaymentDto, ApiError>, sqlx::Error>(Ok(map_payment(&pay_row)))
    })
    .await
    .map_err(|_| ApiError::Internal)??;

    Ok((StatusCode::CREATED, Json(payment)))
}

async fn list_payments(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<BillingPaymentDto>>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(BILLING_READ_ROLES)?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let rows = sqlx::query(
        "SELECT id, invoice_id, party_id, payment_date, amount, method, reference_no, notes, actor_username \
         FROM billing_payments ORDER BY payment_date DESC, id DESC",
    )
    .fetch_all(&pool)
    .await
    .map_err(|_| ApiError::Internal)?;
    Ok(Json(rows.iter().map(map_payment).collect()))
}

async fn list_invoice_payments(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<Json<Vec<BillingPaymentDto>>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(BILLING_READ_ROLES)?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let rows = sqlx::query(
        "SELECT id, invoice_id, party_id, payment_date, amount, method, reference_no, notes, actor_username \
         FROM billing_payments WHERE invoice_id = $1 ORDER BY payment_date DESC, id DESC",
    )
    .bind(id)
    .fetch_all(&pool)
    .await
    .map_err(|_| ApiError::Internal)?;
    Ok(Json(rows.iter().map(map_payment).collect()))
}

async fn list_expenses(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<ExpenseDto>>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(BILLING_READ_ROLES)?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let rows = sqlx::query(
        "SELECT id, expense_date, category, supplier_id, amount, gst_amount, payment_method, \
                reference_no, notes, actor_username \
         FROM business_expenses ORDER BY expense_date DESC, id DESC",
    )
    .fetch_all(&pool)
    .await
    .map_err(|_| ApiError::Internal)?;
    Ok(Json(rows.iter().map(map_expense).collect()))
}

async fn create_expense(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ExpenseRequest>,
) -> Result<(StatusCode, Json<ExpenseDto>), ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(BILLING_WRITE_ROLES)?;
    let expense_date = req
        .expense_date
        .ok_or_else(|| ApiError::BadRequest("expenseDate is required".to_string()))?;
    let category = trim_opt(req.category.as_deref())
        .ok_or_else(|| ApiError::BadRequest("category is required".to_string()))?;
    let amount = req
        .amount
        .filter(|a| *a > Decimal::ZERO)
        .map(round2)
        .ok_or_else(|| ApiError::BadRequest("Expense amount must be positive".to_string()))?;
    let gst_amount = req
        .gst_amount
        .filter(|g| *g >= Decimal::ZERO && *g <= amount)
        .map(round2)
        .ok_or_else(|| ApiError::BadRequest("Expense GST amount is invalid".to_string()))?;
    let method = req
        .payment_method
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase();
    if !is_valid_payment_method(&method) {
        return Err(ApiError::BadRequest("Invalid payment method".to_string()));
    }

    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    if let Some(sid) = req.supplier_id {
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
    .bind(expense_date)
    .bind(&category)
    .bind(req.supplier_id)
    .bind(amount)
    .bind(gst_amount)
    .bind(&method)
    .bind(trim_opt(req.reference_no.as_deref()))
    .bind(trim_opt(req.notes.as_deref()))
    .bind(&actor.username)
    .fetch_one(&pool)
    .await
    .map_err(|_| ApiError::Internal)?;

    Ok((StatusCode::CREATED, Json(map_expense(&row))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_intrastate_and_interstate_invoice_gst() {
        let lines = vec![BillingLineDto {
            description: "Custom Desk".to_string(),
            hsn_sac: Some("9403".to_string()),
            quantity: Decimal::from(2),
            unit_price: Decimal::new(100000, 2), // 1000.00 each -> 2000.00
            discount_amount: Decimal::new(10000, 2), // 100.00 -> taxable 1900.00
            tax_rate_percent: Decimal::from(18), // tax 342.00
            taxable_amount: None,
            cgst_amount: None,
            sgst_amount: None,
            igst_amount: None,
        }];
        let intra = calculate_billing_preview("07", "07", &lines).unwrap();
        assert_eq!(intra.tax_mode, "CGST_SGST");
        assert_eq!(intra.cgst, Decimal::new(17100, 2));
        assert_eq!(intra.sgst, Decimal::new(17100, 2));
        assert_eq!(intra.igst, Decimal::ZERO);
        assert_eq!(intra.grand_total, Decimal::new(224200, 2));

        let inter = calculate_billing_preview("07", "27", &lines).unwrap();
        assert_eq!(inter.tax_mode, "IGST");
        assert_eq!(inter.igst, Decimal::new(34200, 2));
        assert_eq!(inter.grand_total, Decimal::new(224200, 2));
    }

    #[test]
    fn rejects_discount_exceeding_gross_and_bad_state_code() {
        let lines = vec![BillingLineDto {
            description: "Block".to_string(),
            hsn_sac: None,
            quantity: Decimal::ONE,
            unit_price: Decimal::from(50),
            discount_amount: Decimal::from(60),
            tax_rate_percent: Decimal::from(5),
            taxable_amount: None,
            cgst_amount: None,
            sgst_amount: None,
            igst_amount: None,
        }];
        assert!(calculate_billing_preview("07", "07", &lines).is_err());
        assert!(calculate_billing_preview("07", "XX", &lines).is_err());
    }
}
