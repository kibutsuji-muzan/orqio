use crate::{error::ApiError, extractors::AuthUser, state::AppState};
use axum::{
    extract::{Path, Query, State},
    Json,
};
use orqio_core::{
    crypto::hash_password,
    models::{MessageDto, MessageJobDto, UserSummary},
};
use orqio_db::{
    auth_repo,
    queue_repo::{
        self, AuditLogDto, GlobalMetricsDto, ProfileMetricsDto, SystemSettingsDto,
        WorkerHeartbeatDto,
    },
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use utoipa::ToSchema;
use uuid::Uuid;

const ALLOWED_SYSTEM_SECRET_KEYS: &[&str] = &[
    "google_oauth_client_secret",
    "google_places_api_key",
];

#[derive(Debug, Serialize, ToSchema)]
pub struct SystemHealthResponse {
    pub status: String,
    pub database_ok: bool,
    pub simulation_mode: bool,
    pub uptime_seconds: i64,
    pub workers: Vec<WorkerHeartbeatDto>,
}

#[derive(Debug, Deserialize)]
pub struct DaysQuery {
    pub days: Option<i32>,
}

#[derive(Debug, Deserialize)]
pub struct MessagesQuery {
    pub channel: Option<String>,
    pub contact_id: Option<Uuid>,
    pub limit: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct JobsQuery {
    pub status: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SystemSettingsResponse {
    #[serde(flatten)]
    pub settings: SystemSettingsDto,
    pub configured_secrets: Vec<String>,
    pub default_google_oauth_redirect_uri: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateSystemSettingsRequest {
    pub app_name: Option<String>,
    pub public_url: Option<String>,
    pub default_timezone: Option<String>,
    pub default_locale: Option<String>,
    pub default_email_provider: Option<String>,
    pub rate_limits_json: Option<Value>,
    pub auth_settings_json: Option<Value>,
    pub provider_config_json: Option<Value>,
    pub provider_secrets: Option<HashMap<String, String>>,
    pub clear_secrets: Option<Vec<String>>,
    pub data_retention_days: Option<i32>,
    pub backup_settings_json: Option<Value>,
    pub maintenance_mode: Option<bool>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AdminCreateUserRequest {
    pub email: String,
    pub full_name: String,
    pub password: String,
    #[serde(default = "default_member")]
    pub global_role: String,
}
fn default_member() -> String {
    "member".into()
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AdminUpdateUserRequest {
    pub full_name: Option<String>,
    pub global_role: Option<String>,
    pub is_active: Option<bool>,
}

#[utoipa::path(
    get,
    path = "/system/health",
    responses((status = 200, body = SystemHealthResponse)),
    tag = "System"
)]
pub async fn health(State(state): State<AppState>) -> Result<Json<SystemHealthResponse>, ApiError> {
    let db_ok = sqlx::query("SELECT 1").execute(&state.pool).await.is_ok();
    let workers = queue_repo::list_worker_heartbeats(&state.pool)
        .await
        .unwrap_or_default()
        .into_iter()
        .enumerate()
        .map(|(idx, mut w)| {
            // Avoid leaking internal hostnames on the unauthenticated health endpoint.
            w.hostname = format!("worker-{}", idx + 1);
            w
        })
        .collect();
    let uptime = (chrono::Utc::now() - state.started_at).num_seconds();
    Ok(Json(SystemHealthResponse {
        status: if db_ok { "ok".into() } else { "degraded".into() },
        database_ok: db_ok,
        simulation_mode: state.config.simulation_mode,
        uptime_seconds: uptime,
        workers,
    }))
}

#[utoipa::path(
    get,
    path = "/system/metrics",
    responses((status = 200, body = GlobalMetricsDto)),
    security(("bearer_auth" = [])),
    tag = "System"
)]
pub async fn global_metrics(
    State(state): State<AppState>,
    auth: AuthUser,
    Query(q): Query<DaysQuery>,
) -> Result<Json<GlobalMetricsDto>, ApiError> {
    auth.require_global_admin()?;
    let metrics = queue_repo::get_global_metrics(&state.pool, q.days.unwrap_or(14)).await?;
    Ok(Json(metrics))
}

#[utoipa::path(
    get,
    path = "/profiles/{id}/metrics",
    params(("id" = Uuid, Path, description = "Profile ID")),
    responses((status = 200, body = ProfileMetricsDto)),
    security(("bearer_auth" = [])),
    tag = "System"
)]
pub async fn profile_metrics(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Query(q): Query<DaysQuery>,
) -> Result<Json<ProfileMetricsDto>, ApiError> {
    auth.require_profile_access(&state, id, "viewer").await?;
    let metrics = queue_repo::get_profile_metrics(&state.pool, id, q.days.unwrap_or(14)).await?;
    Ok(Json(metrics))
}

