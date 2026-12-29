use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
    Json, Router,
};
use chrono::Utc;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use uuid::Uuid;

use crate::{
    auth::resolve_auth_user,
    db::{is_sqlx_occ_retryable, retry_occ, DEFAULT_OCC_MAX_ATTEMPTS},
    error::ApiError,
    state::AppState,
};

const WEBHOOK_TOLERANCE_SECS: i64 = 300;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaymentIntentItem {
    pub product_id: Option<i64>,
    pub quantity: Option<i32>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatePaymentIntentRequest {
    pub items: Option<Vec<PaymentIntentItem>>,
    pub coupon_code: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/payments/create-payment-intent",
            post(create_payment_intent),
        )
        .route("/api/payments/webhook", post(handle_webhook))
}

fn validate_idempotency_key(headers: &HeaderMap) -> Result<Uuid, ApiError> {
    let raw = headers
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| ApiError::BadRequest("Idempotency-Key must be a UUID".to_string()))?;
    let parsed = Uuid::parse_str(raw)
        .map_err(|_| ApiError::BadRequest("Idempotency-Key must be a UUID".to_string()))?;
    if !parsed.hyphenated().to_string().eq_ignore_ascii_case(raw) {
        return Err(ApiError::BadRequest(
            "Idempotency-Key must be a UUID".to_string(),
        ));
    }
    Ok(parsed)
}

/// Validates `Idempotency-Key` BEFORE checking `commerce_enabled` (matching `PaymentControllerTest`).
/// Stripe payment intents remain disabled (`503`) at launch.
async fn create_payment_intent(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreatePaymentIntentRequest>,
) -> Result<Response, ApiError> {
    let _actor = resolve_auth_user(&state, &headers).await?;
    let _request_key = validate_idempotency_key(&headers)?;

    if !state.config.commerce_enabled {
        return Ok((
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "error": "Online ordering is not enabled" })),
        )
            .into_response());
    }

    let items = req
        .items
        .filter(|v| !v.is_empty())
        .ok_or_else(|| ApiError::BadRequest("Items list cannot be empty".to_string()))?;
    for item in items {
        if item.product_id.is_none() || item.quantity.is_none() {
            return Err(ApiError::BadRequest(
                "productId and quantity are required".to_string(),
            ));
        }
        let qty = item.quantity.unwrap_or(0);
        if !(1..=100).contains(&qty) {
            return Err(ApiError::BadRequest("Quantity out of bounds".to_string()));
        }
    }

    Ok((
        StatusCode::SERVICE_UNAVAILABLE,
        Json(json!({ "error": "Card payments are temporarily unavailable" })),
    )
        .into_response())
}

/// Pure RFC 2104 HMAC-SHA256 using `sha2::Sha256` (no extra crate dependency).
fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
    const BLOCK_SIZE: usize = 64;
    let mut k = [0u8; BLOCK_SIZE];
    if key.len() > BLOCK_SIZE {
        let digest = Sha256::digest(key);
        k[..32].copy_from_slice(&digest);
    } else {
        k[..key.len()].copy_from_slice(key);
    }
    let mut ipad = [0x36u8; BLOCK_SIZE];
    let mut opad = [0x5cu8; BLOCK_SIZE];
    for i in 0..BLOCK_SIZE {
        ipad[i] ^= k[i];
        opad[i] ^= k[i];
    }
    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(msg);
    let inner_hash = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_hash);
    outer.finalize().into()
}

/// Verifies Stripe's `Stripe-Signature` header (`t=...,v1=...`) in constant time.
pub fn verify_stripe_signature(payload: &str, sig_header: &str, secret: &str, now_ts: i64) -> bool {
    let mut timestamp: Option<i64> = None;
    let mut v1_sigs: Vec<&str> = Vec::new();
    for part in sig_header.split(',') {
        let Some((k, v)) = part.trim().split_once('=') else {
            continue;
        };
        match k {
            "t" => timestamp = v.parse::<i64>().ok(),
            "v1" => v1_sigs.push(v),
            _ => {}
        }
    }
    let Some(ts) = timestamp else {
        return false;
    };
    if (now_ts - ts).abs() > WEBHOOK_TOLERANCE_SECS || v1_sigs.is_empty() {
        return false;
    }
    let signed_payload = format!("{ts}.{payload}");
    let expected = hex::encode(hmac_sha256(secret.as_bytes(), signed_payload.as_bytes()));
    v1_sigs
        .iter()
        .any(|sig| bool::from(sig.as_bytes().ct_eq(expected.as_bytes())))
}

