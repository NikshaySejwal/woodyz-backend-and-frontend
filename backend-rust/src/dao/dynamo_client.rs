use std::collections::HashMap;
use std::sync::Arc;

use aws_sdk_dynamodb::{
    types::{AttributeValue, Delete, KeysAndAttributes, Put, ReturnValue, TransactWriteItem},
    Client,
};
use chrono::Utc;
use serde::{de::DeserializeOwned, Serialize};
use thiserror::Error;
use tokio::sync::OnceCell;

pub const GSI1_NAME: &str = "GSI1";
pub const ATTR_PK: &str = "PK";
pub const ATTR_SK: &str = "SK";
pub const ATTR_GSI1PK: &str = "GSI1PK";
pub const ATTR_GSI1SK: &str = "GSI1SK";
pub const ATTR_DATA: &str = "data";
pub const ATTR_TTL: &str = "ttl_epoch";

#[derive(Debug, Error)]
pub enum DynamoError {
    #[error("DYNAMODB_TABLE is not configured")]
    Unavailable,
    #[error("serialization error: {0}")]
    Serde(String),
    #[error("dynamodb error: {0}")]
    Sdk(String),
}

pub fn pad_id(id: i64) -> String {
    format!("{:010}", id.max(0))
}

#[derive(Clone)]
pub struct DynamoClient {
    inner: Option<Arc<DynamoInner>>,
}

struct DynamoInner {
    table: String,
    client: OnceCell<Client>,
}

impl DynamoClient {
    pub fn from_env() -> Result<Self, DynamoError> {
        let table = std::env::var("DYNAMODB_TABLE")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .ok_or(DynamoError::Unavailable)?;
        Ok(Self::new(table))
    }

    pub fn new(table: String) -> Self {
        Self {
            inner: Some(Arc::new(DynamoInner {
                table,
                client: OnceCell::new(),
            })),
        }
    }

    /// Unconfigured handle for unit tests (fails closed with `DynamoError::Unavailable`).
    pub fn disabled() -> Self {
        Self { inner: None }
    }

    pub fn table_name(&self) -> Result<&str, DynamoError> {
        self.inner
            .as_ref()
            .map(|i| i.table.as_str())
            .ok_or(DynamoError::Unavailable)
    }

    pub async fn client(&self) -> Result<(&str, &Client), DynamoError> {
        let inner = self.inner.as_ref().ok_or(DynamoError::Unavailable)?;
        let client = inner
            .client
            .get_or_init(|| async {
                let aws_cfg = aws_config::load_from_env().await;
                Client::new(&aws_cfg)
            })
            .await;
        Ok((inner.table.as_str(), client))
    }

    pub async fn ping(&self) -> bool {
        let Ok((table, client)) = self.client().await else {
            return false;
        };
        client
            .describe_table()
            .table_name(table)
            .send()
            .await
            .is_ok()
    }

    /// Atomically increments and returns the next 1-based integer ID for `counter_name`.
    pub async fn next_id(&self, counter_name: &str) -> Result<i64, DynamoError> {
        self.add_counter(&format!("SEQ#{counter_name}"), 1).await
    }

    pub async fn add_counter(&self, pk: &str, delta: i64) -> Result<i64, DynamoError> {
        let (table, client) = self.client().await?;
        let out = client
            .update_item()
            .table_name(table)
            .key(ATTR_PK, s(pk))
            .key(ATTR_SK, s("META"))
            .update_expression("ADD counter_val :inc")
            .expression_attribute_values(":inc", n(delta))
            .return_values(ReturnValue::UpdatedNew)
            .send()
            .await
            .map_err(|e| DynamoError::Sdk(e.to_string()))?;

        let raw = out
            .attributes()
            .and_then(|m| m.get("counter_val"))
            .and_then(|v| v.as_n().ok())
            .ok_or_else(|| DynamoError::Sdk("missing counter_val".to_string()))?;
        raw.parse::<i64>()
            .map_err(|e| DynamoError::Sdk(e.to_string()))
    }

