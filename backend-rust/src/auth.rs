use axum::http::{header, HeaderMap};
use chrono::Utc;
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use thiserror::Error;

use crate::{error::ApiError, state::AppState};

pub const AUTH_COOKIE_NAME: &str = "woodyz_auth";
const DEFAULT_BCRYPT_COST: u32 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Role {
    User,
    Admin,
    SuperAdmin,
    Inventory,
    Sales,
    Finance,
    Manufacturing,
    ReadOnly,
}

impl Role {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_uppercase().as_str() {
            "USER" => Some(Self::User),
            "ADMIN" => Some(Self::Admin),
            "SUPER_ADMIN" => Some(Self::SuperAdmin),
            "INVENTORY" => Some(Self::Inventory),
            "SALES" => Some(Self::Sales),
            "FINANCE" => Some(Self::Finance),
            "MANUFACTURING" => Some(Self::Manufacturing),
            "READ_ONLY" => Some(Self::ReadOnly),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::User => "USER",
            Self::Admin => "ADMIN",
            Self::SuperAdmin => "SUPER_ADMIN",
            Self::Inventory => "INVENTORY",
            Self::Sales => "SALES",
            Self::Finance => "FINANCE",
            Self::Manufacturing => "MANUFACTURING",
            Self::ReadOnly => "READ_ONLY",
        }
    }

    pub fn is_admin(self) -> bool {
        matches!(self, Self::Admin | Self::SuperAdmin)
    }

    pub fn has_any(self, allowed: &[Role]) -> bool {
        allowed.contains(&self)
    }
}

/// Authenticated user identity resolved from the database after JWT verification.
#[derive(Debug, Clone)]
pub struct AuthUser {
    pub id: i64,
    pub username: String,
    pub role: Role,
}

impl AuthUser {
    pub fn require_any(&self, allowed: &[Role]) -> Result<(), ApiError> {
        if self.role.has_any(allowed) {
            Ok(())
        } else {
            Err(ApiError::Forbidden("insufficient permissions".to_string()))
        }
    }

    pub fn require_admin(&self) -> Result<(), ApiError> {
        self.require_any(&[Role::Admin, Role::SuperAdmin])
    }

