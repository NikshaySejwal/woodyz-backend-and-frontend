use axum::{
    extract::{Path, State},
    http::HeaderMap,
    routing::{get, post},
    Json, Router,
};
use chrono::{NaiveDateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::{auth::resolve_auth_user, dao::models::ReviewRecord, error::ApiError, state::AppState};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewDto {
    pub id: i64,
    pub product_id: i64,
    pub user_id: i64,
    pub username: Option<String>,
    pub rating: i32,
    pub comment: Option<String>,
    pub created_at: NaiveDateTime,
}

impl From<ReviewRecord> for ReviewDto {
    fn from(r: ReviewRecord) -> Self {
        Self {
            id: r.id,
            product_id: r.product_id,
            user_id: r.user_id,
            username: r.username,
            rating: r.rating,
            comment: r.comment,
            created_at: r.created_at,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewSummaryDto {
    pub reviews: Vec<ReviewDto>,
    pub average_rating: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateReviewRequest {
    pub product_id: Option<i64>,
    pub rating: Option<i32>,
    pub comment: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/reviews", post(create_review))
        .route("/api/reviews/", post(create_review))
        .route("/api/reviews/product/{product_id}", get(get_by_product))
        .route(
            "/api/reviews/product/{product_id}/summary",
            get(get_product_summary),
        )
        .route("/api/reviews/user", get(get_by_user))
}

fn compute_average_rating(reviews: &[ReviewDto]) -> f64 {
    if reviews.is_empty() {
        0.0
    } else {
        let sum: i64 = reviews.iter().map(|r| i64::from(r.rating)).sum();
        sum as f64 / reviews.len() as f64
    }
}

async fn get_by_product(
    State(state): State<AppState>,
    Path(product_id): Path<i64>,
) -> Result<Json<Vec<ReviewDto>>, ApiError> {
    let rows = state.dao.list_reviews_by_product(product_id).await?;
    Ok(Json(rows.into_iter().map(Into::into).collect()))
}

async fn get_product_summary(
    State(state): State<AppState>,
    Path(product_id): Path<i64>,
) -> Result<Json<ReviewSummaryDto>, ApiError> {
    let reviews: Vec<ReviewDto> = state
        .dao
        .list_reviews_by_product(product_id)
        .await?
        .into_iter()
        .map(Into::into)
        .collect();
    let average_rating = compute_average_rating(&reviews);
    Ok(Json(ReviewSummaryDto {
        reviews,
        average_rating,
    }))
}

async fn get_by_user(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<ReviewDto>>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    let rows = state.dao.list_reviews_by_user(actor.id).await?;
    Ok(Json(rows.into_iter().map(Into::into).collect()))
}

async fn create_review(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateReviewRequest>,
) -> Result<Json<ReviewDto>, ApiError> {
    let actor = resolve_auth_user(&state, &headers).await?;
    let product_id = req
        .product_id
        .ok_or_else(|| ApiError::BadRequest("productId is required".to_string()))?;
    let rating = req
        .rating
        .filter(|r| (1..=5).contains(r))
        .ok_or_else(|| ApiError::BadRequest("rating must be between 1 and 5".to_string()))?;

    let saved = state
        .dao
        .create_review(ReviewRecord {
            id: 0,
            product_id,
            user_id: actor.id,
            username: Some(actor.username),
            rating,
            comment: req.comment,
            created_at: Utc::now().naive_utc(),
        })
        .await?;
    Ok(Json(saved.into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    #[test]
    fn computes_average_rating_for_empty_and_populated_lists() {
        assert_eq!(compute_average_rating(&[]), 0.0);
        let ts = NaiveDate::from_ymd_opt(2026, 1, 1)
            .unwrap()
            .and_hms_opt(0, 0, 0)
            .unwrap();
        let reviews = vec![
            ReviewDto {
                id: 1,
                product_id: 10,
                user_id: 1,
                username: Some("a".to_string()),
                rating: 4,
                comment: None,
                created_at: ts,
            },
            ReviewDto {
                id: 2,
                product_id: 10,
                user_id: 2,
                username: Some("b".to_string()),
                rating: 5,
                comment: None,
                created_at: ts,
            },
        ];
        assert!((compute_average_rating(&reviews) - 4.5).abs() < f64::EPSILON);
    }
}