async fn handle_webhook(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: String,
) -> Result<Response, ApiError> {
    let Some(secret) = state.config.stripe_webhook_secret.as_deref() else {
        return Ok((
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "error": "Stripe webhook is not configured" })),
        )
            .into_response());
    };
    let sig_header = headers
        .get("stripe-signature")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| ApiError::BadRequest("Invalid Stripe webhook".to_string()))?;

    if !verify_stripe_signature(&body, sig_header, secret, Utc::now().timestamp()) {
        return Err(ApiError::BadRequest("Invalid Stripe webhook".to_string()));
    }

    let event: Value = serde_json::from_str(&body)
        .map_err(|_| ApiError::BadRequest("Invalid Stripe webhook".to_string()))?;
    let event_id = event
        .get("id")
        .and_then(Value::as_str)
        .ok_or_else(|| ApiError::BadRequest("Invalid Stripe webhook".to_string()))?
        .to_string();
    let event_type = event
        .get("type")
        .and_then(Value::as_str)
        .ok_or_else(|| ApiError::BadRequest("Invalid Stripe webhook".to_string()))?
        .to_string();
    let payment_intent_id = event
        .pointer("/data/object/id")
        .and_then(Value::as_str)
        .map(ToString::to_string);

    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let recorded = retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
        let mut tx = pool.begin().await?;
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM stripe_webhook_events WHERE stripe_event_id = $1)",
        )
        .bind(&event_id)
        .fetch_one(&mut *tx)
        .await?;
        if exists {
            tx.rollback().await.ok();
            return Ok::<bool, sqlx::Error>(false);
        }

        sqlx::query(
            "INSERT INTO stripe_webhook_events (stripe_event_id, event_type, payment_intent_id) \
             VALUES ($1, $2, $3)",
        )
        .bind(&event_id)
        .bind(&event_type)
        .bind(payment_intent_id.as_deref())
        .execute(&mut *tx)
        .await?;

        if let Some(pi_id) = payment_intent_id.as_deref() {
            let next_state = match event_type.as_str() {
                "payment_intent.succeeded" => Some(("Paid", "Payment confirmed via Stripe webhook")),
                "payment_intent.payment_failed" => {
                    Some(("Payment Failed", "Payment failed via Stripe webhook"))
                }
                _ => None,
            };
            if let Some((status, message)) = next_state {
                let order_id: Option<i64> = sqlx::query_scalar(
                    "UPDATE orders SET status = $2 \
                     WHERE payment_intent_id = $1 AND LOWER(status) = 'pending' \
                     RETURNING id",
                )
                .bind(pi_id)
                .bind(status)
                .fetch_optional(&mut *tx)
                .await?;
                if let Some(oid) = order_id {
                    sqlx::query(
                        "INSERT INTO order_status_history (order_id, status, message) VALUES ($1, $2, $3)",
                    )
                    .bind(oid)
                    .bind(status)
                    .bind(message)
                    .execute(&mut *tx)
                    .await?;
                }
            }
        }
        tx.commit().await?;
        Ok(true)
    })
    .await
    .map_err(|_| ApiError::Internal)?;

    Ok(Json(json!({ "received": true, "duplicate": !recorded })).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn validates_idempotency_key_uuid() {
        let mut h = HeaderMap::new();
        assert!(validate_idempotency_key(&h).is_err());
        h.insert("idempotency-key", HeaderValue::from_static("not-a-uuid"));
        assert!(validate_idempotency_key(&h).is_err());
        let id = Uuid::new_v4().to_string();
        h.insert("idempotency-key", HeaderValue::from_str(&id).unwrap());
        assert!(validate_idempotency_key(&h).is_ok());
    }

    #[test]
    fn verifies_stripe_hmac_signature_and_tolerance() {
        let secret = "whsec_test_secret_value";
        let payload = r#"{"id":"evt_1","type":"payment_intent.succeeded"}"#;
        let ts = 1_700_000_000i64;
        let sig = hex::encode(hmac_sha256(
            secret.as_bytes(),
            format!("{ts}.{payload}").as_bytes(),
        ));
        let header = format!("t={ts},v1={sig}");

        assert!(verify_stripe_signature(payload, &header, secret, ts + 60));
        assert!(!verify_stripe_signature(payload, &header, secret, ts + 301));
        assert!(!verify_stripe_signature(
            payload,
            &format!("t={ts},v1=deadbeef"),
            secret,
            ts
        ));
        assert!(!verify_stripe_signature("tampered", &header, secret, ts));
    }
}
