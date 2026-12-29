use axum::{
    extract::{DefaultBodyLimit, Multipart, Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::Row;

use crate::{
    auth::resolve_auth_user,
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

fn map_public_row(row: &sqlx::postgres::PgRow) -> ProductPublicDto {
    ProductPublicDto {
        id: row.get("id"),
        name: row.get("name"),
        description: row.get("description"),
        price: row.get("price"),
        category: row.get("category"),
        image_url: row.get("image_url"),
        published: row.get("published"),
    }
}

fn map_admin_row(row: &sqlx::postgres::PgRow) -> ProductAdminDto {
    ProductAdminDto {
        id: Some(row.get("id")),
        name: Some(row.get("name")),
        description: row.get("description"),
        price: Some(row.get("price")),
        category: row.get("category"),
        image_url: row.get("image_url"),
        published: Some(row.get("published")),
        stock_quantity: row.get("stock_quantity"),
    }
}

fn normalize_category(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim)
        .filter(|c| !c.is_empty() && !c.eq_ignore_ascii_case("All"))
        .map(ToString::to_string)
}

fn validate_product(req: &ProductAdminDto) -> Result<(String, bool, f64), ApiError> {
    if let Some(stock) = req.stock_quantity {
        if stock < 0 {
            return Err(ApiError::BadRequest(
                "Stock quantity cannot be negative".to_string(),
            ));
        }
    }
    let published = req.published.unwrap_or(true);
    let name = req.name.as_deref().unwrap_or("").trim().to_string();
    let price = req.price.unwrap_or(0.0);
    if published {
        let description_ok = req
            .description
            .as_deref()
            .map(|d| !d.trim().is_empty())
            .unwrap_or(false);
        if name.is_empty() || !description_ok || !price.is_finite() || price <= 0.0 {
            return Err(ApiError::BadRequest(
                "Published products require a name, description, and positive price".to_string(),
            ));
        }
    } else if !price.is_finite() || price < 0.0 {
        return Err(ApiError::BadRequest("Invalid product price".to_string()));
    }
    Ok((name, published, price))
}

async fn list_products(
    State(state): State<AppState>,
    Query(query): Query<ProductListQuery>,
) -> Result<Response, ApiError> {
    let category = normalize_category(query.category.as_deref());
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;

    if let Some(page) = query.page {
        let page_req = PageRequest::validate(page, query.size.unwrap_or(24))?;
        let search_pattern = query
            .q
            .as_deref()
            .map(str::trim)
            .filter(|q| !q.is_empty())
            .map(|q| format!("%{}%", q.to_lowercase()));

        // Parenthesized search predicate prevents leaking unpublished products.
        let total: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM products \
             WHERE published = TRUE \
               AND ($1::text IS NULL OR category = $1) \
               AND ($2::text IS NULL OR LOWER(COALESCE(name, '')) LIKE $2 OR LOWER(COALESCE(description, '')) LIKE $2)",
        )
        .bind(&category)
        .bind(&search_pattern)
        .fetch_one(&pool)
        .await
        .map_err(|_| ApiError::Internal)?;

        let rows = sqlx::query(
            "SELECT id, name, description, price, category, image_url, published FROM products \
             WHERE published = TRUE \
               AND ($1::text IS NULL OR category = $1) \
               AND ($2::text IS NULL OR LOWER(COALESCE(name, '')) LIKE $2 OR LOWER(COALESCE(description, '')) LIKE $2) \
             ORDER BY id ASC LIMIT $3 OFFSET $4",
        )
        .bind(&category)
        .bind(&search_pattern)
        .bind(page_req.size)
        .bind(page_req.offset())
        .fetch_all(&pool)
        .await
        .map_err(|_| ApiError::Internal)?;

        let items: Vec<ProductPublicDto> = rows.iter().map(map_public_row).collect();
        return Ok(Json(ApiPageResponse::new(items, page_req, total)).into_response());
    }

    let rows = sqlx::query(
        "SELECT id, name, description, price, category, image_url, published FROM products \
         WHERE published = TRUE AND ($1::text IS NULL OR category = $1) \
         ORDER BY id ASC LIMIT $2",
    )
    .bind(&category)
    .bind(MAX_PAGE_SIZE)
    .fetch_all(&pool)
    .await
    .map_err(|_| ApiError::Internal)?;

    let items: Vec<ProductPublicDto> = rows.iter().map(map_public_row).collect();
    Ok(Json(items).into_response())
}

async fn list_categories(State(state): State<AppState>) -> Result<Json<Vec<String>>, ApiError> {
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let categories: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT category FROM products \
         WHERE published = TRUE AND category IS NOT NULL AND category <> '' \
         ORDER BY category ASC",
    )
    .fetch_all(&pool)
    .await
    .map_err(|_| ApiError::Internal)?;
    Ok(Json(categories))
}

