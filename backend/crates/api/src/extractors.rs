use crate::{error::ApiError, state::AppState};
use axum::{
    extract::FromRequestParts,
    http::{header, request::Parts, Method},
};
use orqio_core::{
    auth::verify_access_token,
    crypto::verify_csrf_token,
    AppError, AppResult,
};
use orqio_db::profile_repo;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct AuthUser {
    pub user_id: Uuid,
    pub email: String,
    pub global_role: String,
    pub session_id: Uuid,
    pub ip_address: Option<String>,
}

impl AuthUser {
    pub fn require_global_admin(&self) -> AppResult<()> {
        if self.global_role == "super_admin" || self.global_role == "admin" {
            Ok(())
        } else {
            Err(AppError::Forbidden(
                "Global administrator privileges required".into(),
            ))
        }
    }

    pub async fn require_profile_access(
        &self,
        state: &AppState,
        profile_id: Uuid,
        min_role: &str,
    ) -> AppResult<String> {
        let role = profile_repo::check_user_profile_role(
            &state.pool,
            self.user_id,
            &self.global_role,
            profile_id,
        )
        .await?;
        let rank = |r: &str| match r {
            "owner" => 4,
            "admin" => 3,
            "operator" => 2,
            "viewer" => 1,
            _ => 0,
        };
        if rank(&role) < rank(min_role) {
            return Err(AppError::Forbidden(format!(
                "Profile role '{role}' lacks required '{min_role}' permission"
            )));
        }
        Ok(role)
    }
}

fn extract_cookie(headers: &axum::http::HeaderMap, name: &str) -> Option<String> {
    let cookie_hdr = headers.get(header::COOKIE)?.to_str().ok()?;
    for part in cookie_hdr.split(';') {
        let trimmed = part.trim();
        if let Some((k, v)) = trimmed.split_once('=') {
            if k.trim() == name {
                return Some(v.trim().to_string());
            }
        }
    }
    None
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let bearer = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.strip_prefix("Bearer "))
            .map(ToString::to_string);

        let (token, from_cookie) = if let Some(tok) = bearer {
            (tok, false)
        } else if let Some(cookie_tok) = extract_cookie(&parts.headers, "orqio_access_token") {
            (cookie_tok, true)
        } else {
            return Err(ApiError(AppError::Unauthorized(
                "Missing authentication token".into(),
            )));
        };

        let claims = verify_access_token(&token, &state.config.jwt_access_secret)
            .map_err(ApiError)?;

        // Enforce CSRF check on state-changing requests authenticated via cookie
        if from_cookie
            && !matches!(
                parts.method,
                Method::GET | Method::HEAD | Method::OPTIONS
            )
        {
            let csrf_hdr = parts
                .headers
                .get("x-csrf-token")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("");
            if !verify_csrf_token(
                &state.config.csrf_secret,
                &claims.session_id.to_string(),
                csrf_hdr,
            ) {
                return Err(ApiError(AppError::Forbidden(
                    "Invalid or missing CSRF token".into(),
                )));
            }
        }

        let ip = parts
            .headers
            .get("x-forwarded-for")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.split(',').next())
            .map(|s| s.trim().to_string());

        Ok(AuthUser {
            user_id: claims.sub,
            email: claims.email,
            global_role: claims.global_role,
            session_id: claims.session_id,
            ip_address: ip,
        })
    }
}
