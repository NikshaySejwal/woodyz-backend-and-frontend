pub mod dynamo_client;
pub mod erp;
pub mod manufacturing;
pub mod models;
pub mod storefront;
pub mod users;

use crate::db::DbPool;
use crate::error::ApiError;
use dynamo_client::{DynamoClient, DynamoError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DbBackend {
    DynamoDb,
    Postgres,
}

impl DbBackend {
    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "dynamodb" | "dynamo" | "ddb" => Ok(Self::DynamoDb),
            "postgres" | "postgresql" | "pg" | "dsql" => Ok(Self::Postgres),
            other => Err(format!(
                "unsupported DB_BACKEND '{other}' (expected 'dynamodb' or 'postgres')"
            )),
        }
    }

    pub fn from_env() -> Result<Self, String> {
        match std::env::var("DB_BACKEND") {
            Ok(val) if !val.trim().is_empty() => Self::parse(&val),
            _ => Ok(Self::DynamoDb),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::DynamoDb => "dynamodb",
            Self::Postgres => "postgres",
        }
    }
}

/// Runtime-switchable database access layer selected by `DB_BACKEND=dynamodb|postgres`.
#[derive(Clone)]
pub enum Dao {
    Dynamo(DynamoClient),
    Postgres(DbPool),
}

impl Dao {
    pub fn backend(&self) -> DbBackend {
        match self {
            Self::Dynamo(_) => DbBackend::DynamoDb,
            Self::Postgres(_) => DbBackend::Postgres,
        }
    }

    pub fn dynamo_disabled() -> Self {
        Self::Dynamo(DynamoClient::disabled())
    }

    pub async fn from_env() -> Result<Self, String> {
        match DbBackend::from_env()? {
            DbBackend::DynamoDb => Ok(Self::Dynamo(
                DynamoClient::from_env().map_err(|e| e.to_string())?,
            )),
            DbBackend::Postgres => {
                let pool = DbPool::from_env().await.map_err(|e| e.to_string())?;
                Ok(Self::Postgres(pool))
            }
        }
    }

    pub fn postgres_pool(&self) -> Option<&DbPool> {
        match self {
            Self::Postgres(pool) => Some(pool),
            Self::Dynamo(_) => None,
        }
    }

    pub async fn ping(&self) -> bool {
        match self {
            Self::Dynamo(ddb) => ddb.ping().await,
            Self::Postgres(db) => match db.get().await {
                Ok(pool) => sqlx::query_scalar::<_, i32>("SELECT 1")
                    .fetch_one(&pool)
                    .await
                    .is_ok(),
                Err(_) => false,
            },
        }
    }
}

pub fn map_dynamo_err(err: DynamoError) -> ApiError {
    tracing::error!(error = %err, "dynamodb operation failed");
    match err {
        DynamoError::Unavailable => ApiError::ServiceUnavailable,
        _ => ApiError::Internal,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_db_backend_flag() {
        assert_eq!(DbBackend::parse("dynamodb").unwrap(), DbBackend::DynamoDb);
        assert_eq!(DbBackend::parse("DDB").unwrap(), DbBackend::DynamoDb);
        assert_eq!(DbBackend::parse("postgres").unwrap(), DbBackend::Postgres);
        assert_eq!(DbBackend::parse("dsql").unwrap(), DbBackend::Postgres);
        assert!(DbBackend::parse("oracle").is_err());
    }
}
