use crate::{error::ApiError, extractors::AuthUser, state::AppState};
use axum::{
    extract::State,
    http::{header, HeaderMap, HeaderValue},
    response::IntoResponse,
    Json,
};
use chrono::{Duration, Utc};
use orqio_core::{
    auth::{
        issue_access_token, issue_refresh_token, verify_refresh_token,
    },
    crypto::{
        generate_random_token, hash_password, hash_token, sign_csrf_token, verify_password,
    },
    models::UserSummary,
    AppError,
};
use orqio_db::{auth_repo, queue_repo};
use serde::{Deserialize, Serialize};
use serde_json::json;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Deserialize, ToSchema)]
pub struct RegisterRequest {
    pub email: String,
    pub full_name: String,
    pub password: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct RefreshRequest {
    pub refresh_token: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ForgotPasswordRequest {
    pub email: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ResetPasswordRequest {
    pub token: String,
    pub new_password: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AuthResponse {
    pub access_token: String,
    pub refresh_token: String,
    pub csrf_token: String,
    pub user: UserSummary,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SetupStatusResponse {
    pub has_users: bool,
    pub registration_allowed: bool,
    pub simulation_mode: bool,
}

fn build_auth_cookies(
    access_token: &str,
    refresh_token: &str,
    csrf_token: &str,
    access_ttl: i64,
    refresh_ttl: i64,
    secure: bool,
) -> Vec<HeaderValue> {
    let sec = if secure { "; Secure" } else { "" };
    vec![
        HeaderValue::from_str(&format!(
            "orqio_access_token={access_token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={access_ttl}{sec}"
        ))
        .unwrap(),
        HeaderValue::from_str(&format!(
            "orqio_refresh_token={refresh_token}; HttpOnly; SameSite=Lax; Path=/api/v1/auth; Max-Age={refresh_ttl}{sec}"
        ))
        .unwrap(),
        HeaderValue::from_str(&format!(
            "orqio_csrf_token={csrf_token}; SameSite=Lax; Path=/; Max-Age={access_ttl}{sec}"
        ))
        .unwrap(),
    ]
}

fn extract_refresh_cookie(headers: &HeaderMap) -> Option<String> {
    let cookie_hdr = headers.get(header::COOKIE)?.to_str().ok()?;
    for part in cookie_hdr.split(';') {
        if let Some((k, v)) = part.trim().split_once('=') {
            if k.trim() == "orqio_refresh_token" {
                return Some(v.trim().to_string());
            }
        }
    }
    None
}

#[utoipa::path(
    get,
    path = "/auth/setup-status",
    responses((status = 200, body = SetupStatusResponse)),
    tag = "Auth"
)]
pub async fn setup_status(
    State(state): State<AppState>,
) -> Result<Json<SetupStatusResponse>, ApiError> {
    let count = auth_repo::count_users(&state.pool).await?;
    let sys = queue_repo::get_system_settings(&state.pool).await?;
    let allow_reg = sys
        .auth_settings_json
        .get("allow_registration")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    Ok(Json(SetupStatusResponse {
        has_users: count > 0,
        registration_allowed: count == 0 || allow_reg,
        simulation_mode: state.config.simulation_mode,
    }))
}

#[utoipa::path(
    post,
    path = "/auth/register",
    request_body = RegisterRequest,
    responses((status = 200, body = AuthResponse)),
    tag = "Auth"
)]
pub async fn register(
    State(state): State<AppState>,
    Json(req): Json<RegisterRequest>,
) -> Result<impl IntoResponse, ApiError> {
    let user_count = auth_repo::count_users(&state.pool).await?;
    let sys = queue_repo::get_system_settings(&state.pool).await?;
    let allow_reg = sys
        .auth_settings_json
        .get("allow_registration")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    if user_count > 0 && !allow_reg {
        return Err(ApiError(AppError::Forbidden(
            "Self-registration is disabled. Contact an administrator.".into(),
        )));
    }

    if !req.email.contains('@') || req.full_name.trim().is_empty() {
        return Err(ApiError(AppError::Validation(
            "Valid email and full_name are required".into(),
        )));
    }

    let role = if user_count == 0 {
        "super_admin"
    } else {
        "member"
    };
    let pw_hash = hash_password(&req.password)?;
    let user = auth_repo::create_user(&state.pool, &req.email, &req.full_name, &pw_hash, role).await?;

    let _ = queue_repo::write_audit_log(
        &state.pool,
        Some(user.id),
        None,
        "auth.register",
        "user",
        Some(&user.id.to_string()),
        json!({ "role": role }),
        None,
    )
    .await;

    issue_session_response(&state, user).await
}

#[utoipa::path(
    post,
    path = "/auth/login",
    request_body = LoginRequest,
    responses((status = 200, body = AuthResponse)),
    tag = "Auth"
)]
pub async fn login(
    State(state): State<AppState>,
    Json(req): Json<LoginRequest>,
) -> Result<impl IntoResponse, ApiError> {
    let user = auth_repo::find_user_by_email(&state.pool, &req.email)
        .await?
        .ok_or_else(|| ApiError(AppError::Unauthorized("Invalid email or password".into())))?;

    if !user.is_active {
        return Err(ApiError(AppError::Forbidden(
            "Account is deactivated".into(),
        )));
    }

    let valid = verify_password(&req.password, &user.password_hash)?;
    if !valid {
        return Err(ApiError(AppError::Unauthorized(
            "Invalid email or password".into(),
        )));
    }

    auth_repo::update_last_login(&state.pool, user.id).await?;
    let _ = queue_repo::write_audit_log(
        &state.pool,
        Some(user.id),
        None,
        "auth.login",
        "user",
        Some(&user.id.to_string()),
        json!({}),
        None,
    )
    .await;

    issue_session_response(&state, user).await
}

