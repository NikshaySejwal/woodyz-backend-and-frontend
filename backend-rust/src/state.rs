use crate::{
    config::AppConfig, crypto::FieldCipher, dao::Dao, db::DbPool, email::EmailClient,
    storage::StorageClient,
};

#[derive(Clone)]
pub struct AppState {
    pub config: AppConfig,
    pub cipher: FieldCipher,
    pub dao: Dao,
    /// Temporary Postgres handle for routes not yet migrated to `dao` (PR #12/#13).
    pub db: DbPool,
    pub email: EmailClient,
    pub storage: StorageClient,
}

impl AppState {
    pub fn new(config: AppConfig, dao: Dao) -> Result<Self, crate::crypto::CryptoError> {
        let db = dao.postgres_pool().cloned().unwrap_or_else(|| {
            let pool = sqlx::postgres::PgPoolOptions::new()
                .connect_lazy("postgres://unused:unused@127.0.0.1:5432/unused")
                .expect("valid lazy placeholder URI");
            DbPool::from_static(pool)
        });
        Self::new_with_db(config, dao, db)
    }

    pub fn new_with_db(
        config: AppConfig,
        dao: Dao,
        db: DbPool,
    ) -> Result<Self, crate::crypto::CryptoError> {
        let cipher = FieldCipher::new(&config.support_encryption_key)?;
        let email = EmailClient::new(
            config.sendgrid_api_key.clone(),
            config.email_from.clone(),
            config.frontend_origin.clone(),
        );
        let storage = StorageClient::new(config.s3_bucket.clone(), config.s3_key_prefix.clone());
        Ok(Self {
            config,
            cipher,
            dao,
            db,
            email,
            storage,
        })
    }
}