#[utoipa::path(
    get,
    path = "/system/activity",
    responses((status = 200, body = [AuditLogDto])),
    security(("bearer_auth" = [])),
    tag = "System"
)]
pub async fn system_activity(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<Vec<AuditLogDto>>, ApiError> {
    auth.require_global_admin()?;
    Ok(Json(queue_repo::list_audit_logs(&state.pool, None, 150).await?))
}

#[utoipa::path(
    get,
    path = "/system/jobs",
    responses((status = 200, body = [MessageJobDto])),
    security(("bearer_auth" = [])),
    tag = "System"
)]
pub async fn global_jobs(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<Vec<MessageJobDto>>, ApiError> {
    auth.require_global_admin()?;
    Ok(Json(queue_repo::list_global_jobs(&state.pool, 200).await?))
}

#[utoipa::path(
    get,
    path = "/profiles/{id}/jobs",
    params(("id" = Uuid, Path, description = "Profile ID")),
    responses((status = 200, body = [MessageJobDto])),
    security(("bearer_auth" = [])),
    tag = "System"
)]
pub async fn profile_jobs(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Query(q): Query<JobsQuery>,
) -> Result<Json<Vec<MessageJobDto>>, ApiError> {
    auth.require_profile_access(&state, id, "viewer").await?;
    Ok(Json(
        queue_repo::list_profile_jobs(
            &state.pool,
            id,
            q.status.as_deref(),
            q.limit.unwrap_or(150),
        )
        .await?,
    ))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/jobs/{job_id}/cancel",
    params(
        ("id" = Uuid, Path, description = "Profile ID"),
        ("job_id" = Uuid, Path, description = "Job ID")
    ),
    responses((status = 200, body = serde_json::Value)),
    security(("bearer_auth" = [])),
    tag = "System"
)]
pub async fn cancel_profile_job(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, job_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Value>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    queue_repo::cancel_job(&state.pool, id, job_id).await?;
    Ok(Json(json!({ "cancelled": true })))
}

#[utoipa::path(
    get,
    path = "/profiles/{id}/messages",
    params(("id" = Uuid, Path, description = "Profile ID")),
    responses((status = 200, body = [MessageDto])),
    security(("bearer_auth" = [])),
    tag = "System"
)]
pub async fn profile_messages(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Query(q): Query<MessagesQuery>,
) -> Result<Json<Vec<MessageDto>>, ApiError> {
    auth.require_profile_access(&state, id, "viewer").await?;
    Ok(Json(
        queue_repo::list_profile_messages(
            &state.pool,
            id,
            q.channel.as_deref(),
            q.contact_id,
            q.limit.unwrap_or(150),
        )
        .await?,
    ))
}

