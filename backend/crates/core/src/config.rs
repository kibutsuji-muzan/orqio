use crate::error::{AppError, AppResult};
use std::env;

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub app_env: String,
    pub simulation_mode: bool,
    pub public_app_url: String,
    pub api_public_url: String,
    pub database_url: String,
    pub api_host: String,
    pub api_port: u16,
    pub encryption_master_key: [u8; 32],
    pub jwt_access_secret: String,
    pub jwt_refresh_secret: String,
    pub jwt_access_ttl_seconds: i64,
    pub jwt_refresh_ttl_seconds: i64,
    pub csrf_secret: String,
    pub cookie_secure: bool,
    pub google_oauth_client_id: Option<String>,
    pub google_oauth_client_secret: Option<String>,
    pub google_oauth_redirect_uri: String,
    pub worker_concurrency: usize,
    pub worker_poll_interval_ms: u64,
    pub worker_default_profile_concurrency: i64,
    pub worker_default_provider_rps: u32,
}

impl AppConfig {
    pub fn from_env() -> AppResult<Self> {
        let _ = dotenvy::dotenv();

        let database_url = env::var("DATABASE_URL")
            .map_err(|_| AppError::Config("DATABASE_URL must be set".into()))?;
        let key_hex = env::var("ENCRYPTION_MASTER_KEY")
            .map_err(|_| AppError::Config("ENCRYPTION_MASTER_KEY must be set".into()))?;
        let encryption_master_key = parse_master_key(&key_hex)?;

        let jwt_access_secret = env::var("JWT_ACCESS_SECRET")
            .map_err(|_| AppError::Config("JWT_ACCESS_SECRET must be set".into()))?;
        let jwt_refresh_secret = env::var("JWT_REFRESH_SECRET")
            .map_err(|_| AppError::Config("JWT_REFRESH_SECRET must be set".into()))?;
        if jwt_access_secret.len() < 32 || jwt_refresh_secret.len() < 32 {
            return Err(AppError::Config(
                "JWT_ACCESS_SECRET and JWT_REFRESH_SECRET must be at least 32 characters".into(),
            ));
        }

        let csrf_secret = env::var("CSRF_SECRET").unwrap_or_else(|_| jwt_access_secret.clone());
        let app_env = env::var("APP_ENV").unwrap_or_else(|_| "development".into());
        let simulation_mode = env::var("SIMULATION_MODE")
            .map(|v| v == "true" || v == "1")
            .unwrap_or(false);

        Ok(Self {
            app_env,
            simulation_mode,
            public_app_url: env::var("PUBLIC_APP_URL")
                .unwrap_or_else(|_| "http://localhost:3000".into()),
            api_public_url: env::var("API_PUBLIC_URL")
                .unwrap_or_else(|_| "http://localhost:8080".into()),
            database_url,
            api_host: env::var("API_HOST").unwrap_or_else(|_| "0.0.0.0".into()),
            api_port: env::var("API_PORT")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(8080),
            encryption_master_key,
            jwt_access_secret,
            jwt_refresh_secret,
            jwt_access_ttl_seconds: env::var("JWT_ACCESS_TTL_SECONDS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(900),
            jwt_refresh_ttl_seconds: env::var("JWT_REFRESH_TTL_SECONDS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(2_592_000),
            csrf_secret,
            cookie_secure: env::var("COOKIE_SECURE")
                .map(|v| v == "true" || v == "1")
                .unwrap_or(false),
            google_oauth_client_id: env::var("GOOGLE_OAUTH_CLIENT_ID")
                .ok()
                .filter(|s| !s.is_empty()),
            google_oauth_client_secret: env::var("GOOGLE_OAUTH_CLIENT_SECRET")
                .ok()
                .filter(|s| !s.is_empty()),
            google_oauth_redirect_uri: env::var("GOOGLE_OAUTH_REDIRECT_URI").unwrap_or_else(|_| {
                "http://localhost:8080/api/v1/integrations/email/google/callback".into()
            }),
            worker_concurrency: env::var("WORKER_CONCURRENCY")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(8),
            worker_poll_interval_ms: env::var("WORKER_POLL_INTERVAL_MS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(1000),
            worker_default_profile_concurrency: env::var("WORKER_DEFAULT_PROFILE_CONCURRENCY")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(4),
            worker_default_provider_rps: env::var("WORKER_DEFAULT_PROVIDER_RPS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(10),
        })
    }
}

pub fn parse_master_key(hex_str: &str) -> AppResult<[u8; 32]> {
    let bytes = hex::decode(hex_str.trim())
        .map_err(|_| AppError::Config("ENCRYPTION_MASTER_KEY must be valid 64-char hex".into()))?;
    if bytes.len() != 32 {
        return Err(AppError::Config(
            "ENCRYPTION_MASTER_KEY must decode to exactly 32 bytes (64 hex characters)".into(),
        ));
    }
    let mut key = [0u8; 32];
    key.copy_from_slice(&bytes);
    Ok(key)
}
