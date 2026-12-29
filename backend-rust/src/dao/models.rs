use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserRecord {
    pub id: i64,
    pub username: String,
    pub email: String,
    pub password: String,
    pub role: String,
    pub address: Option<String>,
    pub phone: Option<String>,
    pub email_verified: bool,
    pub blacklisted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmailPointer {
    pub user_id: i64,
    pub username: String,
    pub email: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResetTokenRecord {
    pub id: Uuid,
    pub token_hash: String,
    pub expires_at: DateTime<Utc>,
    pub used: bool,
    pub user_id: i64,
    pub username: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEventRecord {
    pub id: i64,
    pub actor_user_id: i64,
    pub action: String,
    pub resource_type: String,
    pub resource_id: Option<i64>,
    pub status_code: i32,
    pub created_at_epoch: i64,
}
