use crate::{config::AppConfig, crypto::FieldCipher, db::DbPool};

#[derive(Clone)]
pub struct AppState {
    pub config: AppConfig,
    pub cipher: FieldCipher,
    pub db: DbPool,
}

impl AppState {
    pub fn new(config: AppConfig, db: DbPool) -> Result<Self, crate::crypto::CryptoError> {
        let cipher = FieldCipher::new(&config.support_encryption_key)?;
        Ok(Self { config, cipher, db })
    }
}
