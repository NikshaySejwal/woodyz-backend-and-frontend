use std::collections::BTreeSet;

use chrono::{NaiveDate, Utc};
use sqlx::Row;

use crate::{
    dao::{
        dynamo_client::pad_id,
        map_dynamo_err,
        models::{
            AnalyticsSummaryRecord, CouponRecord, OrderHistoryRecord, OrderRecord, ProductRecord,
            ReviewRecord, SupportTicketRecord,
        },
        Dao,
    },
    db::{is_sqlx_occ_retryable, retry_occ, DEFAULT_OCC_MAX_ATTEMPTS},
    error::ApiError,
};

fn map_pg_product(row: &sqlx::postgres::PgRow) -> ProductRecord {
    ProductRecord {
        id: row.get("id"),
        name: row.get("name"),
        description: row.get("description"),
        price: row.get("price"),
        category: row.get("category"),
        image_url: row.get("image_url"),
        published: row.get("published"),
        stock_quantity: row.get("stock_quantity"),
    }
}

fn map_pg_review(row: &sqlx::postgres::PgRow) -> ReviewRecord {
    ReviewRecord {
        id: row.get("id"),
        product_id: row.get("product_id"),
        user_id: row.get("user_id"),
        username: row.get("username"),
        rating: row.get("rating"),
        comment: row.get("comment"),
        created_at: row.get("created_at"),
    }
}

fn map_pg_coupon(row: &sqlx::postgres::PgRow) -> CouponRecord {
    CouponRecord {
        id: row.get("id"),
        code: row.get("code"),
        discount_percent: row.get("discount_percent"),
        active: row.get("active"),
        expires_at: row.get("expires_at"),
    }
}

fn map_pg_order(row: &sqlx::postgres::PgRow) -> OrderRecord {
    OrderRecord {
        id: row.get("id"),
        user_id: row.get("user_id"),
        total_amount: row.get("total_amount"),
        status: row.get("status"),
        customer_email: row.get("customer_email"),
        coupon_code: row.get("coupon_code"),
        payment_intent_id: row.get("payment_intent_id"),
        delivery_address: row.get("delivery_address"),
        estimated_delivery_date: row.get("estimated_delivery_date"),
        expected_delivery_time: row.get("expected_delivery_time"),
    }
}

fn map_pg_ticket(row: &sqlx::postgres::PgRow) -> SupportTicketRecord {
    SupportTicketRecord {
        id: row.get("id"),
        user_id: row.get("user_id"),
        username: row.get("username"),
        subject: row.get("subject"),
        message: row.get("message"),
        status: row.get("status"),
        created_at: row.get("created_at"),
    }
}

fn product_matches_query(p: &ProductRecord, category: Option<&str>, q_lower: Option<&str>) -> bool {
    if let Some(cat) = category {
        if p.category.as_deref() != Some(cat) {
            return false;
        }
    }
    if let Some(q) = q_lower {
        let name_hit = p.name.to_lowercase().contains(q);
        let desc_hit = p
            .description
            .as_deref()
            .is_some_and(|d| d.to_lowercase().contains(q));
        return name_hit || desc_hit;
    }
    true
}

fn uploads_filename(url: Option<&str>) -> Option<&str> {
    url.and_then(|u| u.strip_prefix("/uploads/"))
        .filter(|s| !s.is_empty())
}

fn slice_page<T: Clone>(items: Vec<T>, offset: i64, limit: i64) -> (Vec<T>, i64) {
    let total = items.len() as i64;
    let start = offset.max(0) as usize;
    let take = limit.max(0) as usize;
    let page = items.into_iter().skip(start).take(take).collect();
    (page, total)
}

impl Dao {
    // ---- Products ----

    pub async fn list_products(
        &self,
        published_only: bool,
        category: Option<&str>,
        search_q: Option<&str>,
        offset: i64,
        limit: i64,
    ) -> Result<(Vec<ProductRecord>, i64), ApiError> {
        let q_lower = search_q
            .map(str::trim)
            .filter(|q| !q.is_empty())
            .map(str::to_lowercase);
        match self {
            Self::Dynamo(ddb) => {
                let mut all: Vec<ProductRecord> = ddb
                    .query_gsi1_json("PRODUCTS", None, true, None)
                    .await
                    .map_err(map_dynamo_err)?;
                all.retain(|p| {
                    (!published_only || p.published)
                        && product_matches_query(p, category, q_lower.as_deref())
                });
                all.sort_by_key(|p| p.id);
                Ok(slice_page(all, offset, limit))
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let pattern = q_lower.map(|q| format!("%{q}%"));
                let (count_sql, rows_sql) = if published_only {
                    (
                        "SELECT COUNT(*) FROM products \
                         WHERE published = TRUE AND ($1::text IS NULL OR category = $1) \
                           AND ($2::text IS NULL OR LOWER(COALESCE(name,'')) LIKE $2 OR LOWER(COALESCE(description,'')) LIKE $2)",
                        "SELECT id, name, description, price, category, image_url, published, stock_quantity FROM products \
                         WHERE published = TRUE AND ($1::text IS NULL OR category = $1) \
                           AND ($2::text IS NULL OR LOWER(COALESCE(name,'')) LIKE $2 OR LOWER(COALESCE(description,'')) LIKE $2) \
                         ORDER BY id ASC LIMIT $3 OFFSET $4",
                    )
                } else {
                    (
                        "SELECT COUNT(*) FROM products \
                         WHERE ($1::text IS NULL OR category = $1) \
                           AND ($2::text IS NULL OR LOWER(COALESCE(name,'')) LIKE $2 OR LOWER(COALESCE(description,'')) LIKE $2)",
                        "SELECT id, name, description, price, category, image_url, published, stock_quantity FROM products \
                         WHERE ($1::text IS NULL OR category = $1) \
                           AND ($2::text IS NULL OR LOWER(COALESCE(name,'')) LIKE $2 OR LOWER(COALESCE(description,'')) LIKE $2) \
                         ORDER BY id ASC LIMIT $3 OFFSET $4",
                    )
                };
                let total: i64 = sqlx::query_scalar(count_sql)
                    .bind(category)
                    .bind(&pattern)
                    .fetch_one(&pool)
                    .await
                    .map_err(|_| ApiError::Internal)?;
                let rows = sqlx::query(rows_sql)
                    .bind(category)
                    .bind(&pattern)
                    .bind(limit)
                    .bind(offset)
                    .fetch_all(&pool)
                    .await
                    .map_err(|_| ApiError::Internal)?;
                Ok((rows.iter().map(map_pg_product).collect(), total))
            }
        }
    }