    pub async fn read_counter(&self, pk: &str) -> Result<i64, DynamoError> {
        let (table, client) = self.client().await?;
        let out = client
            .get_item()
            .table_name(table)
            .key(ATTR_PK, s(pk))
            .key(ATTR_SK, s("META"))
            .send()
            .await
            .map_err(|e| DynamoError::Sdk(e.to_string()))?;
        Ok(out
            .item()
            .and_then(|m| m.get("counter_val"))
            .and_then(|v| v.as_n().ok())
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(0))
    }

    pub async fn get_json<T: DeserializeOwned>(
        &self,
        pk: &str,
        sk: &str,
    ) -> Result<Option<T>, DynamoError> {
        Ok(self.get_json_raw(pk, sk).await?.map(|(v, _)| v))
    }

    pub async fn get_json_raw<T: DeserializeOwned>(
        &self,
        pk: &str,
        sk: &str,
    ) -> Result<Option<(T, String)>, DynamoError> {
        let (table, client) = self.client().await?;
        let out = client
            .get_item()
            .table_name(table)
            .key(ATTR_PK, s(pk))
            .key(ATTR_SK, s(sk))
            .send()
            .await
            .map_err(|e| DynamoError::Sdk(e.to_string()))?;
        match out.item() {
            Some(item) => {
                let raw = item
                    .get(ATTR_DATA)
                    .and_then(|v| v.as_s().ok())
                    .ok_or_else(|| DynamoError::Serde("missing data attribute".to_string()))?
                    .to_string();
                let val =
                    serde_json::from_str(&raw).map_err(|e| DynamoError::Serde(e.to_string()))?;
                Ok(Some((val, raw)))
            }
            None => Ok(None),
        }
    }

    pub async fn exists(&self, pk: &str, sk: &str) -> Result<bool, DynamoError> {
        let (table, client) = self.client().await?;
        let out = client
            .get_item()
            .table_name(table)
            .key(ATTR_PK, s(pk))
            .key(ATTR_SK, s(sk))
            .projection_expression(ATTR_PK)
            .send()
            .await
            .map_err(|e| DynamoError::Sdk(e.to_string()))?;
        Ok(out.item().is_some())
    }

    pub async fn put_json<T: Serialize>(
        &self,
        pk: &str,
        sk: &str,
        gsi1: Option<(&str, &str)>,
        ttl_epoch: Option<i64>,
        value: &T,
    ) -> Result<(), DynamoError> {
        let (table, client) = self.client().await?;
        let item = encode_item(pk, sk, gsi1, ttl_epoch, value)?;
        client
            .put_item()
            .table_name(table)
            .set_item(Some(item))
            .send()
            .await
            .map_err(|e| DynamoError::Sdk(e.to_string()))?;
        Ok(())
    }

    pub async fn put_json_if_absent<T: Serialize>(
        &self,
        pk: &str,
        sk: &str,
        gsi1: Option<(&str, &str)>,
        ttl_epoch: Option<i64>,
        value: &T,
    ) -> Result<bool, DynamoError> {
        let (table, client) = self.client().await?;
        let item = encode_item(pk, sk, gsi1, ttl_epoch, value)?;
        match client
            .put_item()
            .table_name(table)
            .set_item(Some(item))
            .condition_expression("attribute_not_exists(PK)")
            .send()
            .await
        {
            Ok(_) => Ok(true),
            Err(err) => {
                if err
                    .as_service_error()
                    .is_some_and(|svc| svc.is_conditional_check_failed_exception())
                {
                    return Ok(false);
                }
                Err(DynamoError::Sdk(err.to_string()))
            }
        }
    }

