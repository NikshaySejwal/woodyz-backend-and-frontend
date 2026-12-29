use std::collections::HashMap;

use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, put},
    Json, Router,
};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Row};

use crate::{
    auth::{resolve_auth_user, Role},
    db::{is_sqlx_occ_retryable, retry_occ, DEFAULT_OCC_MAX_ATTEMPTS},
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

struct ValidatedCatalogItem {
    name: String,
    description: String,
    min_order_quantity: i32,
    materials: Vec<String>,
    base_price_min: Decimal,
    base_price_max: Decimal,
    lead_time: String,
    published: bool,
}

fn validate_catalog_item(
    req: &ManufacturingCatalogItemDto,
) -> Result<ValidatedCatalogItem, ApiError> {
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
    Ok(ValidatedCatalogItem {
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

async fn load_items(
    pool: &PgPool,
    published_only: bool,
) -> Result<Vec<ManufacturingCatalogItemDto>, ApiError> {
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
            ManufacturingCatalogItemDto {
                id: Some(id),
                name: Some(row.get("name")),
                description: Some(row.get("description")),
                min_order_quantity: Some(row.get("minimum_order_quantity")),
                materials: Some(materials_by_id.remove(&id).unwrap_or_default()),
                base_price_min: Some(row.get("base_price_min")),
                base_price_max: Some(row.get("base_price_max")),
                lead_time: Some(row.get("lead_time")),
                published: row.get("published"),
            }
        })
        .collect())
}

async fn get_published_items(
    State(state): State<AppState>,
) -> Result<Json<Vec<ManufacturingCatalogItemDto>>, ApiError> {
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    Ok(Json(load_items(&pool, true).await?))
}

async fn get_admin_items(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<ManufacturingCatalogItemDto>>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(CATALOG_READ_ROLES)?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    Ok(Json(load_items(&pool, false).await?))
}

async fn create_item(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ManufacturingCatalogItemDto>,
) -> Result<(StatusCode, Json<ManufacturingCatalogItemDto>), ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(CATALOG_WRITE_ROLES)?;
    let item = validate_catalog_item(&req)?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;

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

    Ok((
        StatusCode::CREATED,
        Json(ManufacturingCatalogItemDto {
            id: Some(id),
            name: Some(item.name),
            description: Some(item.description),
            min_order_quantity: Some(item.min_order_quantity),
            materials: Some(item.materials),
            base_price_min: Some(item.base_price_min),
            base_price_max: Some(item.base_price_max),
            lead_time: Some(item.lead_time),
            published: item.published,
        }),
    ))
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
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;

    let found = retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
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

        sqlx::query("DELETE FROM manufacturing_catalog_materials WHERE catalog_item_id = $1")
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
        return Err(ApiError::NotFound("Catalog item not found".to_string()));
    }
    Ok(Json(ManufacturingCatalogItemDto {
        id: Some(id),
        name: Some(item.name),
        description: Some(item.description),
        min_order_quantity: Some(item.min_order_quantity),
        materials: Some(item.materials),
        base_price_min: Some(item.base_price_min),
        base_price_max: Some(item.base_price_max),
        lead_time: Some(item.lead_time),
        published: item.published,
    }))
}

async fn delete_item(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(CATALOG_WRITE_ROLES)?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;

    let deleted = retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
        let mut tx = pool.begin().await?;
        sqlx::query("DELETE FROM manufacturing_catalog_materials WHERE catalog_item_id = $1")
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
    .map_err(|_| ApiError::Internal)?;

    if !deleted {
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
