use std::{
    borrow::Cow,
    future::Future,
    sync::Arc,
    time::{Duration, Instant},
};

use aws_config::BehaviorVersion;
use aws_sdk_dsql::auth_token::{AuthTokenGenerator, Config as DsqlAuthConfig};
use rand::Rng;
use sqlx::{
    postgres::{PgConnectOptions, PgPoolOptions, PgSslMode},
    PgPool,
};
use thiserror::Error;
use tokio::sync::RwLock;

pub const OCC_SERIALIZATION_FAILURE: &str = "40001";
pub const DEFAULT_OCC_MAX_ATTEMPTS: usize = 5;
const DSQL_TOKEN_REFRESH_AFTER: Duration = Duration::from_secs(10 * 60);

#[derive(Debug, Error)]
pub enum DbInitError {
    #[error("neither DATABASE_URL nor DSQL_CLUSTER_ENDPOINT is configured")]
    MissingConfig,
    #[error("invalid database configuration: {0}")]
    InvalidConfig(String),
    #[error("failed to generate Aurora DSQL auth token")]
    TokenGeneration,
    #[error("database connection failed")]
    Connect(#[from] sqlx::Error),
}

/// Returns true when a `sqlx::Error` carries `SQLSTATE 40001`.
pub fn is_sqlx_occ_retryable(err: &sqlx::Error) -> bool {
    is_occ_retryable(sqlx_sqlstate(err).as_deref())
}

/// Returns true when a database SQLSTATE represents an Aurora DSQL optimistic
/// concurrency conflict that is safe to retry from the start of a transaction.
pub fn is_occ_retryable(sqlstate: Option<&str>) -> bool {
    matches!(sqlstate, Some(OCC_SERIALIZATION_FAILURE))
}

/// Extracts the PostgreSQL SQLSTATE code from a `sqlx::Error`, if present.
pub fn sqlx_sqlstate(err: &sqlx::Error) -> Option<Cow<'_, str>> {
    err.as_database_error().and_then(|db_err| db_err.code())
}

/// Runs a transactional operation with bounded exponential backoff + jitter on
/// Aurora DSQL OCC conflicts (`SQLSTATE 40001`).
pub async fn retry_occ<T, E, F, Fut>(
    max_attempts: usize,
    is_retryable: impl Fn(&E) -> bool,
    mut op: F,
) -> Result<T, E>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<T, E>>,
{
    let limit = max_attempts.max(1);
    for attempt in 1..=limit {
        match op().await {
            Ok(value) => return Ok(value),
            Err(err) if attempt < limit && is_retryable(&err) => {
                let base_ms = 25u64.saturating_mul(1u64 << (attempt - 1).min(5));
                let jitter_ms = rand::thread_rng().gen_range(0..=base_ms / 2);
                tracing::debug!(attempt, max_attempts = limit, "retrying DSQL OCC conflict");
                tokio::time::sleep(Duration::from_millis(base_ms + jitter_ms)).await;
            }
            Err(err) => return Err(err),
        }
    }
    unreachable!("loop always returns on or before final attempt")
}

#[derive(Clone)]
pub enum DbPool {
    Static(PgPool),
    Dsql(Arc<DsqlPoolState>),
}

pub struct DsqlPoolState {
    hostname: String,
    db_user: String,
    is_admin: bool,
    max_connections: u32,
    sdk_config: aws_config::SdkConfig,
    inner: RwLock<(PgPool, Instant)>,
}

impl DbPool {
    /// Connects using `DATABASE_URL` (local PG 17 / tests) or `DSQL_CLUSTER_ENDPOINT`
    /// (Aurora DSQL IAM auth with automatic token refresh).
    pub async fn from_env() -> Result<Self, DbInitError> {
        let max_connections = std::env::var("DB_POOL_MAX")
            .ok()
            .and_then(|v| v.parse::<u32>().ok())
            .filter(|v| *v > 0 && *v <= 20)
            .unwrap_or(4);

        if let Ok(url) = std::env::var("DATABASE_URL") {
            if !url.trim().is_empty() {
                let pool = PgPoolOptions::new()
                    .max_connections(max_connections)
                    .acquire_timeout(Duration::from_secs(10))
                    .connect(url.trim())
                    .await?;
                return Ok(Self::Static(pool));
            }
        }

        let hostname = std::env::var("DSQL_CLUSTER_ENDPOINT")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .ok_or(DbInitError::MissingConfig)?;
        let db_user = std::env::var("DSQL_DB_USER")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "admin".to_string());
        let is_admin = db_user == "admin";
        let sdk_config = aws_config::load_defaults(BehaviorVersion::latest()).await;

