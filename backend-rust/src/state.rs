use crate::{
    config::AppConfig, crypto::FieldCipher, dao::Dao, email::EmailClient, storage::StorageClient,
};

#[derive(Clone)]
pub struct AppState {
    pub config: AppConfig,
    pub cipher: FieldCipher,
    pub dao: Dao,
    pub email: EmailClient,
    pub storage: StorageClient,
}

impl AppState {
    pub fn new(config: AppConfig, dao: Dao) -> Result<Self, crate::crypto::CryptoError> {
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
            email,
            storage,
        })
    }
}
