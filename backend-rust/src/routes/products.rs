use axum::{
    extract::{DefaultBodyLimit, Multipart, Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    auth::resolve_auth_user,
    dao::models::ProductRecord,
    error::ApiError,
    pagination::{ApiPageResponse, PageRequest, MAX_PAGE_SIZE},
    state::AppState,
    storage::{is_valid_image_filename, MAX_IMAGE_BYTES},
};

const MAX_MULTIPART_BODY_BYTES: usize = MAX_IMAGE_BYTES + (1024 * 1024);
const PRESIGNED_IMAGE_TTL_SECS: u64 = 3600;

/// Public product view omitting `stockQuantity` (matches `@JsonIgnore` on `Product.java`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductPublicDto {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    pub price: f64,
    pub category: Option<String>,
    pub image_url: Option<String>,
    pub published: bool,
}

impl From<ProductRecord> for ProductPublicDto {
    fn from(p: ProductRecord) -> Self {
        Self {
            id: p.id,
            name: p.name,
            description: p.description,
            price: p.price,
            category: p.category,
            image_url: p.image_url,
            published: p.published,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductAdminDto {
    pub id: Option<i64>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub price: Option<f64>,
    pub category: Option<String>,
    pub image_url: Option<String>,
    pub published: Option<bool>,
    pub stock_quantity: Option<i32>,
}

impl From<ProductRecord> for ProductAdminDto {
    fn from(p: ProductRecord) -> Self {
        Self {
            id: Some(p.id),
            name: Some(p.name),
            description: p.description,
            price: Some(p.price),
            category: p.category,
            image_url: p.image_url,
            published: Some(p.published),
            stock_quantity: p.stock_quantity,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct ProductListQuery {
    pub category: Option<String>,
    pub q: Option<String>,
    pub page: Option<i64>,
    pub size: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct AdminProductListQuery {
    pub page: Option<i64>,
    pub size: Option<i64>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/products", get(list_products))
        .route("/api/products/", post(create_product))
        .route("/api/products/categories", get(list_categories))
        .route("/api/products/admin", get(list_products_admin))
        .route(
            "/api/products/images",
            post(upload_image).layer(DefaultBodyLimit::max(MAX_MULTIPART_BODY_BYTES)),
        )
        .route(
            "/api/products/{id}",
            get(get_product_by_id)
                .put(update_product)
                .delete(delete_product),
        )
        .route("/uploads/{filename}", get(get_product_image))
}

fn normalize_category(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim)
        .filter(|c| !c.is_empty() && !c.eq_ignore_ascii_case("All"))
        .map(ToString::to_string)
}

fn validate_product(req: &ProductAdminDto) -> Result<ProductRecord, ApiError> {
    if req.stock_quantity.is_some_and(|s| s < 0) {
        return Err(ApiError::BadRequest(
            "Stock quantity cannot be negative".to_string(),
        ));
    }
    let published = req.published.unwrap_or(true);
    let name = req.name.as_deref().unwrap_or("").trim().to_string();
    let price = req.price.unwrap_or(0.0);
    if published {
        let description_ok = req
            .description
            .as_deref()
            .is_some_and(|d| !d.trim().is_empty());
        if name.is_empty() || !description_ok || !price.is_finite() || price <= 0.0 {
            return Err(ApiError::BadRequest(
                "Published products require a name, description, and positive price".to_string(),
            ));
        }
    } else if !price.is_finite() || price < 0.0 {
        return Err(ApiError::BadRequest("Invalid product price".to_string()));
    }
    Ok(ProductRecord {
        id: 0,
        name,
        description: req.description.clone(),
        price,
        category: req.category.clone(),
        image_url: req.image_url.clone(),
        published,
        stock_quantity: req.stock_quantity,
    })
}

async fn list_products(
    State(state): State<AppState>,
    Query(query): Query<ProductListQuery>,
) -> Result<Response, ApiError> {
    let category = normalize_category(query.category.as_deref());
    if let Some(page) = query.page {
        let page_req = PageRequest::validate(page, query.size.unwrap_or(24))?;
        let (rows, total) = state
            .dao
            .list_products(
                true,
                category.as_deref(),
                query.q.as_deref(),
                page_req.offset(),
                page_req.size,
            )
            .await?;
        let items: Vec<ProductPublicDto> = rows.into_iter().map(Into::into).collect();
        return Ok(Json(ApiPageResponse::new(items, page_req, total)).into_response());
    }

    let (rows, _) = state
        .dao
        .list_products(true, category.as_deref(), None, 0, MAX_PAGE_SIZE)
        .await?;
    let items: Vec<ProductPublicDto> = rows.into_iter().map(Into::into).collect();
    Ok(Json(items).into_response())
}

async fn list_categories(State(state): State<AppState>) -> Result<Json<Vec<String>>, ApiError> {
    Ok(Json(state.dao.list_product_categories().await?))
}

async fn list_products_admin(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<AdminProductListQuery>,
) -> Result<Response, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_admin()?;
    if let Some(page) = query.page {
        let page_req = PageRequest::validate(page, query.size.unwrap_or(25))?;
        let (rows, total) = state
            .dao
            .list_products(false, None, None, page_req.offset(), page_req.size)
            .await?;
        let items: Vec<ProductAdminDto> = rows.into_iter().map(Into::into).collect();
        return Ok(Json(ApiPageResponse::new(items, page_req, total)).into_response());
    }
    let (rows, _) = state
        .dao
        .list_products(false, None, None, 0, MAX_PAGE_SIZE)
        .await?;
    let items: Vec<ProductAdminDto> = rows.into_iter().map(Into::into).collect();
    Ok(Json(items).into_response())
}

async fn upload_image(
    State(state): State<AppState>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Result<Json<serde_json::Value>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_admin()?;
    let mut file_bytes: Option<Vec<u8>> = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| ApiError::BadRequest("Invalid multipart upload".to_string()))?
    {
        if field.name() == Some("file") {
            let data = field
                .bytes()
                .await
                .map_err(|_| ApiError::BadRequest("Unable to read uploaded file".to_string()))?;
            file_bytes = Some(data.to_vec());
            break;
        }
    }
    let bytes =
        file_bytes.ok_or_else(|| ApiError::BadRequest("Image file is required".to_string()))?;
    let image_url = state.storage.put_image(&bytes).await?;
    Ok(Json(json!({ "imageUrl": image_url })))
}

async fn get_product_by_id(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<ProductPublicDto>, ApiError> {
    let product = state
        .dao
        .get_product_by_id(id, true)
        .await?
        .ok_or_else(|| ApiError::NotFound("Product not found".to_string()))?;
    Ok(Json(product.into()))
}

async fn create_product(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ProductAdminDto>,
) -> Result<Json<ProductAdminDto>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_admin()?;
    let record = validate_product(&req)?;
    let created = state.dao.create_product(record).await?;
    Ok(Json(created.into()))
}

async fn update_product(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<ProductAdminDto>,
) -> Result<Json<ProductAdminDto>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_admin()?;
    let mut record = validate_product(&req)?;
    record.id = id;
    let updated = state
        .dao
        .update_product(record)
        .await?
        .ok_or_else(|| ApiError::NotFound("Product not found".to_string()))?;
    Ok(Json(updated.into()))
}

async fn delete_product(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_admin()?;
    state.dao.delete_product(id).await?;
    Ok(StatusCode::OK)
}

async fn get_product_image(
    State(state): State<AppState>,
    Path(filename): Path<String>,
) -> Result<Response, ApiError> {
    let _ = is_valid_image_filename(&filename)
        .ok_or_else(|| ApiError::NotFound("Image not found".to_string()))?;
    if !state.dao.product_image_exists(&filename).await? {
        return Err(ApiError::NotFound("Image not found".to_string()));
    }
    let presigned = state
        .storage
        .presign_get_url(&filename, PRESIGNED_IMAGE_TTL_SECS)
        .await?;
    let location = HeaderValue::from_str(&presigned).map_err(|_| ApiError::Internal)?;
    Ok((
        StatusCode::FOUND,
        [
            (header::LOCATION, location),
            (header::CACHE_CONTROL, HeaderValue::from_static("no-cache")),
        ],
    )
        .into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_dto_omits_stock_quantity() {
        let dto = ProductPublicDto {
            id: 1,
            name: "Block Set".to_string(),
            description: Some("Hardwood".to_string()),
            price: 499.0,
            category: Some("Blocks".to_string()),
            image_url: None,
            published: true,
        };
        let val = serde_json::to_value(dto).unwrap();
        assert!(val.get("stockQuantity").is_none());
        assert!(val.get("stock_quantity").is_none());
    }

    #[test]
    fn validates_product_rules() {
        let valid = ProductAdminDto {
            id: None,
            name: Some("Cube".to_string()),
            description: Some("Solid teak".to_string()),
            price: Some(120.0),
            category: Some("Blocks".to_string()),
            image_url: None,
            published: Some(true),
            stock_quantity: Some(0),
        };
        assert!(validate_product(&valid).is_ok());

        let mut neg_stock = valid.clone();
        neg_stock.stock_quantity = Some(-1);
        assert!(validate_product(&neg_stock).is_err());

        let mut bad_price = valid.clone();
        bad_price.price = Some(0.0);
        assert!(validate_product(&bad_price).is_err());

        let mut draft = valid;
        draft.published = Some(false);
        draft.description = None;
        draft.price = Some(0.0);
        assert!(validate_product(&draft).is_ok());
    }

    #[test]
    fn normalizes_category_filter() {
        assert_eq!(normalize_category(None), None);
        assert_eq!(normalize_category(Some("   ")), None);
        assert_eq!(normalize_category(Some("all")), None);
        assert_eq!(
            normalize_category(Some(" Blocks ")).as_deref(),
            Some("Blocks")
        );
    }
}
