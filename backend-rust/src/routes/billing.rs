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

use crate::{
    auth::{resolve_auth_user, Role},
    dao::{
        erp::{BillingDraftInput, BillingPaymentInput, ExpenseInput},
        models::{BillingPaymentRecord, ExpenseRecord, MfgInvoiceRecord},
    },
    error::ApiError,
    routes::inventory::is_valid_gst_rate,
    routes::manufacturing_ops::EstimateLineDto,
    sequences::ist_today,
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

impl From<BillingPaymentRecord> for BillingPaymentDto {
    fn from(r: BillingPaymentRecord) -> Self {
        Self {
            id: r.id,
            invoice_id: r.invoice_id,
            party_id: r.party_id,
            payment_date: r.payment_date,
            amount: r.amount,
            method: r.method,
            reference_no: r.reference_no,
            notes: r.notes,
            actor_username: r.actor_username,
        }
    }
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

impl From<ExpenseRecord> for ExpenseDto {
    fn from(r: ExpenseRecord) -> Self {
        Self {
            id: r.id,
            expense_date: r.expense_date,
            category: r.category,
            supplier_id: r.supplier_id,
            amount: r.amount,
            gst_amount: r.gst_amount,
            payment_method: r.payment_method,
            reference_no: r.reference_no,
            notes: r.notes,
            actor_username: r.actor_username,
        }
    }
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
    r: MfgInvoiceRecord,
) -> Result<BillingInvoiceResponseDto, ApiError> {
    let line_items: Vec<Value> =
        serde_json::from_str(&r.line_items_json).map_err(|_| ApiError::Internal)?;
    Ok(BillingInvoiceResponseDto {
        id: r.id,
        invoice_number: r.invoice_number,
        doc_type: r.doc_type,
        party_id: r.party_id,
        customer_name: r.customer_name,
        customer_gstin: r.customer_gstin,
        customer_state_code: r.customer_state_code,
        billing_address: r.billing_address,
        shipping_address: r.shipping_address,
        order_id: r.order_id,
        job_id: r.job_id,
        invoice_date: r.invoice_date,
        line_items,
        subtotal: r.subtotal,
        discount_total: r.discount_total,
        cgst: r.cgst,
        sgst: r.sgst,
        igst: r.igst,
        total: r.total,
        amount_paid: r.amount_paid,
        balance_due: r.balance_due,
        tax_mode: r.tax_mode,
        status: r.status,
        created_at: r.created_at,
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

struct CustomerParty {
    id: i64,
    display_name: String,
    gstin: Option<String>,
    state_code: Option<String>,
    billing_address: Option<String>,
    shipping_address: Option<String>,
}

async fn load_customer(state: &AppState, party_id: i64) -> Result<CustomerParty, ApiError> {
    let p = state
        .dao
        .get_party(party_id)
        .await?
        .ok_or_else(|| ApiError::BadRequest("Customer party not found".to_string()))?;
    if p.party_type != "CUSTOMER" && p.party_type != "BOTH" {
        return Err(ApiError::BadRequest(
            "Invoice recipient must be a customer party".to_string(),
        ));
    }
    Ok(CustomerParty {
        id: p.id,
        display_name: trim_opt(p.business_name.as_deref()).unwrap_or(p.name),
        gstin: p.gstin,
        state_code: p.state_code,
        billing_address: p.billing_address,
        shipping_address: p.shipping_address,
    })
}

fn build_draft_input(
    party: CustomerParty,
    totals: BillingPreviewDto,
    invoice_date: NaiveDate,
    estimate_id: Option<i64>,
    order_id: Option<i64>,
    job_id: Option<i64>,
) -> Result<BillingDraftInput, ApiError> {
    let line_items_json = serde_json::to_string(&totals.lines).map_err(|_| ApiError::Internal)?;
    Ok(BillingDraftInput {
        estimate_id,
        party_id: party.id,
        customer_name: party.display_name,
        customer_gstin: party.gstin,
        customer_state_code: party.state_code,
        billing_address: party.billing_address,
        shipping_address: party.shipping_address,
        order_id,
        job_id,
        invoice_date,
        tax_mode: totals.tax_mode,
        line_items_json,
        subtotal: totals.subtotal,
        discount_total: totals.discount_total,
        cgst: totals.cgst,
        sgst: totals.sgst,
        igst: totals.igst,
        grand_total: totals.grand_total,
    })
}

async fn billing_summary(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(BILLING_READ_ROLES)?;
    let s = state.dao.billing_summary().await?;
    Ok(Json(json!({
        "billed": s.billed,
        "collected": s.collected,
        "unpaidInvoices": s.unpaid_invoices,
    })))
}

async fn list_invoices(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<BillingInvoiceResponseDto>>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(BILLING_READ_ROLES)?;
    state
        .dao
        .list_mfg_invoices(Some("INVOICE"))
        .await?
        .into_iter()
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
    let inv = state
        .dao
        .get_mfg_invoice(id)
        .await?
        .ok_or_else(|| ApiError::BadRequest("Invoice not found".to_string()))?;
    Ok(Json(map_invoice(&state, inv)?))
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
    let party = load_customer(&state, party_id).await?;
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
    let party = load_customer(&state, party_id).await?;
    let totals = calculate_billing_preview(
        company_sc,
        party.state_code.as_deref().unwrap_or(""),
        &lines,
    )?;
    let input = build_draft_input(party, totals, inv_date, None, req.order_id, req.job_id)?;
    let inv = state.dao.create_billing_draft(input).await?;
    Ok((StatusCode::CREATED, Json(map_invoice(&state, inv)?)))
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
    let party = load_customer(&state, party_id).await?;
    let totals = calculate_billing_preview(
        company_sc,
        party.state_code.as_deref().unwrap_or(""),
        &lines,
    )?;
    let inv_date = req.invoice_date.unwrap_or_else(ist_today);
    let input = build_draft_input(party, totals, inv_date, None, req.order_id, req.job_id)?;
    let inv = state.dao.update_billing_draft(id, input).await?;
    Ok(Json(map_invoice(&state, inv)?))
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
    let party = load_customer(&state, party_id).await?;
    let (est, has_inv, job_id) = state.dao.get_estimate_for_conversion(estimate_id).await?;
    if (est.status != "ACCEPTED" && est.status != "CONVERTED_TO_JOB") || has_inv {
        return Err(ApiError::BadRequest(
            "Only accepted estimates without an existing invoice can be converted".to_string(),
        ));
    }
    if let Some(ref eg) = est.customer_gstin {
        if !eg.trim().is_empty()
            && !party
                .gstin
                .as_deref()
                .map(|pg| pg.eq_ignore_ascii_case(eg))
                .unwrap_or(false)
        {
            return Err(ApiError::BadRequest(
                "Selected party GSTIN does not match the estimate".to_string(),
            ));
        }
    }
    let est_lines: Vec<EstimateLineDto> =
        serde_json::from_str(&est.line_items_json).map_err(|_| ApiError::Internal)?;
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
    let totals = calculate_billing_preview(
        company_sc,
        party.state_code.as_deref().unwrap_or(""),
        &billing_lines,
    )?;
    let input = build_draft_input(party, totals, ist_today(), Some(estimate_id), None, job_id)?;
    let inv = state.dao.create_billing_draft(input).await?;
    Ok((StatusCode::CREATED, Json(map_invoice(&state, inv)?)))
}

async fn issue_invoice(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<Json<BillingInvoiceResponseDto>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(BILLING_WRITE_ROLES)?;
    let _ = require_company_gst(&state)?;
    let inv = state.dao.issue_billing_invoice(id).await?;
    Ok(Json(map_invoice(&state, inv)?))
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
    let inv = state.dao.update_billing_invoice_status(id, &next).await?;
    Ok(Json(map_invoice(&state, inv)?))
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
    let pay = state
        .dao
        .record_billing_payment(BillingPaymentInput {
            invoice_id,
            payment_date,
            amount,
            method,
            reference_no: trim_opt(req.reference_no.as_deref()),
            notes: trim_opt(req.notes.as_deref()),
            actor_username: actor.username,
        })
        .await?;
    Ok((StatusCode::CREATED, Json(pay.into())))
}

async fn list_payments(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<BillingPaymentDto>>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(BILLING_READ_ROLES)?;
    Ok(Json(
        state
            .dao
            .list_billing_payments(None)
            .await?
            .into_iter()
            .map(Into::into)
            .collect(),
    ))
}

async fn list_invoice_payments(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<Json<Vec<BillingPaymentDto>>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(BILLING_READ_ROLES)?;
    Ok(Json(
        state
            .dao
            .list_billing_payments(Some(id))
            .await?
            .into_iter()
            .map(Into::into)
            .collect(),
    ))
}

async fn list_expenses(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<ExpenseDto>>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(BILLING_READ_ROLES)?;
    Ok(Json(
        state
            .dao
            .list_expenses()
            .await?
            .into_iter()
            .map(Into::into)
            .collect(),
    ))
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
    let exp = state
        .dao
        .create_expense(ExpenseInput {
            expense_date,
            category,
            supplier_id: req.supplier_id,
            amount,
            gst_amount,
            payment_method: method,
            reference_no: trim_opt(req.reference_no.as_deref()),
            notes: trim_opt(req.notes.as_deref()),
            actor_username: actor.username,
        })
        .await?;
    Ok((StatusCode::CREATED, Json(exp.into())))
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
            unit_price: Decimal::new(100000, 2),
            discount_amount: Decimal::new(10000, 2),
            tax_rate_percent: Decimal::from(18),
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