        let pool =
            connect_dsql(&hostname, &db_user, is_admin, max_connections, &sdk_config).await?;
        Ok(Self::Dsql(Arc::new(DsqlPoolState {
            hostname,
            db_user,
            is_admin,
            max_connections,
            sdk_config,
            inner: RwLock::new((pool, Instant::now())),
        })))
    }

    pub fn from_static(pool: PgPool) -> Self {
        Self::Static(pool)
    }

    /// Returns a live `PgPool`, refreshing the IAM auth token before DSQL's 15-minute expiry.
    pub async fn get(&self) -> Result<PgPool, DbInitError> {
        match self {
            Self::Static(pool) => Ok(pool.clone()),
            Self::Dsql(state) => {
                {
                    let guard = state.inner.read().await;
                    if guard.1.elapsed() < DSQL_TOKEN_REFRESH_AFTER {
                        return Ok(guard.0.clone());
                    }
                }
                let mut guard = state.inner.write().await;
                if guard.1.elapsed() < DSQL_TOKEN_REFRESH_AFTER {
                    return Ok(guard.0.clone());
                }
                let new_pool = connect_dsql(
                    &state.hostname,
                    &state.db_user,
                    state.is_admin,
                    state.max_connections,
                    &state.sdk_config,
                )
                .await?;
                *guard = (new_pool.clone(), Instant::now());
                Ok(new_pool)
            }
        }
    }
}

async fn connect_dsql(
    hostname: &str,
    db_user: &str,
    is_admin: bool,
    max_connections: u32,
    sdk_config: &aws_config::SdkConfig,
) -> Result<PgPool, DbInitError> {
    let dsql_cfg = DsqlAuthConfig::builder()
        .hostname(hostname)
        .build()
        .map_err(|e| DbInitError::InvalidConfig(e.to_string()))?;
    let generator = AuthTokenGenerator::new(dsql_cfg);
    let token = if is_admin {
        generator.db_connect_admin_auth_token(sdk_config).await
    } else {
        generator.db_connect_auth_token(sdk_config).await
    }
    .map_err(|_| DbInitError::TokenGeneration)?;

    let options = PgConnectOptions::new()
        .host(hostname)
        .port(5432)
        .database("postgres")
        .username(db_user)
        .password(token.as_str())
        .ssl_mode(PgSslMode::VerifyFull);

    let pool = PgPoolOptions::new()
        .max_connections(max_connections)
        .max_lifetime(Some(Duration::from_secs(12 * 60)))
        .acquire_timeout(Duration::from_secs(10))
        .connect_with(options)
        .await?;
    Ok(pool)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[tokio::test]
    async fn retries_40001_until_success() {
        let calls = Arc::new(AtomicUsize::new(0));
        let calls_ref = calls.clone();
        let res: Result<&str, Option<&str>> = retry_occ(
            4,
            |e| is_occ_retryable(*e),
            || {
                let c = calls_ref.clone();
                async move {
                    if c.fetch_add(1, Ordering::SeqCst) < 2 {
                        Err(Some("40001"))
                    } else {
                        Ok("ok")
                    }
                }
            },
        )
        .await;
        assert_eq!(res, Ok("ok"));
        assert_eq!(calls.load(Ordering::SeqCst), 3);
    }

    #[tokio::test]
    async fn does_not_retry_non_occ_error() {
        let calls = Arc::new(AtomicUsize::new(0));
        let calls_ref = calls.clone();
        let res: Result<(), Option<&str>> = retry_occ(
            4,
            |e| is_occ_retryable(*e),
            || {
                let c = calls_ref.clone();
                async move {
                    c.fetch_add(1, Ordering::SeqCst);
                    Err(Some("23505"))
                }
            },
        )
        .await;
        assert_eq!(res, Err(Some("23505")));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }
}
