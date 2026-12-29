use std::time::Duration;

use reqwest::Client;
use serde_json::json;
use thiserror::Error;

const SENDGRID_ENDPOINT: &str = "https://api.sendgrid.com/v3/mail/send";

#[derive(Debug, Clone)]
pub struct EmailClient {
    http: Client,
    api_key: Option<String>,
    from_address: String,
    frontend_origin: String,
}

#[derive(Debug, Error)]
pub enum EmailError {
    #[error("email delivery is not configured")]
    NotConfigured,
    #[error("email delivery failed")]
    SendFailed,
}

impl EmailClient {
    pub fn new(api_key: Option<String>, from_address: String, frontend_origin: String) -> Self {
        let http = Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(20))
            .build()
            .expect("reqwest client builder");
        Self {
            http,
            api_key,
            from_address,
            frontend_origin: frontend_origin.trim_end_matches('/').to_string(),
        }
    }

    pub async fn send_plain_text(
        &self,
        to_email: &str,
        subject: &str,
        body: &str,
    ) -> Result<(), EmailError> {
        let key = self.api_key.as_deref().ok_or(EmailError::NotConfigured)?;
        let payload = json!({
            "personalizations": [{ "to": [{ "email": to_email }] }],
            "from": { "email": self.from_address },
            "subject": subject,
            "content": [{ "type": "text/plain", "value": body }]
        });
        let resp = self
            .http
            .post(SENDGRID_ENDPOINT)
            .bearer_auth(key)
            .json(&payload)
            .send()
            .await
            .map_err(|e| {
                tracing::error!(error = %e, "sendgrid request failed");
                EmailError::SendFailed
            })?;
        if !resp.status().is_success() {
            tracing::error!(status = %resp.status(), "sendgrid returned non-2xx");
            return Err(EmailError::SendFailed);
        }
        Ok(())
    }

    pub async fn send_password_reset_email(
        &self,
        to_email: &str,
        raw_token: &str,
    ) -> Result<(), EmailError> {
        let reset_url = format!(
            "{}/auth/reset-password?token={}",
            self.frontend_origin, raw_token
        );
        let body = format!(
            "Use this link to reset your WOODYZ password. The link expires in 30 minutes and can be used once:\n\n{reset_url}\n\nIf you did not request this, ignore this email."
        );
        self.send_plain_text(to_email, "Reset your WOODYZ password", &body)
            .await
    }

    pub async fn send_order_confirmation_email(&self, to_email: &str, order_id: i64) {
        let body = format!(
            "Thank you for your order! Your order ID is: #{order_id}\n\nWe are currently preparing your handcrafted treasures for shipment.\n\nHappy Playing,\nThe Woodyz Team"
        );
        if let Err(err) = self
            .send_plain_text(to_email, "Order Confirmation - Woodyz Eco-Toys", &body)
            .await
        {
            tracing::error!(order_id, %err, "order confirmation email failed");
        }
    }
}
