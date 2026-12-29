use axum::{response::Html, routing::get, Router};

use crate::state::AppState;

const PRIVACY_POLICY: &str = include_str!("../../static/privacy-policy.html");
const TERMS_AND_CONDITIONS: &str = include_str!("../../static/terms-and-conditions.html");

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/privacy-policy", get(privacy_policy))
        .route("/terms-and-conditions", get(terms_and_conditions))
}

async fn privacy_policy() -> Html<&'static str> {
    Html(PRIVACY_POLICY)
}

async fn terms_and_conditions() -> Html<&'static str> {
    Html(TERMS_AND_CONDITIONS)
}
