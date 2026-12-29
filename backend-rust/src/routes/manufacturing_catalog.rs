use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, put},
    Json, Router,
};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::{
    auth::{resolve_auth_user, Role},
    dao::{manufacturing::CatalogItemInput, models::MfgCatalogItemRecord},
    error::ApiError,
    state::AppState,
};

const CATALOG_READ_ROLES: &[Role] = &[
    Role::Admin,
    Role::SuperAdmin,
    Role::Manufacturing,
    Role::ReadOnly,
];
const CATALOG_WRITE_ROLES: &[Role] = &[Role::Admin, Role::SuperAdmin, Role::Manufacturing];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManufacturingCatalogItemDto {
    pub id: Option<i64>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub min_order_quantity: Option<i32>,
    pub materials: Option<Vec<String>>,
    pub base_price_min: Option<Decimal>,
    pub base_price_max: Option<Decimal>,
    pub lead_time: Option<String>,
    #[serde(default)]
    pub published: bool,
}

impl From<MfgCatalogItemRecord> for ManufacturingCatalogItemDto {
    fn from(r: MfgCatalogItemRecord) -> Self {
        Self {
            id: Some(r.id),
            name: Some(r.name),
            description: Some(r.description),
            min_order_quantity: Some(r.min_order_quantity),
            materials: Some(r.materials),
            base_price_min: Some(r.base_price_min),
            base_price_max: Some(r.base_price_max),
            lead_time: Some(r.lead_time),
            published: r.published,
        }
    }
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/public/manufacturing-catalog",
            get(get_published_items),
        )
        .route(
            "/api/admin/manufacturing/catalog",
            get(get_admin_items).post(create_item),
        )
        .route(
            "/api/admin/manufacturing/catalog/{id}",
            put(update_item).delete(delete_item),
        )
}

fn validate_catalog_item(req: &ManufacturingCatalogItemDto) -> Result<CatalogItemInput, ApiError> {
    let name = req.name.as_deref().unwrap_or("").trim().to_string();
    let description = req.description.as_deref().unwrap_or("").trim().to_string();
    let lead_time = req.lead_time.as_deref().unwrap_or("").trim().to_string();
    if name.is_empty() || name.len() > 120 {
        return Err(ApiError::BadRequest(
            "name must be 1 to 120 chars".to_string(),
        ));
    }
    if description.is_empty() || description.len() > 2000 {
        return Err(ApiError::BadRequest(
            "description must be 1 to 2000 chars".to_string(),
        ));
    }
    if lead_time.is_empty() || lead_time.len() > 120 {
        return Err(ApiError::BadRequest(
            "leadTime must be 1 to 120 chars".to_string(),
        ));
    }
    let moq = req
        .min_order_quantity
        .filter(|q| (1..=1_000_000).contains(q))
        .ok_or_else(|| {
            ApiError::BadRequest("minOrderQuantity must be between 1 and 1000000".to_string())
        })?;
    let materials: Vec<String> = req
        .materials
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .map(|m| m.trim().to_string())
        .collect();
    if materials.is_empty()
        || materials.len() > 20
        || materials.iter().any(|m| m.is_empty() || m.len() > 120)
    {
        return Err(ApiError::BadRequest(
            "materials must have 1 to 20 non-blank entries (max 120 chars each)".to_string(),
        ));
    }
    let min_price = req
        .base_price_min
        .ok_or_else(|| ApiError::BadRequest("basePriceMin is required".to_string()))?;
    let max_price = req
        .base_price_max
        .ok_or_else(|| ApiError::BadRequest("basePriceMax is required".to_string()))?;
    let floor = Decimal::new(1, 2);
    if min_price < floor || max_price < floor {
        return Err(ApiError::BadRequest(
            "base prices must be at least 0.01".to_string(),
        ));
    }
    if min_price > max_price {
        return Err(ApiError::BadRequest(
            "Minimum base price cannot exceed maximum base price".to_string(),
        ));
    }
    Ok(CatalogItemInput {
        name,
        description,
        min_order_quantity: moq,
        materials,
        base_price_min: min_price,
        base_price_max: max_price,
        lead_time,
        published: req.published,
    })
}

async fn get_published_items(
    State(state): State<AppState>,
) -> Result<Json<Vec<ManufacturingCatalogItemDto>>, ApiError> {
    Ok(Json(
        state
            .dao
            .list_mfg_catalog_items(true)
            .await?
            .into_iter()
            .map(Into::into)
            .collect(),
    ))
}

async fn get_admin_items(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<ManufacturingCatalogItemDto>>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(CATALOG_READ_ROLES)?;
    Ok(Json(
        state
            .dao
            .list_mfg_catalog_items(false)
            .await?
            .into_iter()
            .map(Into::into)
            .collect(),
    ))
}

async fn create_item(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ManufacturingCatalogItemDto>,
) -> Result<(StatusCode, Json<ManufacturingCatalogItemDto>), ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(CATALOG_WRITE_ROLES)?;
    let item = validate_catalog_item(&req)?;
    let created = state.dao.create_mfg_catalog_item(item).await?;
    Ok((StatusCode::CREATED, Json(created.into())))
}

async fn update_item(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<ManufacturingCatalogItemDto>,
) -> Result<Json<ManufacturingCatalogItemDto>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(CATALOG_WRITE_ROLES)?;
    let item = validate_catalog_item(&req)?;
    let updated = state
        .dao
        .update_mfg_catalog_item(id, item)
        .await?
        .ok_or_else(|| ApiError::NotFound("Catalog item not found".to_string()))?;
    Ok(Json(updated.into()))
}

async fn delete_item(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(CATALOG_WRITE_ROLES)?;
    if !state.dao.delete_mfg_catalog_item(id).await? {
        return Err(ApiError::NotFound("Catalog item not found".to_string()));
    }
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_price_range_and_materials() {
        let ok = ManufacturingCatalogItemDto {
            id: None,
            name: Some("Award Plaque".to_string()),
            description: Some("CNC walnut plaque".to_string()),
            min_order_quantity: Some(10),
            materials: Some(vec!["Walnut".to_string()]),
            base_price_min: Some(Decimal::new(25000, 2)),
            base_price_max: Some(Decimal::new(50000, 2)),
            lead_time: Some("7 days".to_string()),
            published: true,
        };
        assert!(validate_catalog_item(&ok).is_ok());

        let mut inverted = ok.clone();
        inverted.base_price_min = Some(Decimal::new(60000, 2));
        assert!(validate_catalog_item(&inverted).is_err());

        let mut no_mats = ok;
        no_mats.materials = Some(vec![]);
        assert!(validate_catalog_item(&no_mats).is_err());
    }
}
