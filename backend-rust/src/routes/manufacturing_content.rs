use axum::{extract::State, http::HeaderMap, routing::get, Json, Router};
use chrono::{NaiveDateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::Row;

use crate::{
    auth::{resolve_auth_user, Role},
    error::ApiError,
    state::AppState,
};

const CONTENT_READ_ROLES: &[Role] = &[
    Role::Admin,
    Role::SuperAdmin,
    Role::Manufacturing,
    Role::ReadOnly,
];
const CONTENT_WRITE_ROLES: &[Role] = &[Role::Admin, Role::SuperAdmin, Role::Manufacturing];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManufacturingFaqDto {
    pub question: String,
    pub answer: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManufacturingPageContentDto {
    pub headline: String,
    pub intro: String,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub gallery: Vec<String>,
    #[serde(default)]
    pub faqs: Vec<ManufacturingFaqDto>,
    pub contact_cta: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManufacturingPageContentAdminDto {
    pub content: ManufacturingPageContentDto,
    pub published: bool,
    pub updated_by: Option<String>,
    pub updated_at: Option<NaiveDateTime>,
}

#[derive(Debug, Deserialize)]
pub struct ManufacturingPageContentUpdateDto {
    pub content: ManufacturingPageContentDto,
    #[serde(default)]
    pub publish: bool,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/public/manufacturing-content", get(get_public_content))
        .route(
            "/api/admin/manufacturing-content",
            get(get_admin_content).put(update_content),
        )
}

fn default_content() -> ManufacturingPageContentDto {
    ManufacturingPageContentDto {
        headline: "Made to spec. Built to deliver.".to_string(),
        intro: "From a first prototype to a production run, we turn your drawings and ideas into precise, branded products.".to_string(),
        capabilities: vec![
            "CNC routing".to_string(),
            "Laser cutting & engraving".to_string(),
            "MDF & acrylic fabrication".to_string(),
            "UV printing & branding".to_string(),
        ],
        categories: vec![
            "Awards & plaques".to_string(),
            "Signage".to_string(),
            "Corporate gifts".to_string(),
            "Custom fabrication".to_string(),
        ],
        gallery: vec![],
        faqs: vec![ManufacturingFaqDto {
            question: "How do I request a quote?".to_string(),
            answer: "Share your product, quantity, finish, and timing using the quote form."
                .to_string(),
        }],
        contact_cta: Some("Tell us what you need".to_string()),
    }
}

fn validate_list(
    items: &[String],
    max_items: usize,
    max_len: usize,
    field: &str,
) -> Result<(), ApiError> {
    if items.len() > max_items {
        return Err(ApiError::BadRequest(format!(
            "{field} exceeds {max_items} items"
        )));
    }
    if items
        .iter()
        .any(|s| s.trim().is_empty() || s.len() > max_len)
    {
        return Err(ApiError::BadRequest(format!(
            "{field} entries must be 1 to {max_len} characters"
        )));
    }
    Ok(())
}

fn validate_content(content: &ManufacturingPageContentDto) -> Result<(), ApiError> {
    if content.headline.trim().is_empty() || content.headline.len() > 200 {
        return Err(ApiError::BadRequest(
            "headline must be 1 to 200 characters".to_string(),
        ));
    }
    if content.intro.trim().is_empty() || content.intro.len() > 3000 {
        return Err(ApiError::BadRequest(
            "intro must be 1 to 3000 characters".to_string(),
        ));
    }
    validate_list(&content.capabilities, 30, 160, "capabilities")?;
    validate_list(&content.categories, 30, 160, "categories")?;
    validate_list(&content.gallery, 20, 500, "gallery")?;
    if content.faqs.len() > 20 {
        return Err(ApiError::BadRequest("faqs exceeds 20 items".to_string()));
    }
    if content.faqs.iter().any(|f| {
        f.question.trim().is_empty()
            || f.question.len() > 300
            || f.answer.trim().is_empty()
            || f.answer.len() > 2000
    }) {
        return Err(ApiError::BadRequest(
            "faq question (max 300) and answer (max 2000) are required".to_string(),
        ));
    }
    if content.contact_cta.as_deref().map(str::len).unwrap_or(0) > 200 {
        return Err(ApiError::BadRequest(
            "contactCta exceeds 200 characters".to_string(),
        ));
    }
    Ok(())
}

async fn get_public_content(
    State(state): State<AppState>,
) -> Result<Json<ManufacturingPageContentDto>, ApiError> {
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let published_json: Option<Option<String>> =
        sqlx::query_scalar("SELECT published_json FROM manufacturing_page_content WHERE id = 1")
            .fetch_optional(&pool)
            .await
            .map_err(|_| ApiError::Internal)?;
    match published_json.flatten() {
        Some(raw) => serde_json::from_str(&raw)
            .map(Json)
            .map_err(|_| ApiError::Internal),
        None => Ok(Json(default_content())),
    }
}

async fn get_admin_content(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<ManufacturingPageContentAdminDto>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(CONTENT_READ_ROLES)?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let row = sqlx::query(
        "SELECT draft_json, published_json, updated_by, updated_at \
         FROM manufacturing_page_content WHERE id = 1",
    )
    .fetch_optional(&pool)
    .await
    .map_err(|_| ApiError::Internal)?;

    match row {
        Some(r) => {
            let draft_raw: Option<String> = r.get("draft_json");
            let published_raw: Option<String> = r.get("published_json");
            let content = match draft_raw {
                Some(raw) => serde_json::from_str(&raw).map_err(|_| ApiError::Internal)?,
                None => default_content(),
            };
            Ok(Json(ManufacturingPageContentAdminDto {
                content,
                published: published_raw.is_some(),
                updated_by: r.get("updated_by"),
                updated_at: r.get("updated_at"),
            }))
        }
        None => Ok(Json(ManufacturingPageContentAdminDto {
            content: default_content(),
            published: false,
            updated_by: None,
            updated_at: None,
        })),
    }
}

async fn update_content(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(update): Json<ManufacturingPageContentUpdateDto>,
) -> Result<Json<ManufacturingPageContentAdminDto>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    actor.require_any(CONTENT_WRITE_ROLES)?;
    validate_content(&update.content)?;
    let content_json = serde_json::to_string(&update.content).map_err(|_| ApiError::Internal)?;
    let now = Utc::now().naive_utc();
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;

    let row = sqlx::query(
        "INSERT INTO manufacturing_page_content (id, draft_json, published_json, updated_by, updated_at) \
         VALUES (1, $1, CASE WHEN $2 THEN $1 ELSE NULL END, $3, $4) \
         ON CONFLICT (id) DO UPDATE SET \
           draft_json = EXCLUDED.draft_json, \
           published_json = CASE WHEN $2 THEN EXCLUDED.draft_json ELSE manufacturing_page_content.published_json END, \
           updated_by = EXCLUDED.updated_by, \
           updated_at = EXCLUDED.updated_at \
         RETURNING published_json, updated_by, updated_at",
    )
    .bind(&content_json)
    .bind(update.publish)
    .bind(&actor.username)
    .bind(now)
    .fetch_one(&pool)
    .await
    .map_err(|_| ApiError::Internal)?;

    let published_raw: Option<String> = row.get("published_json");
    Ok(Json(ManufacturingPageContentAdminDto {
        content: update.content,
        published: published_raw.is_some(),
        updated_by: row.get("updated_by"),
        updated_at: row.get("updated_at"),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_content_passes_validation() {
        let mut c = default_content();
        assert!(validate_content(&c).is_ok());
        c.headline = "   ".to_string();
        assert!(validate_content(&c).is_err());
    }
}
