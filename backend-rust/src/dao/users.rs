use chrono::{DateTime, Duration, Utc};
use sqlx::Row;
use uuid::Uuid;

use crate::{
    dao::{
        dynamo_client::pad_id,
        map_dynamo_err,
        models::{AuditEventRecord, EmailPointer, ResetTokenRecord, UserRecord},
        Dao,
    },
    db::{is_sqlx_occ_retryable, retry_occ, sqlx_sqlstate, DEFAULT_OCC_MAX_ATTEMPTS},
    error::ApiError,
};

const UNIQUE_VIOLATION: &str = "23505";

fn map_pg_user(row: &sqlx::postgres::PgRow) -> UserRecord {
    UserRecord {
        id: row.get("id"),
        username: row.get("username"),
        email: row.get("email"),
        password: row.get("password"),
        role: row.get("role"),
        address: row.get("address"),
        phone: row.get("phone"),
        email_verified: row.get("email_verified"),
        blacklisted: row.get("blacklisted"),
    }
}

impl Dao {
    pub async fn find_user_by_username(
        &self,
        username: &str,
    ) -> Result<Option<UserRecord>, ApiError> {
        match self {
            Self::Dynamo(ddb) => ddb
                .get_json(&format!("USER#{username}"), "PROFILE")
                .await
                .map_err(map_dynamo_err),
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let row = sqlx::query(
                    "SELECT id, username, email, password, role, address, phone, email_verified, blacklisted \
                     FROM users WHERE username = $1",
                )
                .bind(username)
                .fetch_optional(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok(row.as_ref().map(map_pg_user))
            }
        }
    }