#[utoipa::path(
    get,
    path = "/system/settings",
    responses((status = 200, body = SystemSettingsResponse)),
    security(("bearer_auth" = [])),
    tag = "System"
)]
pub async fn get_settings(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<SystemSettingsResponse>, ApiError> {
    auth.require_global_admin()?;
    let settings = queue_repo::get_system_settings(&state.pool).await?;
    let configured_secrets = queue_repo::list_stored_system_secret_keys(&state.pool).await?;
    Ok(Json(SystemSettingsResponse {
        settings,
        configured_secrets,
        default_google_oauth_redirect_uri: format!(
            "{}/api/v1/integrations/email/google/callback",
            state.config.api_public_url.trim_end_matches('/')
        ),
    }))
}

#[utoipa::path(
    patch,
    path = "/system/settings",
    request_body = UpdateSystemSettingsRequest,
    responses((status = 200, body = SystemSettingsResponse)),
    security(("bearer_auth" = [])),
    tag = "System"
)]
pub async fn update_settings(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(req): Json<UpdateSystemSettingsRequest>,
) -> Result<Json<SystemSettingsResponse>, ApiError> {
    auth.require_global_admin()?;
    let updated = queue_repo::update_system_settings(
        &state.pool,
        req.app_name.as_deref(),
        req.public_url.as_deref(),
        req.default_timezone.as_deref(),
        req.default_locale.as_deref(),
        req.default_email_provider.as_deref(),
        req.rate_limits_json,
        req.auth_settings_json,
        req.provider_config_json,
        req.data_retention_days,
        req.backup_settings_json,
        req.maintenance_mode,
    )
    .await?;

    let mut updated_secret_keys = Vec::new();
    if let Some(secrets) = req.provider_secrets {
        for (k, v) in secrets {
            if ALLOWED_SYSTEM_SECRET_KEYS.contains(&k.as_str()) {
                let trimmed = v.trim();
                if !trimmed.is_empty() {
                    queue_repo::store_system_secret(
                        &state.pool,
                        &state.config.encryption_master_key,
                        &k,
                        trimmed,
                    )
                    .await?;
                    updated_secret_keys.push(k);
                }
            }
        }
    }
    if let Some(clear_keys) = req.clear_secrets {
        for k in clear_keys {
            if ALLOWED_SYSTEM_SECRET_KEYS.contains(&k.as_str()) {
                queue_repo::delete_system_secret(&state.pool, &k).await?;
                updated_secret_keys.push(format!("cleared:{k}"));
            }
        }
    }

    let configured_secrets = queue_repo::list_stored_system_secret_keys(&state.pool).await?;
    let _ = queue_repo::write_audit_log(
        &state.pool,
        Some(auth.user_id),
        None,
        "system.settings_update",
        "system_settings",
        Some("1"),
        json!({ "updated_secret_keys": updated_secret_keys }),
        auth.ip_address.as_deref(),
    )
    .await;
    Ok(Json(SystemSettingsResponse {
        settings: updated,
        configured_secrets,
        default_google_oauth_redirect_uri: format!(
            "{}/api/v1/integrations/email/google/callback",
            state.config.api_public_url.trim_end_matches('/')
        ),
    }))
}

#[utoipa::path(
    get,
    path = "/system/users",
    responses((status = 200, body = [UserSummary])),
    security(("bearer_auth" = [])),
    tag = "System"
)]
pub async fn list_users(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<Vec<UserSummary>>, ApiError> {
    auth.require_global_admin()?;
    let users = auth_repo::list_users(&state.pool).await?;
    Ok(Json(users.into_iter().map(Into::into).collect()))
}

#[utoipa::path(
    post,
    path = "/system/users",
    request_body = AdminCreateUserRequest,
    responses((status = 200, body = UserSummary)),
    security(("bearer_auth" = [])),
    tag = "System"
)]
pub async fn create_user(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(req): Json<AdminCreateUserRequest>,
) -> Result<Json<UserSummary>, ApiError> {
    auth.require_global_admin()?;
    let pw_hash = hash_password(&req.password)?;
    let user = auth_repo::create_user(
        &state.pool,
        &req.email,
        &req.full_name,
        &pw_hash,
        &req.global_role,
    )
    .await?;
    let _ = queue_repo::write_audit_log(
        &state.pool,
        Some(auth.user_id),
        None,
        "system.user_create",
        "user",
        Some(&user.id.to_string()),
        json!({ "email": user.email, "role": user.global_role }),
        auth.ip_address.as_deref(),
    )
    .await;
    Ok(Json(user.into()))
}

