use crate::error::{AppError, AppResult};
use chrono::{Duration, Utc};
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccessClaims {
    pub sub: Uuid,
    pub email: String,
    pub global_role: String,
    pub session_id: Uuid,
    pub exp: usize,
    pub iat: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefreshClaims {
    pub sub: Uuid,
    pub family_id: Uuid,
    pub jti: Uuid,
    pub exp: usize,
    pub iat: usize,
}

pub fn issue_access_token(
    user_id: Uuid,
    email: &str,
    global_role: &str,
    session_id: Uuid,
    secret: &str,
    ttl_seconds: i64,
) -> AppResult<String> {
    let now = Utc::now();
    let exp = (now + Duration::seconds(ttl_seconds)).timestamp() as usize;
    let claims = AccessClaims {
        sub: user_id,
        email: email.to_string(),
        global_role: global_role.to_string(),
        session_id,
        exp,
        iat: now.timestamp() as usize,
    };
    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|e| AppError::Crypto(format!("Failed to sign access token: {e}")))
}

pub fn verify_access_token(token: &str, secret: &str) -> AppResult<AccessClaims> {
    decode::<AccessClaims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &Validation::default(),
    )
    .map(|data| data.claims)
    .map_err(|e| AppError::Unauthorized(format!("Invalid or expired access token: {e}")))
}

pub fn issue_refresh_token(
    user_id: Uuid,
    family_id: Uuid,
    jti: Uuid,
    secret: &str,
    ttl_seconds: i64,
) -> AppResult<String> {
    let now = Utc::now();
    let exp = (now + Duration::seconds(ttl_seconds)).timestamp() as usize;
    let claims = RefreshClaims {
        sub: user_id,
        family_id,
        jti,
        exp,
        iat: now.timestamp() as usize,
    };
    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|e| AppError::Crypto(format!("Failed to sign refresh token: {e}")))
}

pub fn verify_refresh_token(token: &str, secret: &str) -> AppResult<RefreshClaims> {
    decode::<RefreshClaims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &Validation::default(),
    )
    .map(|data| data.claims)
    .map_err(|e| AppError::Unauthorized(format!("Invalid or expired refresh token: {e}")))
}
