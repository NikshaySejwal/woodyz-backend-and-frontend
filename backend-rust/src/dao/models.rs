use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use rust_decimal::Decimal;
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IdSentinel {
    pub id: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MfgQuoteRecord {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub phone: String,
    pub company: Option<String>,
    pub product_type: String,
    pub quantity: i32,
    pub required_delivery_date: Option<NaiveDate>,
    pub material_preference: Option<String>,
    pub process_preference: Option<String>,
    pub message: String,
    pub status: String,
    pub created_at: NaiveDateTime,
    pub assigned_owner: Option<String>,
    pub next_follow_up_date: Option<NaiveDate>,
    pub internal_notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MfgPageContentRecord {
    pub draft_json: Option<String>,
    pub published_json: Option<String>,
    pub updated_by: Option<String>,
    pub updated_at: Option<NaiveDateTime>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MfgCatalogItemRecord {
    pub id: i64,
    pub name: String,
    pub description: String,
    pub min_order_quantity: i32,
    pub materials: Vec<String>,
    pub base_price_min: Decimal,
    pub base_price_max: Decimal,
    pub lead_time: String,
    pub published: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MfgEstimateRecord {
    pub id: i64,
    pub estimate_number: Option<String>,
    pub quote_id: i64,
    pub customer_name: String,
    pub customer_gstin: Option<String>,
    pub expiry_date: Option<NaiveDate>,
    pub tax_mode: String,
    pub line_items_json: String,
    pub subtotal: Decimal,
    pub cgst: Decimal,
    pub sgst: Decimal,
    pub igst: Decimal,
    pub total: Decimal,
    pub status: String,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MfgJobRecord {
    pub id: i64,
    pub job_number: Option<String>,
    pub estimate_id: i64,
    pub status: String,
    pub target_delivery_date: Option<NaiveDate>,
    pub actual_delivery_date: Option<NaiveDate>,
    pub material_notes: Option<String>,
    pub estimated_material_cost: Option<Decimal>,
    pub actual_material_cost: Option<Decimal>,
    pub updated_at: NaiveDateTime,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MfgInvoiceRecord {
    pub id: i64,
    pub invoice_number: Option<String>,
    pub estimate_id: Option<i64>,
    pub doc_type: String,
    pub party_id: Option<i64>,
    pub customer_name: String,
    pub customer_gstin: Option<String>,
    pub customer_state_code: Option<String>,
    pub billing_address: Option<String>,
    pub shipping_address: Option<String>,
    pub order_id: Option<i64>,
    pub job_id: Option<i64>,
    pub invoice_date: NaiveDate,
    pub tax_mode: Option<String>,
    pub line_items_json: String,
    pub subtotal: Decimal,
    pub discount_total: Decimal,
    pub cgst: Decimal,
    pub sgst: Decimal,
    pub igst: Decimal,
    pub total: Decimal,
    pub amount_paid: Decimal,
    pub balance_due: Decimal,
    pub status: String,
    pub created_at: NaiveDateTime,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InventoryItemRecord {
    pub id: i64,
    pub sku: String,
    pub name: String,
    pub item_type: String,
    pub category: String,
    pub unit: String,
    pub current_stock: Decimal,
    pub reserved_stock: Decimal,
    pub reorder_level: Decimal,
    pub unit_cost: Decimal,
    pub product_id: Option<i64>,
    pub version: i64,
    pub updated_at: NaiveDateTime,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StockMovementRecord {
    pub id: i64,
    pub inventory_item_id: i64,
    pub movement_type: String,
    pub quantity_delta: Decimal,
    pub reason: String,
    pub reference_type: Option<String>,
    pub reference_id: Option<i64>,
    pub actor_username: String,
    pub created_at: NaiveDateTime,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartyRecord {
    pub id: i64,
    pub party_type: String,
    pub name: String,
    pub business_name: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub normalized_phone: Option<String>,
    pub normalized_email: Option<String>,
    pub gstin: Option<String>,
    pub billing_address: Option<String>,
    pub shipping_address: Option<String>,
    pub state_code: Option<String>,
    pub opening_balance: Decimal,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PoLineRecord {
    pub id: i64,
    pub purchase_order_id: i64,
    pub inventory_item_id: i64,
    pub item_name: String,
    pub quantity: Decimal,
    pub received_quantity: Decimal,
    pub unit_cost: Decimal,
    pub tax_rate_percent: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PurchaseOrderRecord {
    pub id: i64,
    pub po_number: Option<String>,
    pub supplier_id: i64,
    pub status: String,
    pub expected_date: Option<NaiveDate>,
    pub subtotal: Decimal,
    pub tax_total: Decimal,
    pub grand_total: Decimal,
    pub created_at: NaiveDateTime,
    #[serde(default)]
    pub lines: Vec<PoLineRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillingPaymentRecord {
    pub id: i64,
    pub invoice_id: i64,
    pub party_id: Option<i64>,
    pub payment_date: NaiveDate,
    pub amount: Decimal,
    pub method: String,
    pub reference_no: Option<String>,
    pub notes: Option<String>,
    pub actor_username: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExpenseRecord {
    pub id: i64,
    pub expense_date: NaiveDate,
    pub category: String,
    pub supplier_id: Option<i64>,
    pub amount: Decimal,
    pub gst_amount: Decimal,
    pub payment_method: String,
    pub reference_no: Option<String>,
    pub notes: Option<String>,
    pub actor_username: String,
}