async fn issue_session_response(
    state: &AppState,
    user: auth_repo::UserRow,
) -> Result<axum::response::Response, ApiError> {
    let session_id = Uuid::new_v4();
    let family_id = Uuid::new_v4();
    let refresh_jti = Uuid::new_v4();

    let access_token = issue_access_token(
        user.id,
        &user.email,
        &user.global_role,
        session_id,
        &state.config.jwt_access_secret,
        state.config.jwt_access_ttl_seconds,
    )?;

    let refresh_token = issue_refresh_token(
        user.id,
        family_id,
        refresh_jti,
        &state.config.jwt_refresh_secret,
        state.config.jwt_refresh_ttl_seconds,
    )?;

    let refresh_hash = hash_token(&refresh_token);
    let expires_at = Utc::now() + Duration::seconds(state.config.jwt_refresh_ttl_seconds);
    auth_repo::store_refresh_token(
        &state.pool,
        refresh_jti,
        user.id,
        &refresh_hash,
        family_id,
        expires_at,
        None,
        None,
    )
    .await?;

    let csrf_token = sign_csrf_token(&state.config.csrf_secret, &session_id.to_string());
    let cookies = build_auth_cookies(
        &access_token,
        &refresh_token,
        &csrf_token,
        state.config.jwt_access_ttl_seconds,
        state.config.jwt_refresh_ttl_seconds,
        state.config.cookie_secure,
    );

    let mut resp = Json(AuthResponse {
        access_token,
        refresh_token,
        csrf_token,
        user: user.into(),
    })
    .into_response();

    for c in cookies {
        resp.headers_mut().append(header::SET_COOKIE, c);
    }
    Ok(resp)
}

#[utoipa::path(
    post,
    path = "/auth/refresh",
    request_body = RefreshRequest,
    responses((status = 200, body = AuthResponse)),
    tag = "Auth"
)]
pub async fn refresh(
    State(state): State<AppState>,
    headers: HeaderMap,
    req: Option<Json<RefreshRequest>>,
) -> Result<impl IntoResponse, ApiError> {
    let raw_refresh = req
        .and_then(|j| j.0.refresh_token)
        .or_else(|| extract_refresh_cookie(&headers))
        .ok_or_else(|| ApiError(AppError::Unauthorized("Missing refresh token".into())))?;

    let claims = verify_refresh_token(&raw_refresh, &state.config.jwt_refresh_secret)?;
    let token_hash = hash_token(&raw_refresh);
    let stored = auth_repo::find_refresh_token_by_hash(&state.pool, &token_hash)
        .await?
        .ok_or_else(|| ApiError(AppError::Unauthorized("Unknown refresh token".into())))?;

    // Refresh-token reuse detection: revoke entire token family if already revoked!
    if stored.revoked_at.is_some() {
        auth_repo::revoke_refresh_family(&state.pool, stored.family_id).await?;
        return Err(ApiError(AppError::Unauthorized(
            "Refresh token reuse detected; session family revoked".into(),
        )));
    }
    if stored.expires_at < Utc::now() {
        return Err(ApiError(AppError::Unauthorized("Refresh token expired".into())));
    }

    let user = auth_repo::find_user_by_id(&state.pool, claims.sub).await?;
    if !user.is_active {
        return Err(ApiError(AppError::Forbidden("Account is deactivated".into())));
    }

    let session_id = Uuid::new_v4();
    let new_jti = Uuid::new_v4();
    let new_refresh = issue_refresh_token(
        user.id,
        stored.family_id,
        new_jti,
        &state.config.jwt_refresh_secret,
        state.config.jwt_refresh_ttl_seconds,
    )?;
    let new_hash = hash_token(&new_refresh);
    let new_exp = Utc::now() + Duration::seconds(state.config.jwt_refresh_ttl_seconds);

    auth_repo::rotate_refresh_token(
        &state.pool,
        stored.id,
        new_jti,
        user.id,
        &new_hash,
        stored.family_id,
        new_exp,
    )
    .await?;

    let access_token = issue_access_token(
        user.id,
        &user.email,
        &user.global_role,
        session_id,
        &state.config.jwt_access_secret,
        state.config.jwt_access_ttl_seconds,
    )?;
    let csrf_token = sign_csrf_token(&state.config.csrf_secret, &session_id.to_string());
    let cookies = build_auth_cookies(
        &access_token,
        &new_refresh,
        &csrf_token,
        state.config.jwt_access_ttl_seconds,
        state.config.jwt_refresh_ttl_seconds,
        state.config.cookie_secure,
    );

    let mut resp = Json(AuthResponse {
        access_token,
        refresh_token: new_refresh,
        csrf_token,
        user: user.into(),
    })
    .into_response();
    for c in cookies {
        resp.headers_mut().append(header::SET_COOKIE, c);
    }
    Ok(resp)
}

