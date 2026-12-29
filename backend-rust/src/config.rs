use thiserror::Error;

const MIN_SECRET_BYTES: usize = 32;

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub jwt_secret: String,
    pub jwt_expiration_ms: i64,
    pub support_encryption_key: String,
    pub frontend_origin: String,
    pub cors_allow_http_localhost: bool,
    pub origin_verify_secret: Option<String>,
    pub commerce_enabled: bool,
    pub sendgrid_api_key: Option<String>,
    pub email_from: String,
    pub audit_retention_days: i64,
    pub rate_limit_enabled: bool,
    pub s3_bucket: Option<String>,
    pub s3_key_prefix: String,
    pub stripe_webhook_secret: Option<String>,
    pub company_gst_state_code: Option<String>,
    pub company_gstin: Option<String>,
    pub company_billing_address: Option<String>,
    pub db_backend: String,
    pub dynamodb_table: Option<String>,
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("missing required configuration: {0}")]
    Missing(&'static str),
    #[error("{0} must be at least {MIN_SECRET_BYTES} bytes")]
    SecretTooShort(&'static str),
    #[error("invalid value for {0}")]
    Invalid(&'static str),
}

impl AppConfig {
    pub fn from_env() -> Result<Self, ConfigError> {
        let jwt_secret = required_secret("APP_JWT_SECRET")?;
        let support_encryption_key = required_secret("SUPPORT_ENCRYPTION_KEY")?;
        let frontend_origin =
            std::env::var("FRONTEND_ORIGIN").unwrap_or_else(|_| "https://woodyz.in".to_string());
        if frontend_origin.trim().is_empty() || frontend_origin.trim() == "*" {
            return Err(ConfigError::Invalid("FRONTEND_ORIGIN"));
        }

        let jwt_expiration_ms = std::env::var("APP_JWT_EXPIRATION_MS")
            .ok()
            .map(|v| {
                v.parse::<i64>()
                    .map_err(|_| ConfigError::Invalid("APP_JWT_EXPIRATION_MS"))
            })
            .transpose()?
            .unwrap_or(3_600_000);

        let audit_retention_days = std::env::var("APP_AUDIT_RETENTION_DAYS")
            .ok()
            .map(|v| {
                v.parse::<i64>()
                    .map_err(|_| ConfigError::Invalid("APP_AUDIT_RETENTION_DAYS"))
            })
            .transpose()?
            .unwrap_or(365);

        Ok(Self {
            jwt_secret,
            jwt_expiration_ms,
            support_encryption_key,
            frontend_origin: frontend_origin.trim().to_string(),
            cors_allow_http_localhost: parse_bool("APP_CORS_ALLOW_HTTP_LOCALHOST", false),
            origin_verify_secret: non_empty("ORIGIN_VERIFY_SECRET"),
            commerce_enabled: parse_bool("APP_COMMERCE_ENABLED", false),
            sendgrid_api_key: non_empty("SENDGRID_API_KEY"),
            email_from: non_empty("EMAIL_FROM").unwrap_or_else(|| "noreply@woodyz.in".to_string()),
            audit_retention_days,
            rate_limit_enabled: parse_bool("APP_RATE_LIMIT_ENABLED", true),
            s3_bucket: non_empty("S3_BUCKET"),
            s3_key_prefix: non_empty("S3_KEY_PREFIX").unwrap_or_else(|| "uploads".to_string()),
            stripe_webhook_secret: non_empty("STRIPE_WEBHOOK_SECRET"),
            company_gst_state_code: non_empty("APP_COMPANY_GST_STATE_CODE"),
            company_gstin: non_empty("APP_COMPANY_GSTIN"),
            company_billing_address: non_empty("APP_COMPANY_BILLING_ADDRESS"),
            db_backend: non_empty("DB_BACKEND").unwrap_or_else(|| "dynamodb".to_string()),
            dynamodb_table: non_empty("DYNAMODB_TABLE"),
        })
    }
}

fn required_secret(name: &'static str) -> Result<String, ConfigError> {
    validate_secret(name, non_empty(name))
}

fn validate_secret(name: &'static str, value: Option<String>) -> Result<String, ConfigError> {
    let val = value.ok_or(ConfigError::Missing(name))?;
    if val.len() < MIN_SECRET_BYTES {
        return Err(ConfigError::SecretTooShort(name));
    }
    Ok(val)
}

fn non_empty(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.trim().is_empty())
}

fn parse_bool(name: &str, default: bool) -> bool {
    match std::env::var(name).ok().as_deref() {
        Some("true") | Some("1") | Some("TRUE") => true,
        Some("false") | Some("0") | Some("FALSE") => false,
        _ => default,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_missing_and_short_secrets() {
        assert!(matches!(
            validate_secret("APP_JWT_SECRET", None),
            Err(ConfigError::Missing("APP_JWT_SECRET"))
        ));
        assert!(matches!(
            validate_secret("APP_JWT_SECRET", Some("short".to_string())),
            Err(ConfigError::SecretTooShort("APP_JWT_SECRET"))
        ));
        let valid = "0123456789abcdef0123456789abcdef".to_string();
        assert_eq!(
            validate_secret("APP_JWT_SECRET", Some(valid.clone())).unwrap(),
            valid
        );
    }
}