async fn list_products_admin(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<AdminProductListQuery>,
) -> Result<Response, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_admin()?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;

    if let Some(page) = query.page {
        let page_req = PageRequest::validate(page, query.size.unwrap_or(25))?;
        let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM products")
            .fetch_one(&pool)
            .await
            .map_err(|_| ApiError::Internal)?;
        let rows = sqlx::query(
            "SELECT id, name, description, price, category, image_url, published, stock_quantity \
             FROM products ORDER BY id ASC LIMIT $1 OFFSET $2",
        )
        .bind(page_req.size)
        .bind(page_req.offset())
        .fetch_all(&pool)
        .await
        .map_err(|_| ApiError::Internal)?;
        let items: Vec<ProductAdminDto> = rows.iter().map(map_admin_row).collect();
        return Ok(Json(ApiPageResponse::new(items, page_req, total)).into_response());
    }

    let rows = sqlx::query(
        "SELECT id, name, description, price, category, image_url, published, stock_quantity \
         FROM products ORDER BY id ASC LIMIT $1",
    )
    .bind(MAX_PAGE_SIZE)
    .fetch_all(&pool)
    .await
    .map_err(|_| ApiError::Internal)?;
    let items: Vec<ProductAdminDto> = rows.iter().map(map_admin_row).collect();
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
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let row = sqlx::query(
        "SELECT id, name, description, price, category, image_url, published FROM products \
         WHERE id = $1 AND published = TRUE",
    )
    .bind(id)
    .fetch_optional(&pool)
    .await
    .map_err(|_| ApiError::Internal)?
    .ok_or_else(|| ApiError::NotFound("Product not found".to_string()))?;
    Ok(Json(map_public_row(&row)))
}

async fn create_product(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ProductAdminDto>,
) -> Result<Json<ProductAdminDto>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_admin()?;
    let (name, published, price) = validate_product(&req)?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;

    let row = sqlx::query(
        "INSERT INTO products (name, description, price, category, image_url, published, stock_quantity) \
         VALUES ($1, $2, $3, $4, $5, $6, $7) \
         RETURNING id, name, description, price, category, image_url, published, stock_quantity",
    )
    .bind(&name)
    .bind(req.description.as_deref())
    .bind(price)
    .bind(req.category.as_deref())
    .bind(req.image_url.as_deref())
    .bind(published)
    .bind(req.stock_quantity)
    .fetch_one(&pool)
    .await
    .map_err(|_| ApiError::Internal)?;

    Ok(Json(map_admin_row(&row)))
}

async fn update_product(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<ProductAdminDto>,
) -> Result<Json<ProductAdminDto>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_admin()?;
    let (name, published, price) = validate_product(&req)?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;

    let row = sqlx::query(
        "UPDATE products SET name = $2, description = $3, price = $4, category = $5, \
         image_url = $6, published = $7, stock_quantity = $8 WHERE id = $1 \
         RETURNING id, name, description, price, category, image_url, published, stock_quantity",
    )
    .bind(id)
    .bind(&name)
    .bind(req.description.as_deref())
    .bind(price)
    .bind(req.category.as_deref())
    .bind(req.image_url.as_deref())
    .bind(published)
    .bind(req.stock_quantity)
    .fetch_optional(&pool)
    .await
    .map_err(|_| ApiError::Internal)?
    .ok_or_else(|| ApiError::NotFound("Product not found".to_string()))?;

    Ok(Json(map_admin_row(&row)))
}

async fn delete_product(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_admin()?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    sqlx::query("DELETE FROM products WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .map_err(|_| ApiError::Internal)?;
    Ok(StatusCode::OK)
}

async fn get_product_image(
    State(state): State<AppState>,
    Path(filename): Path<String>,
) -> Result<Response, ApiError> {
    let _ = is_valid_image_filename(&filename)
        .ok_or_else(|| ApiError::NotFound("Image not found".to_string()))?;
    let image_url = format!("/uploads/{filename}");
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM products WHERE image_url = $1)")
            .bind(&image_url)
            .fetch_one(&pool)
            .await
            .map_err(|_| ApiError::Internal)?;
    if !exists {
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