#[utoipa::path(
    post,
    path = "/auth/logout",
    responses((status = 200, body = serde_json::Value)),
    tag = "Auth"
)]
pub async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
    req: Option<Json<RefreshRequest>>,
) -> Result<impl IntoResponse, ApiError> {
    let raw_refresh = req
        .and_then(|j| j.0.refresh_token)
        .or_else(|| extract_refresh_cookie(&headers));
    if let Some(tok) = raw_refresh {
        if let Ok(claims) = verify_refresh_token(&tok, &state.config.jwt_refresh_secret) {
            let _ = auth_repo::revoke_refresh_family(&state.pool, claims.family_id).await;
        }
    }
    let sec = if state.config.cookie_secure { "; Secure" } else { "" };
    let mut resp = Json(json!({ "ok": true })).into_response();
    for cookie in [
        format!("orqio_access_token=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0{sec}"),
        format!("orqio_refresh_token=; HttpOnly; SameSite=Lax; Path=/api/v1/auth; Max-Age=0{sec}"),
        format!("orqio_csrf_token=; SameSite=Lax; Path=/; Max-Age=0{sec}"),
    ] {
        if let Ok(val) = HeaderValue::from_str(&cookie) {
            resp.headers_mut().append(header::SET_COOKIE, val);
        }
    }
    Ok(resp)
}

#[utoipa::path(
    get,
    path = "/auth/me",
    responses((status = 200, body = UserSummary)),
    security(("bearer_auth" = [])),
    tag = "Auth"
)]
pub async fn me(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<UserSummary>, ApiError> {
    let user = auth_repo::find_user_by_id(&state.pool, auth.user_id).await?;
    Ok(Json(user.into()))
}

#[utoipa::path(
    post,
    path = "/auth/forgot-password",
    request_body = ForgotPasswordRequest,
    responses((status = 200, body = serde_json::Value)),
    tag = "Auth"
)]
pub async fn forgot_password(
    State(state): State<AppState>,
    Json(req): Json<ForgotPasswordRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    if let Some(user) = auth_repo::find_user_by_email(&state.pool, &req.email).await? {
        let raw_token = generate_random_token(32);
        let token_hash = hash_token(&raw_token);
        let expires = Utc::now() + Duration::hours(1);
        auth_repo::create_password_reset_token(&state.pool, user.id, &token_hash, expires).await?;
        let _ = queue_repo::write_audit_log(
            &state.pool,
            Some(user.id),
            None,
            "auth.forgot_password",
            "user",
            Some(&user.id.to_string()),
            json!({ "reset_requested": true }),
            None,
        )
        .await;
        if state.config.simulation_mode && state.config.app_env != "production" {
            return Ok(Json(json!({
                "ok": true,
                "message": "If an account exists, a password reset link has been generated.",
                "simulation_reset_token": raw_token
            })));
        }
    }

    Ok(Json(json!({
        "ok": true,
        "message": "If an account exists, a password reset link has been generated."
    })))
}

#[utoipa::path(
    post,
    path = "/auth/reset-password",
    request_body = ResetPasswordRequest,
    responses((status = 200, body = serde_json::Value)),
    tag = "Auth"
)]
pub async fn reset_password(
    State(state): State<AppState>,
    Json(req): Json<ResetPasswordRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let pw_hash = hash_password(&req.new_password)?;
    let token_hash = hash_token(&req.token);
    auth_repo::consume_password_reset_token(&state.pool, &token_hash, &pw_hash).await?;
    Ok(Json(json!({ "ok": true })))
}
