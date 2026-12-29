use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductRecord {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    pub price: f64,
    pub category: Option<String>,
    pub image_url: Option<String>,
    pub published: bool,
    pub stock_quantity: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReviewRecord {
    pub id: i64,
    pub product_id: i64,
    pub user_id: i64,
    pub username: Option<String>,
    pub rating: i32,
    pub comment: Option<String>,
    pub created_at: NaiveDateTime,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CouponRecord {
    pub id: i64,
    pub code: String,
    pub discount_percent: f64,
    pub active: bool,
    pub expires_at: Option<NaiveDateTime>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderRecord {
    pub id: i64,
    pub user_id: Option<i64>,
    pub total_amount: f64,
    pub status: String,
    pub customer_email: Option<String>,
    pub coupon_code: Option<String>,
    pub payment_intent_id: Option<String>,
    pub delivery_address: Option<String>,
    pub estimated_delivery_date: Option<NaiveDate>,
    pub expected_delivery_time: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderHistoryRecord {
    pub id: i64,
    pub order_id: i64,
    pub status: String,
    pub message: Option<String>,
    pub updated_at: NaiveDateTime,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SupportTicketRecord {
    pub id: i64,
    pub user_id: Option<i64>,
    pub username: Option<String>,
    pub subject: Option<String>,
    pub message: Option<String>,
    pub status: String,
    pub created_at: NaiveDateTime,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyticsSummaryRecord {
    pub total_orders: i64,
    pub total_products: i64,
    pub total_reviews: i64,
    pub total_revenue: f64,
}