    pub async fn delete_item(&self, pk: &str, sk: &str) -> Result<(), DynamoError> {
        let (table, client) = self.client().await?;
        client
            .delete_item()
            .table_name(table)
            .key(ATTR_PK, s(pk))
            .key(ATTR_SK, s(sk))
            .send()
            .await
            .map_err(|e| DynamoError::Sdk(e.to_string()))?;
        Ok(())
    }

    pub async fn query_pk_json<T: DeserializeOwned>(
        &self,
        pk: &str,
        sk_prefix: Option<&str>,
        scan_forward: bool,
        limit: Option<i32>,
    ) -> Result<Vec<T>, DynamoError> {
        self.query_index_json(None, ATTR_PK, ATTR_SK, pk, sk_prefix, scan_forward, limit)
            .await
    }

    pub async fn query_gsi1_json<T: DeserializeOwned>(
        &self,
        gsi1pk: &str,
        sk_prefix: Option<&str>,
        scan_forward: bool,
        limit: Option<i32>,
    ) -> Result<Vec<T>, DynamoError> {
        self.query_index_json(
            Some(GSI1_NAME),
            ATTR_GSI1PK,
            ATTR_GSI1SK,
            gsi1pk,
            sk_prefix,
            scan_forward,
            limit,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    async fn query_index_json<T: DeserializeOwned>(
        &self,
        index_name: Option<&str>,
        pk_attr: &str,
        sk_attr: &str,
        pk_val: &str,
        sk_prefix: Option<&str>,
        scan_forward: bool,
        limit: Option<i32>,
    ) -> Result<Vec<T>, DynamoError> {
        let (table, client) = self.client().await?;
        let mut results = Vec::new();
        let mut last_key = None;

        loop {
            let mut req = client
                .query()
                .table_name(table)
                .scan_index_forward(scan_forward);
            if let Some(idx) = index_name {
                req = req.index_name(idx);
            }
            if let Some(prefix) = sk_prefix {
                req = req
                    .key_condition_expression(format!(
                        "{pk_attr} = :pk AND begins_with({sk_attr}, :prefix)"
                    ))
                    .expression_attribute_values(":pk", s(pk_val))
                    .expression_attribute_values(":prefix", s(prefix));
            } else {
                req = req
                    .key_condition_expression(format!("{pk_attr} = :pk"))
                    .expression_attribute_values(":pk", s(pk_val));
            }
            if let Some(max) = limit {
                let rem = max - results.len() as i32;
                if rem <= 0 {
                    break;
                }
                req = req.limit(rem);
            }
            if let Some(key) = last_key.take() {
                req = req.set_exclusive_start_key(Some(key));
            }

            let out = req
                .send()
                .await
                .map_err(|e| DynamoError::Sdk(e.to_string()))?;
            for item in out.items() {
                results.push(decode_item(item)?);
            }
            if limit.is_some_and(|m| results.len() as i32 >= m) {
                break;
            }
            last_key = out.last_evaluated_key().cloned();
            if last_key.is_none() {
                break;
            }
        }
        Ok(results)
    }

    pub async fn query_pk_sks(
        &self,
        pk: &str,
        scan_forward: bool,
        limit: Option<i32>,
    ) -> Result<Vec<String>, DynamoError> {
        let (table, client) = self.client().await?;
        let mut sks = Vec::new();
        let mut last_key = None;
        loop {
            let mut req = client
                .query()
                .table_name(table)
                .key_condition_expression("PK = :pk")
                .expression_attribute_values(":pk", s(pk))
                .projection_expression(ATTR_SK)
                .scan_index_forward(scan_forward);
            if let Some(max) = limit {
                let rem = max - sks.len() as i32;
                if rem <= 0 {
                    break;
                }
                req = req.limit(rem);
            }
            if let Some(key) = last_key.take() {
                req = req.set_exclusive_start_key(Some(key));
            }
            let out = req
                .send()
                .await
                .map_err(|e| DynamoError::Sdk(e.to_string()))?;
            for item in out.items() {
                if let Some(sk) = item.get(ATTR_SK).and_then(|v| v.as_s().ok()) {
                    sks.push(sk.to_string());
                }
            }
            if limit.is_some_and(|m| sks.len() as i32 >= m) {
                break;
            }
            last_key = out.last_evaluated_key().cloned();
            if last_key.is_none() {
                break;
            }
        }
        Ok(sks)
    }

    pub async fn batch_get_json<T: DeserializeOwned>(
        &self,
        keys: &[(String, String)],
    ) -> Result<Vec<T>, DynamoError> {
        if keys.is_empty() {
            return Ok(Vec::new());
        }
        let (table, client) = self.client().await?;
        let mut results = Vec::with_capacity(keys.len());
        for chunk in keys.chunks(100) {
            let mut req_keys = Vec::with_capacity(chunk.len());
            for (pk, sk) in chunk {
                let mut m = HashMap::new();
                m.insert(ATTR_PK.to_string(), s(pk));
                m.insert(ATTR_SK.to_string(), s(sk));
                req_keys.push(m);
            }
            let ka = KeysAndAttributes::builder()
                .set_keys(Some(req_keys))
                .build()
                .map_err(|e| DynamoError::Sdk(e.to_string()))?;
            let out = client
                .batch_get_item()
                .request_items(table, ka)
                .send()
                .await
                .map_err(|e| DynamoError::Sdk(e.to_string()))?;
            if let Some(items) = out.responses().and_then(|r| r.get(table)) {
                for item in items {
                    results.push(decode_item(item)?);
                }
            }
        }
        Ok(results)
    }

    pub async fn transact_write(&self, items: Vec<TransactWriteItem>) -> Result<bool, DynamoError> {
        let (_, client) = self.client().await?;
        match client
            .transact_write_items()
            .set_transact_items(Some(items))
            .send()
            .await
        {
            Ok(_) => Ok(true),
            Err(err) => {
                if err
                    .as_service_error()
                    .is_some_and(|svc| svc.is_transaction_canceled_exception())
                {
                    return Ok(false);
                }
                Err(DynamoError::Sdk(err.to_string()))
            }
        }
    }

    pub fn tx_put_json<T: Serialize>(
        &self,
        pk: &str,
        sk: &str,
        gsi1: Option<(&str, &str)>,
        ttl_epoch: Option<i64>,
        value: &T,
        if_absent: bool,
    ) -> Result<TransactWriteItem, DynamoError> {
        let table = self.table_name()?;
        let item = encode_item(pk, sk, gsi1, ttl_epoch, value)?;
        let mut builder = Put::builder().table_name(table).set_item(Some(item));
        if if_absent {
            builder = builder.condition_expression("attribute_not_exists(PK)");
        }
        let put = builder
            .build()
            .map_err(|e| DynamoError::Sdk(e.to_string()))?;
        Ok(TransactWriteItem::builder().put(put).build())
    }

    pub fn tx_put_json_cas<T: Serialize>(
        &self,
        pk: &str,
        sk: &str,
        gsi1: Option<(&str, &str)>,
        ttl_epoch: Option<i64>,
        value: &T,
        expected_raw: &str,
    ) -> Result<TransactWriteItem, DynamoError> {
        let table = self.table_name()?;
        let item = encode_item(pk, sk, gsi1, ttl_epoch, value)?;
        let put = Put::builder()
            .table_name(table)
            .set_item(Some(item))
            .condition_expression("#d = :prev")
            .expression_attribute_names("#d", ATTR_DATA)
            .expression_attribute_values(":prev", s(expected_raw))
            .build()
            .map_err(|e| DynamoError::Sdk(e.to_string()))?;
        Ok(TransactWriteItem::builder().put(put).build())
    }

    pub fn tx_delete(&self, pk: &str, sk: &str) -> Result<TransactWriteItem, DynamoError> {
        let table = self.table_name()?;
        let del = Delete::builder()
            .table_name(table)
            .key(ATTR_PK, s(pk))
            .key(ATTR_SK, s(sk))
            .build()
            .map_err(|e| DynamoError::Sdk(e.to_string()))?;
        Ok(TransactWriteItem::builder().delete(del).build())
    }

    /// Fixed-window rate limiter using TTL (`ttl_epoch`) for zero-cost automatic expiry.
    pub async fn increment_rate_limit(
        &self,
        bucket_key: &str,
        window_seconds: i64,
    ) -> Result<i64, DynamoError> {
        let (table, client) = self.client().await?;
        let now = Utc::now().timestamp();
        let window_bucket = now / window_seconds.max(1);
        let pk = format!("RATE#{bucket_key}#{window_bucket}");
        let expires_at = (window_bucket + 2) * window_seconds.max(1);

        let out = client
            .update_item()
            .table_name(table)
            .key(ATTR_PK, s(pk))
            .key(ATTR_SK, s("META"))
            .update_expression("ADD request_count :inc SET ttl_epoch = :ttl")
            .expression_attribute_values(":inc", n(1))
            .expression_attribute_values(":ttl", n(expires_at))
            .return_values(ReturnValue::UpdatedNew)
            .send()
            .await
            .map_err(|e| DynamoError::Sdk(e.to_string()))?;

        let raw = out
            .attributes()
            .and_then(|m| m.get("request_count"))
            .and_then(|v| v.as_n().ok())
            .ok_or_else(|| DynamoError::Sdk("missing request_count".to_string()))?;
        raw.parse::<i64>()
            .map_err(|e| DynamoError::Sdk(e.to_string()))
    }
}

pub fn encode_item<T: Serialize>(
    pk: &str,
    sk: &str,
    gsi1: Option<(&str, &str)>,
    ttl_epoch: Option<i64>,
    value: &T,
) -> Result<HashMap<String, AttributeValue>, DynamoError> {
    let json = serde_json::to_string(value).map_err(|e| DynamoError::Serde(e.to_string()))?;
    let mut item = HashMap::new();
    item.insert(ATTR_PK.to_string(), s(pk));
    item.insert(ATTR_SK.to_string(), s(sk));
    item.insert(ATTR_DATA.to_string(), s(json));
    if let Some((gpk, gsk)) = gsi1 {
        item.insert(ATTR_GSI1PK.to_string(), s(gpk));
        item.insert(ATTR_GSI1SK.to_string(), s(gsk));
    }
    if let Some(ttl) = ttl_epoch {
        item.insert(ATTR_TTL.to_string(), n(ttl));
    }
    Ok(item)
}

pub fn decode_item<T: DeserializeOwned>(
    item: &HashMap<String, AttributeValue>,
) -> Result<T, DynamoError> {
    let raw = item
        .get(ATTR_DATA)
        .and_then(|v| v.as_s().ok())
        .ok_or_else(|| DynamoError::Serde("missing data attribute".to_string()))?;
    serde_json::from_str(raw).map_err(|e| DynamoError::Serde(e.to_string()))
}

pub fn s(val: impl Into<String>) -> AttributeValue {
    AttributeValue::S(val.into())
}

pub fn n(val: i64) -> AttributeValue {
    AttributeValue::N(val.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Sample {
        id: i64,
        name: String,
    }

    #[test]
    fn roundtrips_json_item_and_pads_ids() {
        let sample = Sample {
            id: 42,
            name: "Walnut".to_string(),
        };
        let item = encode_item(
            "PRODUCT#0000000042",
            "META",
            Some(("PRODUCTS", "1#0000000042")),
            Some(1_900_000_000),
            &sample,
        )
        .unwrap();
        let decoded: Sample = decode_item(&item).unwrap();
        assert_eq!(decoded, sample);
        assert_eq!(pad_id(42), "0000000042");
    }
}