    pub async fn list_product_categories(&self) -> Result<Vec<String>, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let items: Vec<ProductRecord> = ddb
                    .query_gsi1_json("PRODUCTS", None, true, None)
                    .await
                    .map_err(map_dynamo_err)?;
                let mut cats = BTreeSet::new();
                for p in items {
                    if p.published {
                        if let Some(c) = p.category.filter(|c| !c.is_empty()) {
                            cats.insert(c);
                        }
                    }
                }
                Ok(cats.into_iter().collect())
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                sqlx::query_scalar(
                    "SELECT DISTINCT category FROM products \
                     WHERE published = TRUE AND category IS NOT NULL AND category <> '' \
                     ORDER BY category ASC",
                )
                .fetch_all(&pool)
                .await
                .map_err(|_| ApiError::Internal)
            }
        }
    }

    pub async fn get_product_by_id(
        &self,
        id: i64,
        published_only: bool,
    ) -> Result<Option<ProductRecord>, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let p: Option<ProductRecord> = ddb
                    .get_json(&format!("PRODUCT#{}", pad_id(id)), "META")
                    .await
                    .map_err(map_dynamo_err)?;
                Ok(p.filter(|item| !published_only || item.published))
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let sql = if published_only {
                    "SELECT id, name, description, price, category, image_url, published, stock_quantity \
                     FROM products WHERE id = $1 AND published = TRUE"
                } else {
                    "SELECT id, name, description, price, category, image_url, published, stock_quantity \
                     FROM products WHERE id = $1"
                };
                let row = sqlx::query(sql)
                    .bind(id)
                    .fetch_optional(&pool)
                    .await
                    .map_err(|_| ApiError::Internal)?;
                Ok(row.as_ref().map(map_pg_product))
            }
        }
    }

    pub async fn create_product(&self, mut p: ProductRecord) -> Result<ProductRecord, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                p.id = ddb.next_id("products").await.map_err(map_dynamo_err)?;
                let pk = format!("PRODUCT#{}", pad_id(p.id));
                let gsk = format!("{}#{}", if p.published { "1" } else { "0" }, pad_id(p.id));
                let mut tx = vec![ddb
                    .tx_put_json(&pk, "META", Some(("PRODUCTS", &gsk)), None, &p, true)
                    .map_err(map_dynamo_err)?];
                if let Some(fname) = uploads_filename(p.image_url.as_deref()) {
                    tx.push(
                        ddb.tx_put_json(
                            &format!("PRODUCT_IMG#{fname}"),
                            "REF",
                            None,
                            None,
                            &p.id,
                            false,
                        )
                        .map_err(map_dynamo_err)?,
                    );
                }
                ddb.transact_write(tx).await.map_err(map_dynamo_err)?;
                Ok(p)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let row = sqlx::query(
                    "INSERT INTO products (name, description, price, category, image_url, published, stock_quantity) \
                     VALUES ($1,$2,$3,$4,$5,$6,$7) \
                     RETURNING id, name, description, price, category, image_url, published, stock_quantity",
                )
                .bind(&p.name)
                .bind(p.description.as_deref())
                .bind(p.price)
                .bind(p.category.as_deref())
                .bind(p.image_url.as_deref())
                .bind(p.published)
                .bind(p.stock_quantity)
                .fetch_one(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok(map_pg_product(&row))
            }
        }
    }

    pub async fn update_product(
        &self,
        p: ProductRecord,
    ) -> Result<Option<ProductRecord>, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let Some(old) = self.get_product_by_id(p.id, false).await? else {
                    return Ok(None);
                };
                let pk = format!("PRODUCT#{}", pad_id(p.id));
                let gsk = format!("{}#{}", if p.published { "1" } else { "0" }, pad_id(p.id));
                let mut tx = vec![ddb
                    .tx_put_json(&pk, "META", Some(("PRODUCTS", &gsk)), None, &p, false)
                    .map_err(map_dynamo_err)?];
                let old_img = uploads_filename(old.image_url.as_deref());
                let new_img = uploads_filename(p.image_url.as_deref());
                if old_img != new_img {
                    if let Some(prev) = old_img {
                        tx.push(
                            ddb.tx_delete(&format!("PRODUCT_IMG#{prev}"), "REF")
                                .map_err(map_dynamo_err)?,
                        );
                    }
                    if let Some(next) = new_img {
                        tx.push(
                            ddb.tx_put_json(
                                &format!("PRODUCT_IMG#{next}"),
                                "REF",
                                None,
                                None,
                                &p.id,
                                false,
                            )
                            .map_err(map_dynamo_err)?,
                        );
                    }
                }
                ddb.transact_write(tx).await.map_err(map_dynamo_err)?;
                Ok(Some(p))
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let row = sqlx::query(
                    "UPDATE products SET name=$2, description=$3, price=$4, category=$5, \
                     image_url=$6, published=$7, stock_quantity=$8 WHERE id=$1 \
                     RETURNING id, name, description, price, category, image_url, published, stock_quantity",
                )
                .bind(p.id)
                .bind(&p.name)
                .bind(p.description.as_deref())
                .bind(p.price)
                .bind(p.category.as_deref())
                .bind(p.image_url.as_deref())
                .bind(p.published)
                .bind(p.stock_quantity)
                .fetch_optional(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok(row.as_ref().map(map_pg_product))
            }
        }
    }

    pub async fn delete_product(&self, id: i64) -> Result<(), ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                if let Some(old) = self.get_product_by_id(id, false).await? {
                    let mut tx = vec![ddb
                        .tx_delete(&format!("PRODUCT#{}", pad_id(id)), "META")
                        .map_err(map_dynamo_err)?];
                    if let Some(fname) = uploads_filename(old.image_url.as_deref()) {
                        tx.push(
                            ddb.tx_delete(&format!("PRODUCT_IMG#{fname}"), "REF")
                                .map_err(map_dynamo_err)?,
                        );
                    }
                    ddb.transact_write(tx).await.map_err(map_dynamo_err)?;
                }
                Ok(())
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                sqlx::query("DELETE FROM products WHERE id = $1")
                    .bind(id)
                    .execute(&pool)
                    .await
                    .map_err(|_| ApiError::Internal)?;
                Ok(())
            }
        }
    }

    pub async fn product_image_exists(&self, filename: &str) -> Result<bool, ApiError> {
        match self {
            Self::Dynamo(ddb) => ddb
                .exists(&format!("PRODUCT_IMG#{filename}"), "REF")
                .await
                .map_err(map_dynamo_err),
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM products WHERE image_url = $1)")
                    .bind(format!("/uploads/{filename}"))
                    .fetch_one(&pool)
                    .await
                    .map_err(|_| ApiError::Internal)
            }
        }
    }

    // ---- Reviews ----

    pub async fn list_reviews_by_product(
        &self,
        product_id: i64,
    ) -> Result<Vec<ReviewRecord>, ApiError> {
        match self {
            Self::Dynamo(ddb) => ddb
                .query_pk_json(
                    &format!("REVIEW_PROD#{}", pad_id(product_id)),
                    None,
                    true,
                    None,
                )
                .await
                .map_err(map_dynamo_err),
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let rows = sqlx::query(
                    "SELECT id, product_id, user_id, username, rating, comment, created_at \
                     FROM reviews WHERE product_id = $1 ORDER BY id ASC",
                )
                .bind(product_id)
                .fetch_all(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok(rows.iter().map(map_pg_review).collect())
            }
        }
    }

    pub async fn list_reviews_by_user(&self, user_id: i64) -> Result<Vec<ReviewRecord>, ApiError> {
        match self {
            Self::Dynamo(ddb) => ddb
                .query_gsi1_json(
                    &format!("REVIEW_USER#{}", pad_id(user_id)),
                    None,
                    true,
                    None,
                )
                .await
                .map_err(map_dynamo_err),
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let rows = sqlx::query(
                    "SELECT id, product_id, user_id, username, rating, comment, created_at \
                     FROM reviews WHERE user_id = $1 ORDER BY id ASC",
                )
                .bind(user_id)
                .fetch_all(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok(rows.iter().map(map_pg_review).collect())
            }
        }
    }

    pub async fn create_review(&self, mut r: ReviewRecord) -> Result<ReviewRecord, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                if self.get_product_by_id(r.product_id, false).await?.is_none() {
                    return Err(ApiError::BadRequest("Unable to save review".to_string()));
                }
                r.id = ddb.next_id("reviews").await.map_err(map_dynamo_err)?;
                r.created_at = Utc::now().naive_utc();
                let pk = format!("REVIEW_PROD#{}", pad_id(r.product_id));
                let sk = pad_id(r.id);
                let gpk = format!("REVIEW_USER#{}", pad_id(r.user_id));
                ddb.put_json(&pk, &sk, Some((&gpk, &sk)), None, &r)
                    .await
                    .map_err(map_dynamo_err)?;
                let _ = ddb.add_counter("STATS#REVIEWS", 1).await;
                Ok(r)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let row = sqlx::query(
                    "INSERT INTO reviews (product_id, user_id, username, rating, comment) \
                     VALUES ($1,$2,$3,$4,$5) \
                     RETURNING id, product_id, user_id, username, rating, comment, created_at",
                )
                .bind(r.product_id)
                .bind(r.user_id)
                .bind(r.username.as_deref())
                .bind(r.rating)
                .bind(r.comment.as_deref())
                .fetch_one(&pool)
                .await
                .map_err(|_| ApiError::BadRequest("Unable to save review".to_string()))?;
                Ok(map_pg_review(&row))
            }
        }
    }

    // ---- Coupons ----

    pub async fn find_valid_coupon_by_code(
        &self,
        code: &str,
    ) -> Result<Option<CouponRecord>, ApiError> {
        let upper = code.trim().to_ascii_uppercase();
        match self {
            Self::Dynamo(ddb) => {
                let id: Option<i64> = ddb
                    .get_json(&format!("COUPON_CODE#{upper}"), "UNIQUE")
                    .await
                    .map_err(map_dynamo_err)?;
                let Some(coupon_id) = id else {
                    return Ok(None);
                };
                let c: Option<CouponRecord> = ddb
                    .get_json(&format!("COUPON#{}", pad_id(coupon_id)), "META")
                    .await
                    .map_err(map_dynamo_err)?;
                let now = Utc::now().naive_utc();
                Ok(c.filter(|x| x.active && x.expires_at.is_none_or(|e| e >= now)))
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let row = sqlx::query(
                    "SELECT id, code, discount_percent, active, expires_at FROM coupons \
                     WHERE LOWER(code) = LOWER($1) AND active = TRUE \
                       AND (expires_at IS NULL OR expires_at >= CURRENT_TIMESTAMP)",
                )
                .bind(code.trim())
                .fetch_optional(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok(row.as_ref().map(map_pg_coupon))
            }
        }
    }

    pub async fn list_coupons(&self) -> Result<Vec<CouponRecord>, ApiError> {
        match self {
            Self::Dynamo(ddb) => ddb
                .query_gsi1_json("COUPONS", None, true, None)
                .await
                .map_err(map_dynamo_err),
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let rows = sqlx::query(
                    "SELECT id, code, discount_percent, active, expires_at FROM coupons ORDER BY id ASC",
                )
                .fetch_all(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok(rows.iter().map(map_pg_coupon).collect())
            }
        }
    }

    pub async fn create_coupon(&self, mut c: CouponRecord) -> Result<CouponRecord, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let upper = c.code.to_ascii_uppercase();
                c.id = ddb.next_id("coupons").await.map_err(map_dynamo_err)?;
                let sk = pad_id(c.id);
                let tx = vec![
                    ddb.tx_put_json(
                        &format!("COUPON#{sk}"),
                        "META",
                        Some(("COUPONS", &sk)),
                        None,
                        &c,
                        true,
                    )
                    .map_err(map_dynamo_err)?,
                    ddb.tx_put_json(
                        &format!("COUPON_CODE#{upper}"),
                        "UNIQUE",
                        None,
                        None,
                        &c.id,
                        true,
                    )
                    .map_err(map_dynamo_err)?,
                ];
                let ok = ddb.transact_write(tx).await.map_err(map_dynamo_err)?;
                if !ok {
                    return Err(ApiError::BadRequest(
                        "Coupon code already exists".to_string(),
                    ));
                }
                Ok(c)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let exists: bool = sqlx::query_scalar(
                    "SELECT EXISTS(SELECT 1 FROM coupons WHERE LOWER(code) = LOWER($1))",
                )
                .bind(&c.code)
                .fetch_one(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                if exists {
                    return Err(ApiError::BadRequest(
                        "Coupon code already exists".to_string(),
                    ));
                }
                let row = sqlx::query(
                    "INSERT INTO coupons (code, discount_percent, active, expires_at) \
                     VALUES ($1,$2,$3,$4) \
                     RETURNING id, code, discount_percent, active, expires_at",
                )
                .bind(&c.code)
                .bind(c.discount_percent)
                .bind(c.active)
                .bind(c.expires_at)
                .fetch_one(&pool)
                .await
                .map_err(|_| ApiError::BadRequest("Unable to create coupon".to_string()))?;
                Ok(map_pg_coupon(&row))
            }
        }
    }

    pub async fn update_coupon(&self, c: CouponRecord) -> Result<Option<CouponRecord>, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let sk = pad_id(c.id);
                let Some(old): Option<CouponRecord> = ddb
                    .get_json(&format!("COUPON#{sk}"), "META")
                    .await
                    .map_err(map_dynamo_err)?
                else {
                    return Ok(None);
                };
                let old_upper = old.code.to_ascii_uppercase();
                let new_upper = c.code.to_ascii_uppercase();
                let mut tx = vec![ddb
                    .tx_put_json(
                        &format!("COUPON#{sk}"),
                        "META",
                        Some(("COUPONS", &sk)),
                        None,
                        &c,
                        false,
                    )
                    .map_err(map_dynamo_err)?];
                if old_upper != new_upper {
                    tx.push(
                        ddb.tx_delete(&format!("COUPON_CODE#{old_upper}"), "UNIQUE")
                            .map_err(map_dynamo_err)?,
                    );
                    tx.push(
                        ddb.tx_put_json(
                            &format!("COUPON_CODE#{new_upper}"),
                            "UNIQUE",
                            None,
                            None,
                            &c.id,
                            true,
                        )
                        .map_err(map_dynamo_err)?,
                    );
                }
                let ok = ddb.transact_write(tx).await.map_err(map_dynamo_err)?;
                if !ok {
                    return Err(ApiError::BadRequest(
                        "Coupon code already exists".to_string(),
                    ));
                }
                Ok(Some(c))
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let row = sqlx::query(
                    "UPDATE coupons SET code=$2, discount_percent=$3, active=$4, expires_at=$5 \
                     WHERE id=$1 RETURNING id, code, discount_percent, active, expires_at",
                )
                .bind(c.id)
                .bind(&c.code)
                .bind(c.discount_percent)
                .bind(c.active)
                .bind(c.expires_at)
                .fetch_optional(&pool)
                .await
                .map_err(|_| ApiError::BadRequest("Unable to update coupon".to_string()))?;
                Ok(row.as_ref().map(map_pg_coupon))
            }
        }
    }

    pub async fn delete_coupon(&self, id: i64) -> Result<bool, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let sk = pad_id(id);
                let Some(old): Option<CouponRecord> = ddb
                    .get_json(&format!("COUPON#{sk}"), "META")
                    .await
                    .map_err(map_dynamo_err)?
                else {
                    return Ok(false);
                };
                let tx = vec![
                    ddb.tx_delete(&format!("COUPON#{sk}"), "META")
                        .map_err(map_dynamo_err)?,
                    ddb.tx_delete(
                        &format!("COUPON_CODE#{}", old.code.to_ascii_uppercase()),
                        "UNIQUE",
                    )
                    .map_err(map_dynamo_err)?,
                ];
                ddb.transact_write(tx).await.map_err(map_dynamo_err)?;
                Ok(true)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let res = sqlx::query("DELETE FROM coupons WHERE id = $1")
                    .bind(id)
                    .execute(&pool)
                    .await
                    .map_err(|_| ApiError::Internal)?;
                Ok(res.rows_affected() > 0)
            }
        }
    }

    // ---- Orders & Stripe Webhook ----

    pub async fn list_orders(
        &self,
        offset: i64,
        limit: i64,
    ) -> Result<(Vec<OrderRecord>, i64), ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let mut all: Vec<OrderRecord> = ddb
                    .query_gsi1_json("ORDERS", None, true, None)
                    .await
                    .map_err(map_dynamo_err)?;
                all.sort_by_key(|o| o.id);
                Ok(slice_page(all, offset, limit))
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM orders")
                    .fetch_one(&pool)
                    .await
                    .map_err(|_| ApiError::Internal)?;
                let rows = sqlx::query(
                    "SELECT id, user_id, total_amount, status, customer_email, coupon_code, \
                     payment_intent_id, delivery_address, estimated_delivery_date, expected_delivery_time \
                     FROM orders ORDER BY id ASC LIMIT $1 OFFSET $2",
                )
                .bind(limit)
                .bind(offset)
                .fetch_all(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok((rows.iter().map(map_pg_order).collect(), total))
            }
        }
    }

    pub async fn list_orders_for_user(
        &self,
        user_id: i64,
        offset: i64,
        limit: i64,
    ) -> Result<(Vec<OrderRecord>, i64), ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let sks = ddb
                    .query_pk_sks(&format!("USER_ORDER#{}", pad_id(user_id)), true, None)
                    .await
                    .map_err(map_dynamo_err)?;
                let total = sks.len() as i64;
                let keys: Vec<(String, String)> = sks
                    .into_iter()
                    .skip(offset.max(0) as usize)
                    .take(limit.max(0) as usize)
                    .map(|sk| (format!("ORDER#{sk}"), "META".to_string()))
                    .collect();
                let mut orders: Vec<OrderRecord> =
                    ddb.batch_get_json(&keys).await.map_err(map_dynamo_err)?;
                orders.sort_by_key(|o| o.id);
                Ok((orders, total))
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let total: i64 =
                    sqlx::query_scalar("SELECT COUNT(*) FROM orders WHERE user_id = $1")
                        .bind(user_id)
                        .fetch_one(&pool)
                        .await
                        .map_err(|_| ApiError::Internal)?;
                let rows = sqlx::query(
                    "SELECT id, user_id, total_amount, status, customer_email, coupon_code, \
                     payment_intent_id, delivery_address, estimated_delivery_date, expected_delivery_time \
                     FROM orders WHERE user_id = $1 ORDER BY id ASC LIMIT $2 OFFSET $3",
                )
                .bind(user_id)
                .bind(limit)
                .bind(offset)
                .fetch_all(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok((rows.iter().map(map_pg_order).collect(), total))
            }
        }
    }

    pub async fn get_order_by_id(&self, id: i64) -> Result<Option<OrderRecord>, ApiError> {
        match self {
            Self::Dynamo(ddb) => ddb
                .get_json(&format!("ORDER#{}", pad_id(id)), "META")
                .await
                .map_err(map_dynamo_err),
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let row = sqlx::query(
                    "SELECT id, user_id, total_amount, status, customer_email, coupon_code, \
                     payment_intent_id, delivery_address, estimated_delivery_date, expected_delivery_time \
                     FROM orders WHERE id = $1",
                )
                .bind(id)
                .fetch_optional(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok(row.as_ref().map(map_pg_order))
            }
        }
    }

    pub async fn get_order_history(
        &self,
        order_id: i64,
    ) -> Result<Vec<OrderHistoryRecord>, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let mut rows: Vec<OrderHistoryRecord> = ddb
                    .query_pk_json(
                        &format!("ORDER#{}", pad_id(order_id)),
                        Some("HIST#"),
                        true,
                        None,
                    )
                    .await
                    .map_err(map_dynamo_err)?;
                rows.sort_by_key(|h| (h.updated_at, h.id));
                Ok(rows)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let rows = sqlx::query(
                    "SELECT id, order_id, status, message, updated_at FROM order_status_history \
                     WHERE order_id = $1 ORDER BY updated_at ASC, id ASC",
                )
                .bind(order_id)
                .fetch_all(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok(rows
                    .iter()
                    .map(|row| OrderHistoryRecord {
                        id: row.get("id"),
                        order_id: row.get("order_id"),
                        status: row.get("status"),
                        message: row.get("message"),
                        updated_at: row.get("updated_at"),
                    })
                    .collect())
            }
        }
    }

    pub async fn update_order_status_tx(
        &self,
        id: i64,
        new_status: &str,
        estimated_delivery_date: Option<NaiveDate>,
        expected_delivery_time: Option<String>,
        message: &str,
    ) -> Result<Option<OrderRecord>, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let Some(mut order) = self.get_order_by_id(id).await? else {
                    return Ok(None);
                };
                order.status = new_status.to_string();
                if estimated_delivery_date.is_some() {
                    order.estimated_delivery_date = estimated_delivery_date;
                }
                if expected_delivery_time.is_some() {
                    order.expected_delivery_time = expected_delivery_time;
                }
                let hid = ddb.next_id("order_history").await.map_err(map_dynamo_err)?;
                let hist = OrderHistoryRecord {
                    id: hid,
                    order_id: id,
                    status: new_status.to_string(),
                    message: Some(message.to_string()),
                    updated_at: Utc::now().naive_utc(),
                };
                let pk = format!("ORDER#{}", pad_id(id));
                let tx = vec![
                    ddb.tx_put_json(
                        &pk,
                        "META",
                        Some(("ORDERS", &pad_id(id))),
                        None,
                        &order,
                        false,
                    )
                    .map_err(map_dynamo_err)?,
                    ddb.tx_put_json(
                        &pk,
                        &format!("HIST#{}", pad_id(hid)),
                        None,
                        None,
                        &hist,
                        true,
                    )
                    .map_err(map_dynamo_err)?,
                ];
                ddb.transact_write(tx).await.map_err(map_dynamo_err)?;
                Ok(Some(order))
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
                    let mut tx = pool.begin().await?;
                    let existing = sqlx::query(
                        "SELECT estimated_delivery_date, expected_delivery_time FROM orders WHERE id = $1",
                    )
                    .bind(id)
                    .fetch_optional(&mut *tx)
                    .await?;
                    let Some(row) = existing else {
                        tx.rollback().await.ok();
                        return Ok::<Option<OrderRecord>, sqlx::Error>(None);
                    };
                    let next_date =
                        estimated_delivery_date.or_else(|| row.get("estimated_delivery_date"));
                    let next_time = expected_delivery_time
                        .clone()
                        .or_else(|| row.get("expected_delivery_time"));
                    let updated = sqlx::query(
                        "UPDATE orders SET status=$2, estimated_delivery_date=$3, expected_delivery_time=$4 \
                         WHERE id=$1 \
                         RETURNING id, user_id, total_amount, status, customer_email, coupon_code, \
                                   payment_intent_id, delivery_address, estimated_delivery_date, expected_delivery_time",
                    )
                    .bind(id)
                    .bind(new_status)
                    .bind(next_date)
                    .bind(next_time)
                    .fetch_one(&mut *tx)
                    .await?;
                    sqlx::query(
                        "INSERT INTO order_status_history (order_id, status, message) VALUES ($1,$2,$3)",
                    )
                    .bind(id)
                    .bind(new_status)
                    .bind(message)
                    .execute(&mut *tx)
                    .await?;
                    tx.commit().await?;
                    Ok(Some(map_pg_order(&updated)))
                })
                .await
                .map_err(|_| ApiError::Internal)
            }
        }
    }

    pub async fn record_stripe_webhook_event(
        &self,
        event_id: &str,
        event_type: &str,
        payment_intent_id: Option<&str>,
    ) -> Result<bool, ApiError> {
        let next_state = match event_type {
            "payment_intent.succeeded" => Some(("Paid", "Payment confirmed via Stripe webhook")),
            "payment_intent.payment_failed" => {
                Some(("Payment Failed", "Payment failed via Stripe webhook"))
            }
            _ => None,
        };
        match self {
            Self::Dynamo(ddb) => {
                let inserted = ddb
                    .put_json_if_absent(
                        &format!("STRIPE_EVT#{event_id}"),
                        "META",
                        None,
                        None,
                        &serde_json::json!({
                            "eventId": event_id,
                            "eventType": event_type,
                            "paymentIntentId": payment_intent_id,
                        }),
                    )
                    .await
                    .map_err(map_dynamo_err)?;
                if !inserted {
                    return Ok(false);
                }
                if let (Some(pi_id), Some((status, message))) = (payment_intent_id, next_state) {
                    if let Some(order_id) = ddb
                        .get_json::<i64>(&format!("ORDER_PI#{pi_id}"), "REF")
                        .await
                        .map_err(map_dynamo_err)?
                    {
                        if let Some(order) = self.get_order_by_id(order_id).await? {
                            if order.status.eq_ignore_ascii_case("Pending") {
                                self.update_order_status_tx(order_id, status, None, None, message)
                                    .await?;
                            }
                        }
                    }
                }
                Ok(true)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
                    let mut tx = pool.begin().await?;
                    let exists: bool = sqlx::query_scalar(
                        "SELECT EXISTS(SELECT 1 FROM stripe_webhook_events WHERE stripe_event_id = $1)",
                    )
                    .bind(event_id)
                    .fetch_one(&mut *tx)
                    .await?;
                    if exists {
                        tx.rollback().await.ok();
                        return Ok::<bool, sqlx::Error>(false);
                    }
                    sqlx::query(
                        "INSERT INTO stripe_webhook_events (stripe_event_id, event_type, payment_intent_id) \
                         VALUES ($1,$2,$3)",
                    )
                    .bind(event_id)
                    .bind(event_type)
                    .bind(payment_intent_id)
                    .execute(&mut *tx)
                    .await?;
                    if let (Some(pi_id), Some((status, message))) = (payment_intent_id, next_state) {
                        if let Some(oid) = sqlx::query_scalar::<_, i64>(
                            "UPDATE orders SET status = $2 \
                             WHERE payment_intent_id = $1 AND LOWER(status) = 'pending' RETURNING id",
                        )
                        .bind(pi_id)
                        .bind(status)
                        .fetch_optional(&mut *tx)
                        .await?
                        {
                            sqlx::query(
                                "INSERT INTO order_status_history (order_id, status, message) VALUES ($1,$2,$3)",
                            )
                            .bind(oid)
                            .bind(status)
                            .bind(message)
                            .execute(&mut *tx)
                            .await?;
                        }
                    }
                    tx.commit().await?;
                    Ok(true)
                })
                .await
                .map_err(|_| ApiError::Internal)
            }
        }
    }

    // ---- Support Tickets (ciphertext stored verbatim; encryption lives in route handler) ----

    pub async fn list_support_tickets(
        &self,
        status_filter: Option<&str>,
        offset: i64,
        limit: i64,
    ) -> Result<(Vec<SupportTicketRecord>, i64), ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let mut all: Vec<SupportTicketRecord> = ddb
                    .query_gsi1_json("TICKETS", None, true, None)
                    .await
                    .map_err(map_dynamo_err)?;
                if let Some(st) = status_filter {
                    all.retain(|t| t.status == st);
                }
                all.sort_by_key(|t| t.id);
                Ok(slice_page(all, offset, limit))
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let total: i64 = sqlx::query_scalar(
                    "SELECT COUNT(*) FROM support_tickets WHERE ($1::text IS NULL OR status = $1)",
                )
                .bind(status_filter)
                .fetch_one(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                let rows = sqlx::query(
                    "SELECT id, user_id, username, subject, message, status, created_at \
                     FROM support_tickets WHERE ($1::text IS NULL OR status = $1) \
                     ORDER BY id ASC LIMIT $2 OFFSET $3",
                )
                .bind(status_filter)
                .bind(limit)
                .bind(offset)
                .fetch_all(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok((rows.iter().map(map_pg_ticket).collect(), total))
            }
        }
    }

    pub async fn list_support_tickets_for_user(
        &self,
        user_id: i64,
        offset: i64,
        limit: i64,
    ) -> Result<(Vec<SupportTicketRecord>, i64), ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let sks = ddb
                    .query_pk_sks(&format!("USER_TICKET#{}", pad_id(user_id)), true, None)
                    .await
                    .map_err(map_dynamo_err)?;
                let total = sks.len() as i64;
                let keys: Vec<(String, String)> = sks
                    .into_iter()
                    .skip(offset.max(0) as usize)
                    .take(limit.max(0) as usize)
                    .map(|sk| (format!("TICKET#{sk}"), "META".to_string()))
                    .collect();
                let mut rows: Vec<SupportTicketRecord> =
                    ddb.batch_get_json(&keys).await.map_err(map_dynamo_err)?;
                rows.sort_by_key(|t| t.id);
                Ok((rows, total))
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let total: i64 =
                    sqlx::query_scalar("SELECT COUNT(*) FROM support_tickets WHERE user_id = $1")
                        .bind(user_id)
                        .fetch_one(&pool)
                        .await
                        .map_err(|_| ApiError::Internal)?;
                let rows = sqlx::query(
                    "SELECT id, user_id, username, subject, message, status, created_at \
                     FROM support_tickets WHERE user_id = $1 ORDER BY id ASC LIMIT $2 OFFSET $3",
                )
                .bind(user_id)
                .bind(limit)
                .bind(offset)
                .fetch_all(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok((rows.iter().map(map_pg_ticket).collect(), total))
            }
        }
    }

    pub async fn get_support_ticket_by_id(
        &self,
        id: i64,
    ) -> Result<Option<SupportTicketRecord>, ApiError> {
        match self {
            Self::Dynamo(ddb) => ddb
                .get_json(&format!("TICKET#{}", pad_id(id)), "META")
                .await
                .map_err(map_dynamo_err),
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let row = sqlx::query(
                    "SELECT id, user_id, username, subject, message, status, created_at \
                     FROM support_tickets WHERE id = $1",
                )
                .bind(id)
                .fetch_optional(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok(row.as_ref().map(map_pg_ticket))
            }
        }
    }

    pub async fn create_support_ticket(
        &self,
        mut t: SupportTicketRecord,
    ) -> Result<SupportTicketRecord, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                t.id = ddb
                    .next_id("support_tickets")
                    .await
                    .map_err(map_dynamo_err)?;
                t.created_at = Utc::now().naive_utc();
                let sk = pad_id(t.id);
                let mut tx = vec![ddb
                    .tx_put_json(
                        &format!("TICKET#{sk}"),
                        "META",
                        Some(("TICKETS", &sk)),
                        None,
                        &t,
                        true,
                    )
                    .map_err(map_dynamo_err)?];
                if let Some(uid) = t.user_id {
                    tx.push(
                        ddb.tx_put_json(
                            &format!("USER_TICKET#{}", pad_id(uid)),
                            &sk,
                            None,
                            None,
                            &t.id,
                            false,
                        )
                        .map_err(map_dynamo_err)?,
                    );
                }
                ddb.transact_write(tx).await.map_err(map_dynamo_err)?;
                Ok(t)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let row = sqlx::query(
                    "INSERT INTO support_tickets (user_id, username, subject, message, status) \
                     VALUES ($1,$2,$3,$4,$5) \
                     RETURNING id, user_id, username, subject, message, status, created_at",
                )
                .bind(t.user_id)
                .bind(t.username.as_deref())
                .bind(t.subject.as_deref())
                .bind(t.message.as_deref())
                .bind(&t.status)
                .fetch_one(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok(map_pg_ticket(&row))
            }
        }
    }

    pub async fn update_support_ticket_status(
        &self,
        id: i64,
        status: &str,
    ) -> Result<Option<SupportTicketRecord>, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let Some(mut t) = self.get_support_ticket_by_id(id).await? else {
                    return Ok(None);
                };
                t.status = status.to_string();
                let sk = pad_id(id);
                ddb.put_json(
                    &format!("TICKET#{sk}"),
                    "META",
                    Some(("TICKETS", &sk)),
                    None,
                    &t,
                )
                .await
                .map_err(map_dynamo_err)?;
                Ok(Some(t))
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let row = sqlx::query(
                    "UPDATE support_tickets SET status = $2 WHERE id = $1 \
                     RETURNING id, user_id, username, subject, message, status, created_at",
                )
                .bind(id)
                .bind(status)
                .fetch_optional(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok(row.as_ref().map(map_pg_ticket))
            }
        }
    }

    pub async fn update_support_ticket_message(
        &self,
        id: i64,
        encrypted_message: &str,
    ) -> Result<Option<SupportTicketRecord>, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let Some(mut t) = self.get_support_ticket_by_id(id).await? else {
                    return Ok(None);
                };
                t.message = Some(encrypted_message.to_string());
                let sk = pad_id(id);
                ddb.put_json(
                    &format!("TICKET#{sk}"),
                    "META",
                    Some(("TICKETS", &sk)),
                    None,
                    &t,
                )
                .await
                .map_err(map_dynamo_err)?;
                Ok(Some(t))
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let row = sqlx::query(
                    "UPDATE support_tickets SET message = $2 WHERE id = $1 \
                     RETURNING id, user_id, username, subject, message, status, created_at",
                )
                .bind(id)
                .bind(encrypted_message)
                .fetch_optional(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok(row.as_ref().map(map_pg_ticket))
            }
        }
    }

    // ---- Analytics ----

    pub async fn get_analytics_summary(&self) -> Result<AnalyticsSummaryRecord, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let orders: Vec<OrderRecord> = ddb
                    .query_gsi1_json("ORDERS", None, true, None)
                    .await
                    .map_err(map_dynamo_err)?;
                let products: Vec<ProductRecord> = ddb
                    .query_gsi1_json("PRODUCTS", None, true, None)
                    .await
                    .map_err(map_dynamo_err)?;
                let total_reviews = ddb
                    .read_counter("STATS#REVIEWS")
                    .await
                    .map_err(map_dynamo_err)?;
                let total_revenue = orders.iter().map(|o| o.total_amount).sum();
                Ok(AnalyticsSummaryRecord {
                    total_orders: orders.len() as i64,
                    total_products: products.len() as i64,
                    total_reviews,
                    total_revenue,
                })
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let total_orders: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM orders")
                    .fetch_one(&pool)
                    .await
                    .map_err(|_| ApiError::Internal)?;
                let total_products: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM products")
                    .fetch_one(&pool)
                    .await
                    .map_err(|_| ApiError::Internal)?;
                let total_reviews: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM reviews")
                    .fetch_one(&pool)
                    .await
                    .map_err(|_| ApiError::Internal)?;
                let total_revenue: f64 = sqlx::query_scalar(
                    "SELECT COALESCE(SUM(total_amount), 0.0)::double precision FROM orders",
                )
                .fetch_one(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok(AnalyticsSummaryRecord {
                    total_orders,
                    total_products,
                    total_reviews,
                    total_revenue,
                })
            }
        }
    }
}
