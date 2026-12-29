use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post, put},
    Json, Router,
};
use chrono::{NaiveDate, NaiveDateTime};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::{
    auth::{resolve_auth_user, Role},
    dao::{
        manufacturing::{JobUpdateInput, NewEstimateInput},
        models::{MfgEstimateRecord, MfgInvoiceRecord, MfgJobRecord},
    },
    error::ApiError,
    sequences::ist_today,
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

impl From<MfgJobRecord> for JobDto {
    fn from(r: MfgJobRecord) -> Self {
        Self {
            id: r.id,
            job_number: r.job_number,
            estimate_id: r.estimate_id,
            status: r.status,
            target_delivery_date: r.target_delivery_date,
            actual_delivery_date: r.actual_delivery_date,
            material_notes: r.material_notes,
            estimated_material_cost: r.estimated_material_cost,
            actual_material_cost: r.actual_material_cost,
            updated_at: r.updated_at,
        }
    }
}

fn map_estimate(r: MfgEstimateRecord) -> Result<EstimateResponseDto, ApiError> {
    let line_items = serde_json::from_str(&r.line_items_json).map_err(|_| ApiError::Internal)?;
    Ok(EstimateResponseDto {
        id: r.id,
        estimate_number: r.estimate_number,
        quote_id: r.quote_id,
        customer_name: r.customer_name,
        customer_gstin: r.customer_gstin,
        expiry_date: r.expiry_date,
        tax_mode: r.tax_mode,
        line_items,
        subtotal: r.subtotal,
        cgst: r.cgst,
        sgst: r.sgst,
        igst: r.igst,
        total: r.total,
        status: r.status,
        created_at: r.created_at,
    })
}

fn map_mfg_invoice(r: MfgInvoiceRecord) -> Result<ManufacturingInvoiceDto, ApiError> {
    let line_items = serde_json::from_str(&r.line_items_json).map_err(|_| ApiError::Internal)?;
    Ok(ManufacturingInvoiceDto {
        id: r.id,
        invoice_number: r.invoice_number,
        estimate_id: r.estimate_id,
        customer_name: r.customer_name,
        customer_gstin: r.customer_gstin,
        tax_mode: r.tax_mode,
        line_items,
        subtotal: r.subtotal,
        cgst: r.cgst,
        sgst: r.sgst,
        igst: r.igst,
        total: r.total,
        status: r.status,
        created_at: r.created_at,
    })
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

fn validate_estimate_input(req: EstimateCreateRequest) -> Result<NewEstimateInput, ApiError> {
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
    let line_items_json = serde_json::to_string(&items).map_err(|_| ApiError::Internal)?;
    Ok(NewEstimateInput {
        quote_id,
        customer_name,
        customer_gstin,
        expiry_date: req.expiry_date,
        tax_mode: totals.tax_mode,
        line_items_json,
        subtotal: totals.subtotal,
        cgst: totals.cgst,
        sgst: totals.sgst,
        igst: totals.igst,
        total: totals.total,
    })
}

async fn list_estimates(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<EstimateResponseDto>>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(EST_READ_ROLES)?;
    state
        .dao
        .list_mfg_estimates()
        .await?
        .into_iter()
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
    let input = validate_estimate_input(req)?;
    let est = state.dao.create_mfg_estimate(input).await?;
    Ok((StatusCode::CREATED, Json(map_estimate(est)?)))
}

async fn update_estimate(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<EstimateCreateRequest>,
) -> Result<Json<EstimateResponseDto>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(EST_WRITE_ROLES)?;
    let input = validate_estimate_input(req)?;
    let est = state.dao.update_mfg_estimate(id, input).await?;
    Ok(Json(map_estimate(est)?))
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
    let est = state.dao.update_mfg_estimate_status(id, &next).await?;
    Ok(Json(map_estimate(est)?))
}

async fn convert_to_job(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(estimate_id): Path<i64>,
) -> Result<(StatusCode, Json<JobDto>), ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(EST_WRITE_ROLES)?;
    let job = state.dao.convert_estimate_to_job(estimate_id).await?;
    Ok((StatusCode::CREATED, Json(job.into())))
}

async fn convert_to_invoice(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(estimate_id): Path<i64>,
) -> Result<(StatusCode, Json<ManufacturingInvoiceDto>), ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(INV_WRITE_ROLES)?;
    let inv = state.dao.convert_estimate_to_invoice(estimate_id).await?;
    Ok((StatusCode::CREATED, Json(map_mfg_invoice(inv)?)))
}

async fn list_jobs(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<JobDto>>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(JOB_READ_ROLES)?;
    Ok(Json(
        state
            .dao
            .list_mfg_jobs()
            .await?
            .into_iter()
            .map(Into::into)
            .collect(),
    ))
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
    let actual_delivery_date = update.actual_delivery_date.or_else(|| {
        if next == "DELIVERED" {
            Some(ist_today())
        } else {
            None
        }
    });
    let material_notes = update
        .material_notes
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    let updated = state
        .dao
        .update_mfg_job(
            id,
            JobUpdateInput {
                status: next,
                target_delivery_date: update.target_delivery_date,
                actual_delivery_date,
                material_notes,
                estimated_material_cost: update.estimated_material_cost,
                actual_material_cost: update.actual_material_cost,
            },
            is_valid_job_transition,
        )
        .await?;
    Ok(Json(updated.into()))
}

async fn list_invoices(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<ManufacturingInvoiceDto>>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(INV_READ_ROLES)?;
    state
        .dao
        .list_mfg_invoices(None)
        .await?
        .into_iter()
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
    let inv = state
        .dao
        .get_mfg_invoice(id)
        .await?
        .ok_or_else(|| ApiError::NotFound("Invoice not found".to_string()))?;
    Ok(Json(map_mfg_invoice(inv)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_exact_gst_split_for_odd_paise() {
        let items_18 = vec![EstimateLineDto {
            description: "Plaque".to_string(),
            hsn_sac: Some("4420".to_string()),
            quantity: Decimal::ONE,
            rate: Decimal::new(10005, 2),
            gst_rate: Decimal::from(18),
        }];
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