#[utoipa::path(
    patch,
    path = "/system/users/{user_id}",
    params(("user_id" = Uuid, Path, description = "User ID")),
    request_body = AdminUpdateUserRequest,
    responses((status = 200, body = UserSummary)),
    security(("bearer_auth" = [])),
    tag = "System"
)]
pub async fn update_user(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(user_id): Path<Uuid>,
    Json(req): Json<AdminUpdateUserRequest>,
) -> Result<Json<UserSummary>, ApiError> {
    auth.require_global_admin()?;
    let updated = auth_repo::update_user_status_role(
        &state.pool,
        user_id,
        req.full_name.as_deref(),
        req.global_role.as_deref(),
        req.is_active,
    )
    .await?;
    Ok(Json(updated.into()))
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BackupFileDto {
    pub filename: String,
    pub size_bytes: u64,
    pub created_at: String,
}

#[utoipa::path(
    get,
    path = "/system/backups",
    responses((status = 200, body = [BackupFileDto])),
    security(("bearer_auth" = [])),
    tag = "System"
)]
pub async fn list_backups(
    State(_state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<Vec<BackupFileDto>>, ApiError> {
    auth.require_global_admin()?;
    let backup_dir = std::env::var("BACKUP_DIR").unwrap_or_else(|_| "../infra/backups".into());
    let mut items = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&backup_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.ends_with(".sql.gz") || name.ends_with(".sql") {
                if let Ok(meta) = entry.metadata() {
                    let modified = meta
                        .modified()
                        .ok()
                        .map(|t| chrono::DateTime::<chrono::Utc>::from(t).to_rfc3339())
                        .unwrap_or_default();
                    items.push(BackupFileDto {
                        filename: name,
                        size_bytes: meta.len(),
                        created_at: modified,
                    });
                }
            }
        }
    }
    items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(Json(items))
}

#[utoipa::path(
    post,
    path = "/system/backups",
    responses((status = 200, body = BackupFileDto)),
    security(("bearer_auth" = [])),
    tag = "System"
)]
pub async fn trigger_backup(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<BackupFileDto>, ApiError> {
    auth.require_global_admin()?;
    let backup_dir = std::env::var("BACKUP_DIR").unwrap_or_else(|_| "../infra/backups".into());
    std::fs::create_dir_all(&backup_dir)
        .map_err(|e| ApiError(orqio_core::AppError::Internal(e.to_string())))?;

    let ts = chrono::Utc::now().format("%Y%m%dT%H%M%SZ");
    let filename = format!("orqio_{ts}.sql");
    let path = std::path::Path::new(&backup_dir).join(&filename);

    let mut cmd = tokio::process::Command::new("pg_dump");
    if let Ok(parsed) = reqwest::Url::parse(&state.config.database_url) {
        if let Some(host) = parsed.host_str() {
            cmd.env("PGHOST", host);
        }
        if let Some(port) = parsed.port() {
            cmd.env("PGPORT", port.to_string());
        }
        if !parsed.username().is_empty() {
            cmd.env("PGUSER", parsed.username());
        }
        if let Some(pw) = parsed.password() {
            cmd.env("PGPASSWORD", pw);
        }
        let db_name = parsed.path().trim_start_matches('/');
        if !db_name.is_empty() {
            cmd.env("PGDATABASE", db_name);
        }
    } else {
        cmd.arg(&state.config.database_url);
    }

    let output = cmd
        .arg("--clean")
        .arg("--if-exists")
        .arg("-f")
        .arg(&path)
        .output()
        .await
        .map_err(|e| {
            ApiError(orqio_core::AppError::Internal(format!(
                "Failed to execute pg_dump: {e}"
            )))
        })?;

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        tracing::error!(stderr = %err, "pg_dump failed");
        return Err(ApiError(orqio_core::AppError::Internal(
            "Database backup failed; inspect server logs for details".into(),
        )));
    }

    let size_bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    let _ = queue_repo::write_audit_log(
        &state.pool,
        Some(auth.user_id),
        None,
        "system.backup_created",
        "backup",
        Some(&filename),
        json!({ "size_bytes": size_bytes }),
        auth.ip_address.as_deref(),
    )
    .await;

    Ok(Json(BackupFileDto {
        filename,
        size_bytes,
        created_at: chrono::Utc::now().to_rfc3339(),
    }))
}