    pub fn require_owner_or_admin(&self, owner_user_id: Option<i64>) -> Result<(), ApiError> {
        if self.role.is_admin() || owner_user_id == Some(self.id) {
            Ok(())
        } else {
            Err(ApiError::Forbidden("insufficient permissions".to_string()))
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JwtClaims {
    pub sub: String,
    pub iat: usize,
    pub exp: usize,
}

#[derive(Debug, Error)]
pub enum AuthError {
    #[error("invalid or expired token")]
    InvalidToken,
    #[error("password hashing failed")]
    PasswordHash,
}

/// Signs an HS512 JWT matching Java's `JwtTokenProvider`.
pub fn sign_jwt(username: &str, secret: &str, expiration_ms: i64) -> Result<String, AuthError> {
    let now = Utc::now().timestamp();
    let exp_secs = (expiration_ms / 1000).max(1);
    let claims = JwtClaims {
        sub: username.to_string(),
        iat: now.max(0) as usize,
        exp: (now + exp_secs).max(0) as usize,
    };
    encode(
        &Header::new(Algorithm::HS512),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|_| AuthError::InvalidToken)
}

/// Verifies an HS512 JWT strictly rejecting any other algorithm (e.g. `none` or `HS256`).
pub fn verify_jwt(token: &str, secret: &str) -> Result<JwtClaims, AuthError> {
    let mut validation = Validation::new(Algorithm::HS512);
    validation.validate_exp = true;
    validation.required_spec_claims.insert("sub".to_string());
    let data = decode::<JwtClaims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &validation,
    )
    .map_err(|_| AuthError::InvalidToken)?;
    Ok(data.claims)
}

pub fn hash_password(plaintext: &str) -> Result<String, AuthError> {
    bcrypt::hash(plaintext, DEFAULT_BCRYPT_COST).map_err(|_| AuthError::PasswordHash)
}

pub fn verify_password(plaintext: &str, hash: &str) -> bool {
    bcrypt::verify(plaintext, hash).unwrap_or(false)
}

/// Extracts JWT from `Authorization: Bearer <token>` first, then falls back to `woodyz_auth` cookie.
pub fn extract_token(headers: &HeaderMap) -> Option<String> {
    if let Some(auth) = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
    {
        if let Some(token) = auth.strip_prefix("Bearer ").map(str::trim) {
            if !token.is_empty() {
                return Some(token.to_string());
            }
        }
    }
    for cookie_hdr in headers.get_all(header::COOKIE) {
        let Ok(raw) = cookie_hdr.to_str() else {
            continue;
        };
        for pair in raw.split(';') {
            if let Some((name, val)) = pair.trim().split_once('=') {
                if name.trim() == AUTH_COOKIE_NAME && !val.trim().is_empty() {
                    return Some(val.trim().to_string());
                }
            }
        }
    }
    None
}

/// Verifies the request's HS512 JWT and resolves the active user row from the DB.
/// Rejects missing/invalid/expired tokens (`401`) and blacklisted users (`403`).
pub async fn resolve_auth_user(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<AuthUser, ApiError> {
    let token =
        extract_token(headers).ok_or_else(|| ApiError::Unauthorized("Unauthorized".to_string()))?;
    let claims = verify_jwt(&token, &state.config.jwt_secret)
        .map_err(|_| ApiError::Unauthorized("Invalid or expired token".to_string()))?;
    let pool = state.db.get().await.map_err(|_| ApiError::Internal)?;
    let row = sqlx::query("SELECT id, username, role, blacklisted FROM users WHERE username = $1")
        .bind(&claims.sub)
        .fetch_optional(&pool)
        .await
        .map_err(|_| ApiError::Internal)?
        .ok_or_else(|| ApiError::Unauthorized("Unauthorized".to_string()))?;

    let blacklisted: bool = row.get("blacklisted");
    if blacklisted {
        return Err(ApiError::Forbidden("Account is disabled".to_string()));
    }
    let role_str: String = row.get("role");
    let role = Role::parse(&role_str)
        .ok_or_else(|| ApiError::Forbidden("Invalid account role".to_string()))?;

    Ok(AuthUser {
        id: row.get("id"),
        username: row.get("username"),
        role,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    const SECRET: &str = "0123456789abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn jwt_hs512_roundtrip_and_rejects_wrong_secret_or_alg() {
        let token = sign_jwt("alice", SECRET, 3_600_000).unwrap();
        let claims = verify_jwt(&token, SECRET).unwrap();
        assert_eq!(claims.sub, "alice");
        assert!(verify_jwt(&token, "wrong-secret-wrong-secret-wrong-secret-123456").is_err());

        let hs256_token = encode(
            &Header::new(Algorithm::HS256),
            &claims,
            &EncodingKey::from_secret(SECRET.as_bytes()),
        )
        .unwrap();
        assert!(verify_jwt(&hs256_token, SECRET).is_err());
    }

    #[test]
    fn jwt_rejects_expired_token() {
        let expired_claims = JwtClaims {
            sub: "alice".to_string(),
            iat: 1,
            exp: 2,
        };
        let token = encode(
            &Header::new(Algorithm::HS512),
            &expired_claims,
            &EncodingKey::from_secret(SECRET.as_bytes()),
        )
        .unwrap();
        assert!(verify_jwt(&token, SECRET).is_err());
    }

    #[test]
    fn bcrypt_hash_and_verify() {
        let hashed = hash_password("StrongP@ss123!").unwrap();
        assert!(verify_password("StrongP@ss123!", &hashed));
        assert!(!verify_password("WrongPassword", &hashed));
    }

    #[test]
    fn roles_and_ownership_checks() {
        assert_eq!(Role::parse("super_admin"), Some(Role::SuperAdmin));
        assert_eq!(Role::parse("unknown"), None);

        let user = AuthUser {
            id: 7,
            username: "bob".to_string(),
            role: Role::User,
        };
        assert!(user.require_admin().is_err());
        assert!(user.require_owner_or_admin(Some(7)).is_ok());
        assert!(user.require_owner_or_admin(Some(8)).is_err());

        let finance = AuthUser {
            id: 9,
            username: "fin".to_string(),
            role: Role::Finance,
        };
        assert!(finance.require_any(&[Role::Admin, Role::Finance]).is_ok());
        assert!(finance
            .require_any(&[Role::Admin, Role::Inventory])
            .is_err());
    }

    #[test]
    fn extracts_bearer_then_cookie() {
        let mut h = HeaderMap::new();
        h.insert(
            header::COOKIE,
            HeaderValue::from_static("foo=1; woodyz_auth=cookie-tok; bar=2"),
        );
        assert_eq!(extract_token(&h).as_deref(), Some("cookie-tok"));

        h.insert(
            header::AUTHORIZATION,
            HeaderValue::from_static("Bearer header-tok"),
        );
        assert_eq!(extract_token(&h).as_deref(), Some("header-tok"));
    }
}