    pub async fn find_user_by_id(&self, id: i64) -> Result<Option<UserRecord>, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let items: Vec<UserRecord> = ddb
                    .query_gsi1_json(&format!("USER_ID#{}", pad_id(id)), None, true, Some(1))
                    .await
                    .map_err(map_dynamo_err)?;
                Ok(items.into_iter().next())
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let row = sqlx::query(
                    "SELECT id, username, email, password, role, address, phone, email_verified, blacklisted \
                     FROM users WHERE id = $1",
                )
                .bind(id)
                .fetch_optional(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok(row.as_ref().map(map_pg_user))
            }
        }
    }

    pub async fn find_user_by_email(&self, email: &str) -> Result<Option<UserRecord>, ApiError> {
        let lower = email.trim().to_ascii_lowercase();
        match self {
            Self::Dynamo(ddb) => {
                let ptr: Option<EmailPointer> = ddb
                    .get_json(&format!("USER_EMAIL#{lower}"), "UNIQUE")
                    .await
                    .map_err(map_dynamo_err)?;
                match ptr {
                    Some(p) => self.find_user_by_username(&p.username).await,
                    None => Ok(None),
                }
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let row = sqlx::query(
                    "SELECT id, username, email, password, role, address, phone, email_verified, blacklisted \
                     FROM users WHERE LOWER(email) = $1",
                )
                .bind(&lower)
                .fetch_optional(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok(row.as_ref().map(map_pg_user))
            }
        }
    }

    /// Creates a new user enforcing unique `username` and lowercase `email`.
    pub async fn create_user(&self, mut user: UserRecord) -> Result<UserRecord, ApiError> {
        let lower_email = user.email.trim().to_ascii_lowercase();
        user.email = lower_email.clone();
        match self {
            Self::Dynamo(ddb) => {
                let id = ddb.next_id("users").await.map_err(map_dynamo_err)?;
                user.id = id;
                let ptr = EmailPointer {
                    user_id: id,
                    username: user.username.clone(),
                    email: lower_email.clone(),
                };
                let user_pk = format!("USER#{}", user.username);
                let gsi1pk = format!("USER_ID#{}", pad_id(id));
                let email_pk = format!("USER_EMAIL#{lower_email}");
                let tx = vec![
                    ddb.tx_put_json(
                        &user_pk,
                        "PROFILE",
                        Some((&gsi1pk, "META")),
                        None,
                        &user,
                        true,
                    )
                    .map_err(map_dynamo_err)?,
                    ddb.tx_put_json(&email_pk, "UNIQUE", None, None, &ptr, true)
                        .map_err(map_dynamo_err)?,
                ];
                let ok = ddb.transact_write(tx).await.map_err(map_dynamo_err)?;
                if !ok {
                    return Err(ApiError::BadRequest(
                        "Username or email is already taken".to_string(),
                    ));
                }
                Ok(user)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let row = sqlx::query(
                    "INSERT INTO users (username, email, password, role, address, phone, email_verified, blacklisted) \
                     VALUES ($1, $2, $3, $4, $5, $6, $7, $8) \
                     RETURNING id, username, email, password, role, address, phone, email_verified, blacklisted",
                )
                .bind(&user.username)
                .bind(&user.email)
                .bind(&user.password)
                .bind(&user.role)
                .bind(user.address.as_deref())
                .bind(user.phone.as_deref())
                .bind(user.email_verified)
                .bind(user.blacklisted)
                .fetch_one(&pool)
                .await
                .map_err(|e| {
                    if sqlx_sqlstate(&e).as_deref() == Some(UNIQUE_VIOLATION) {
                        ApiError::BadRequest("Username or email is already taken".to_string())
                    } else {
                        ApiError::Internal
                    }
                })?;
                Ok(map_pg_user(&row))
            }
        }
    }

    pub async fn update_user_profile(
        &self,
        id: i64,
        address: Option<String>,
        phone: Option<String>,
    ) -> Result<Option<UserRecord>, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let Some(mut user) = self.find_user_by_id(id).await? else {
                    return Ok(None);
                };
                user.address = address;
                user.phone = phone;
                let pk = format!("USER#{}", user.username);
                let gsi1pk = format!("USER_ID#{}", pad_id(user.id));
                ddb.put_json(&pk, "PROFILE", Some((&gsi1pk, "META")), None, &user)
                    .await
                    .map_err(map_dynamo_err)?;
                Ok(Some(user))
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let row = sqlx::query(
                    "UPDATE users SET address = $1, phone = $2 WHERE id = $3 \
                     RETURNING id, username, email, password, role, address, phone, email_verified, blacklisted",
                )
                .bind(address)
                .bind(phone)
                .bind(id)
                .fetch_optional(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok(row.as_ref().map(map_pg_user))
            }
        }
    }

    pub async fn set_user_blacklisted(
        &self,
        username: &str,
        blacklisted: bool,
    ) -> Result<bool, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let Some(mut user) = self.find_user_by_username(username).await? else {
                    return Ok(false);
                };
                user.blacklisted = blacklisted;
                let pk = format!("USER#{}", user.username);
                let gsi1pk = format!("USER_ID#{}", pad_id(user.id));
                ddb.put_json(&pk, "PROFILE", Some((&gsi1pk, "META")), None, &user)
                    .await
                    .map_err(map_dynamo_err)?;
                Ok(true)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                let res = sqlx::query("UPDATE users SET blacklisted = $1 WHERE username = $2")
                    .bind(blacklisted)
                    .bind(username)
                    .execute(&pool)
                    .await
                    .map_err(|_| ApiError::Internal)?;
                Ok(res.rows_affected() > 0)
            }
        }
    }

    pub async fn store_password_reset_token(
        &self,
        user: &UserRecord,
        token_hash: &str,
        expires_at: DateTime<Utc>,
    ) -> Result<(), ApiError> {
        let record = ResetTokenRecord {
            id: Uuid::new_v4(),
            token_hash: token_hash.to_string(),
            expires_at,
            used: false,
            user_id: user.id,
            username: user.username.clone(),
        };
        match self {
            Self::Dynamo(ddb) => ddb
                .put_json(
                    &format!("RESET#{token_hash}"),
                    "META",
                    None,
                    Some(expires_at.timestamp()),
                    &record,
                )
                .await
                .map_err(map_dynamo_err),
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                sqlx::query(
                    "INSERT INTO password_reset_tokens (id, token_hash, expires_at, used, user_id) \
                     VALUES ($1, $2, $3, FALSE, $4)",
                )
                .bind(record.id)
                .bind(&record.token_hash)
                .bind(record.expires_at)
                .bind(record.user_id)
                .execute(&pool)
                .await
                .map_err(|_| ApiError::Internal)?;
                Ok(())
            }
        }
    }

    pub async fn consume_reset_token_and_update_password(
        &self,
        token_hash: &str,
        new_password_hash: &str,
    ) -> Result<bool, ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let Some(mut tok): Option<ResetTokenRecord> = ddb
                    .get_json(&format!("RESET#{token_hash}"), "META")
                    .await
                    .map_err(map_dynamo_err)?
                else {
                    return Ok(false);
                };
                if tok.used || tok.expires_at < Utc::now() {
                    return Ok(false);
                }
                let Some(mut user) = self.find_user_by_username(&tok.username).await? else {
                    return Ok(false);
                };
                tok.used = true;
                user.password = new_password_hash.to_string();
                let user_pk = format!("USER#{}", user.username);
                let gsi1pk = format!("USER_ID#{}", pad_id(user.id));
                let reset_pk = format!("RESET#{token_hash}");
                let used_guard_pk = format!("RESET_USED#{token_hash}");
                let tx = vec![
                    ddb.tx_put_json(
                        &used_guard_pk,
                        "LOCK",
                        None,
                        Some(tok.expires_at.timestamp()),
                        &true,
                        true,
                    )
                    .map_err(map_dynamo_err)?,
                    ddb.tx_put_json(
                        &user_pk,
                        "PROFILE",
                        Some((&gsi1pk, "META")),
                        None,
                        &user,
                        false,
                    )
                    .map_err(map_dynamo_err)?,
                    ddb.tx_put_json(
                        &reset_pk,
                        "META",
                        None,
                        Some(tok.expires_at.timestamp()),
                        &tok,
                        false,
                    )
                    .map_err(map_dynamo_err)?,
                ];
                ddb.transact_write(tx).await.map_err(map_dynamo_err)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
                    let mut tx = pool.begin().await?;
                    let Some(row) = sqlx::query(
                        "SELECT id, user_id, expires_at, used FROM password_reset_tokens WHERE token_hash = $1",
                    )
                    .bind(token_hash)
                    .fetch_optional(&mut *tx)
                    .await?
                    else {
                        return Ok::<bool, sqlx::Error>(false);
                    };
                    let token_id: Uuid = row.get("id");
                    let user_id: i64 = row.get("user_id");
                    let expires_at: DateTime<Utc> = row.get("expires_at");
                    let used: bool = row.get("used");
                    if used || expires_at < Utc::now() {
                        return Ok(false);
                    }
                    sqlx::query("UPDATE users SET password = $1 WHERE id = $2")
                        .bind(new_password_hash)
                        .bind(user_id)
                        .execute(&mut *tx)
                        .await?;
                    sqlx::query("UPDATE password_reset_tokens SET used = TRUE WHERE id = $1")
                        .bind(token_id)
                        .execute(&mut *tx)
                        .await?;
                    tx.commit().await?;
                    Ok(true)
                })
                .await
                .map_err(|_| ApiError::Internal)
            }
        }
    }

    pub async fn record_admin_audit_event(
        &self,
        actor_user_id: i64,
        action: &str,
        resource_type: &str,
        resource_id: Option<i64>,
        status_code: i32,
        retention_days: i64,
    ) -> Result<(), ApiError> {
        match self {
            Self::Dynamo(ddb) => {
                let id = ddb.next_id("audit").await.map_err(map_dynamo_err)?;
                let now = Utc::now();
                let ttl = (now + Duration::days(retention_days.max(1))).timestamp();
                let event = AuditEventRecord {
                    id,
                    actor_user_id,
                    action: action.to_string(),
                    resource_type: resource_type.to_string(),
                    resource_id,
                    status_code,
                    created_at_epoch: now.timestamp(),
                };
                let pk = format!("AUDIT#{}", now.format("%Y-%m-%d"));
                let sk = format!("{:013}#{}", now.timestamp_millis(), pad_id(id));
                ddb.put_json(&pk, &sk, None, Some(ttl), &event)
                    .await
                    .map_err(map_dynamo_err)
            }
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::Internal)?;
                crate::audit::record_admin_audit(
                    &pool,
                    actor_user_id,
                    action,
                    resource_type,
                    resource_id,
                    status_code,
                )
                .await
            }
        }
    }

    pub async fn check_and_increment_rate_limit(
        &self,
        bucket_key: &str,
        window_seconds: i64,
    ) -> Result<i64, ApiError> {
        match self {
            Self::Dynamo(ddb) => ddb
                .increment_rate_limit(bucket_key, window_seconds)
                .await
                .map_err(|e| {
                    tracing::error!(error = %e, "dynamodb rate limiter failed");
                    ApiError::ServiceUnavailable
                }),
            Self::Postgres(db) => {
                let pool = db.get().await.map_err(|_| ApiError::ServiceUnavailable)?;
                let now = Utc::now();
                let window_end = now + Duration::seconds(window_seconds);
                retry_occ(DEFAULT_OCC_MAX_ATTEMPTS, is_sqlx_occ_retryable, || async {
                    let mut tx = pool.begin().await?;
                    let existing = sqlx::query(
                        "SELECT request_count, expires_at FROM rate_limits WHERE bucket_key = $1",
                    )
                    .bind(bucket_key)
                    .fetch_optional(&mut *tx)
                    .await?;
                    let next = match existing {
                        Some(row) => {
                            let exp: DateTime<Utc> = row.get("expires_at");
                            if exp <= now {
                                sqlx::query(
                                    "UPDATE rate_limits SET request_count = 1, expires_at = $2 WHERE bucket_key = $1",
                                )
                                .bind(bucket_key)
                                .bind(window_end)
                                .execute(&mut *tx)
                                .await?;
                                1
                            } else {
                                let cur: i64 = row.get("request_count");
                                let nxt = cur + 1;
                                sqlx::query(
                                    "UPDATE rate_limits SET request_count = $2 WHERE bucket_key = $1",
                                )
                                .bind(bucket_key)
                                .bind(nxt)
                                .execute(&mut *tx)
                                .await?;
                                nxt
                            }
                        }
                        None => {
                            sqlx::query(
                                "INSERT INTO rate_limits (bucket_key, request_count, expires_at) VALUES ($1, 1, $2)",
                            )
                            .bind(bucket_key)
                            .bind(window_end)
                            .execute(&mut *tx)
                            .await?;
                            1
                        }
                    };
                    tx.commit().await?;
                    Ok::<i64, sqlx::Error>(next)
                })
                .await
                .map_err(|_| ApiError::ServiceUnavailable)
            }
        }
    }
}
