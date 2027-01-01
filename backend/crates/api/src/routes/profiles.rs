use crate::{error::ApiError, extractors::AuthUser, state::AppState};
use axum::{
    extract::{Path, State},
    Json,
};
use orqio_core::models::{ProfileDto, ProfileSettingsDto};
use orqio_db::{
    automation_repo, campaign_repo, crm_repo,
    profile_repo::{self, ProfileMemberDto},
    queue_repo, template_repo,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateProfileRequest {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_profile_type")]
    pub profile_type: String,
    #[serde(default = "default_tz")]
    pub timezone: String,
    pub logo_url: Option<String>,
}

fn default_profile_type() -> String {
    "business".into()
}
fn default_tz() -> String {
    "UTC".into()
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateProfileRequest {
    pub name: Option<String>,
    pub description: Option<String>,
    pub profile_type: Option<String>,
    pub timezone: Option<String>,
    pub logo_url: Option<String>,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateProfileSettingsRequest {
    pub default_channel: Option<String>,
    pub default_email_provider: Option<String>,
    pub daily_email_limit: Option<i32>,
    pub daily_whatsapp_limit: Option<i32>,
    pub max_concurrent_jobs: Option<i32>,
    pub email_cooldown_min_seconds: Option<i32>,
    pub email_cooldown_max_seconds: Option<i32>,
    pub email_batch_size: Option<i32>,
    pub email_batch_pause_minutes: Option<i32>,
    pub notification_preferences_json: Option<Value>,
    pub automation_preferences_json: Option<Value>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpsertMemberRequest {
    pub user_id: Uuid,
    pub role_name: String,
    #[serde(default)]
    pub permissions_json: Value,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ProfileSwitchResponse {
    pub active_profile: ProfileDto,
    pub role: String,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct ProfileExportBundle {
    pub profile: ProfileDto,
    pub settings: ProfileSettingsDto,
    pub contacts: Vec<orqio_core::models::ContactDto>,
    pub email_templates: Vec<orqio_core::models::EmailTemplateDto>,
    pub whatsapp_templates: Vec<orqio_core::models::WhatsAppTemplateDto>,
}

#[utoipa::path(
    get,
    path = "/profiles",
    responses((status = 200, body = [ProfileDto])),
    security(("bearer_auth" = [])),
    tag = "Profiles"
)]
pub async fn list_profiles(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<Vec<ProfileDto>>, ApiError> {
    let items = profile_repo::list_profiles_for_user(&state.pool, auth.user_id, &auth.global_role).await?;
    Ok(Json(items))
}

#[utoipa::path(
    post,
    path = "/profiles",
    request_body = CreateProfileRequest,
    responses((status = 200, body = ProfileDto)),
    security(("bearer_auth" = [])),
    tag = "Profiles"
)]
pub async fn create_profile(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(req): Json<CreateProfileRequest>,
) -> Result<Json<ProfileDto>, ApiError> {
    auth.require_global_admin()?;
    if req.name.trim().is_empty() {
        return Err(ApiError(orqio_core::AppError::Validation(
            "Profile name is required".into(),
        )));
    }
    let created = profile_repo::create_profile(
        &state.pool,
        &req.name,
        &req.description,
        &req.profile_type,
        &req.timezone,
        req.logo_url.as_deref(),
        auth.user_id,
    )
    .await?;

    let _ = queue_repo::write_audit_log(
        &state.pool,
        Some(auth.user_id),
        Some(created.id),
        "profile.create",
        "profile",
        Some(&created.id.to_string()),
        json!({ "name": created.name }),
        auth.ip_address.as_deref(),
    )
    .await;

    Ok(Json(created))
}

#[utoipa::path(
    get,
    path = "/profiles/{id}",
    params(("id" = Uuid, Path, description = "Profile ID")),
    responses((status = 200, body = ProfileDto)),
    security(("bearer_auth" = [])),
    tag = "Profiles"
)]
pub async fn get_profile(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ProfileDto>, ApiError> {
    auth.require_profile_access(&state, id, "viewer").await?;
    let p = profile_repo::get_profile(&state.pool, id).await?;
    Ok(Json(p))
}

#[utoipa::path(
    patch,
    path = "/profiles/{id}",
    params(("id" = Uuid, Path, description = "Profile ID")),
    request_body = UpdateProfileRequest,
    responses((status = 200, body = ProfileDto)),
    security(("bearer_auth" = [])),
    tag = "Profiles"
)]
pub async fn update_profile(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateProfileRequest>,
) -> Result<Json<ProfileDto>, ApiError> {
    auth.require_profile_access(&state, id, "admin").await?;
    let updated = profile_repo::update_profile(
        &state.pool,
        id,
        req.name.as_deref(),
        req.description.as_deref(),
        req.profile_type.as_deref(),
        req.timezone.as_deref(),
        req.logo_url.as_deref(),
        req.status.as_deref(),
    )
    .await?;

    let _ = queue_repo::write_audit_log(
        &state.pool,
        Some(auth.user_id),
        Some(id),
        "profile.update",
        "profile",
        Some(&id.to_string()),
        json!({ "status": updated.status }),
        auth.ip_address.as_deref(),
    )
    .await;

    Ok(Json(updated))
}

#[utoipa::path(
    delete,
    path = "/profiles/{id}",
    params(("id" = Uuid, Path, description = "Profile ID")),
    responses((status = 200, body = serde_json::Value)),
    security(("bearer_auth" = [])),
    tag = "Profiles"
)]
pub async fn delete_profile(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    auth.require_global_admin()?;
    profile_repo::delete_profile(&state.pool, id).await?;
    let _ = queue_repo::write_audit_log(
        &state.pool,
        Some(auth.user_id),
        None,
        "profile.delete",
        "profile",
        Some(&id.to_string()),
        json!({}),
        auth.ip_address.as_deref(),
    )
    .await;
    Ok(Json(json!({ "deleted": true })))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/switch",
    params(("id" = Uuid, Path, description = "Profile ID")),
    responses((status = 200, body = ProfileSwitchResponse)),
    security(("bearer_auth" = [])),
    tag = "Profiles"
)]
pub async fn switch_profile(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ProfileSwitchResponse>, ApiError> {
    let role = auth.require_profile_access(&state, id, "viewer").await?;
    let profile = profile_repo::get_profile(&state.pool, id).await?;
    Ok(Json(ProfileSwitchResponse {
        active_profile: profile,
        role,
    }))
}

#[utoipa::path(
    get,
    path = "/profiles/{id}/settings",
    params(("id" = Uuid, Path, description = "Profile ID")),
    responses((status = 200, body = ProfileSettingsDto)),
    security(("bearer_auth" = [])),
    tag = "Profiles"
)]
pub async fn get_profile_settings(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ProfileSettingsDto>, ApiError> {
    auth.require_profile_access(&state, id, "viewer").await?;
    let s = profile_repo::get_profile_settings(&state.pool, id).await?;
    Ok(Json(s))
}

#[utoipa::path(
    patch,
    path = "/profiles/{id}/settings",
    params(("id" = Uuid, Path, description = "Profile ID")),
    request_body = UpdateProfileSettingsRequest,
    responses((status = 200, body = ProfileSettingsDto)),
    security(("bearer_auth" = [])),
    tag = "Profiles"
)]
pub async fn update_profile_settings(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateProfileSettingsRequest>,
) -> Result<Json<ProfileSettingsDto>, ApiError> {
    auth.require_profile_access(&state, id, "admin").await?;
    if req.daily_email_limit.is_some_and(|v| v < 1 || v > 100_000)
        || req.daily_whatsapp_limit.is_some_and(|v| v < 1 || v > 100_000)
        || req.max_concurrent_jobs.is_some_and(|v| v < 1 || v > 64)
    {
        return Err(ApiError(orqio_core::AppError::Validation(
            "Daily limits must be 1..=100000 and max_concurrent_jobs must be 1..=64".into(),
        )));
    }
    if req.email_cooldown_min_seconds.is_some()
        || req.email_cooldown_max_seconds.is_some()
        || req.email_batch_size.is_some()
        || req.email_batch_pause_minutes.is_some()
    {
        let current = profile_repo::get_profile_settings(&state.pool, id).await?;
        let eff_min = req
            .email_cooldown_min_seconds
            .unwrap_or(current.email_cooldown_min_seconds);
        let eff_max = req
            .email_cooldown_max_seconds
            .unwrap_or(current.email_cooldown_max_seconds);
        let eff_batch = req.email_batch_size.unwrap_or(current.email_batch_size);
        let eff_pause = req
            .email_batch_pause_minutes
            .unwrap_or(current.email_batch_pause_minutes);
        if eff_min < 0 || eff_max < eff_min || eff_max > 86_400 {
            return Err(ApiError(orqio_core::AppError::Validation(
                "Cooldown must satisfy 0 <= min_seconds <= max_seconds <= 86400".into(),
            )));
        }
        if eff_batch < 0 || eff_batch > 10_000 || eff_pause < 0 || eff_pause > 1_440 {
            return Err(ApiError(orqio_core::AppError::Validation(
                "Batch size must be 0..=10000 and batch pause must be 0..=1440 minutes".into(),
            )));
        }
    }
    let updated = profile_repo::update_profile_settings(
        &state.pool,
        id,
        req.default_channel.as_deref(),
        req.default_email_provider.as_deref(),
        req.daily_email_limit,
        req.daily_whatsapp_limit,
        req.max_concurrent_jobs,
        req.email_cooldown_min_seconds,
        req.email_cooldown_max_seconds,
        req.email_batch_size,
        req.email_batch_pause_minutes,
        req.notification_preferences_json,
        req.automation_preferences_json,
    )
    .await?;

    let _ = queue_repo::write_audit_log(
        &state.pool,
        Some(auth.user_id),
        Some(id),
        "profile.settings_update",
        "profile_settings",
        Some(&id.to_string()),
        json!({}),
        auth.ip_address.as_deref(),
    )
    .await;

    Ok(Json(updated))
}

#[utoipa::path(
    get,
    path = "/profiles/{id}/members",
    params(("id" = Uuid, Path, description = "Profile ID")),
    responses((status = 200, body = [ProfileMemberDto])),
    security(("bearer_auth" = [])),
    tag = "Profiles"
)]
pub async fn list_members(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<ProfileMemberDto>>, ApiError> {
    auth.require_profile_access(&state, id, "viewer").await?;
    let members = profile_repo::list_profile_members(&state.pool, id).await?;
    Ok(Json(members))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/members",
    params(("id" = Uuid, Path, description = "Profile ID")),
    request_body = UpsertMemberRequest,
    responses((status = 200, body = ProfileMemberDto)),
    security(("bearer_auth" = [])),
    tag = "Profiles"
)]
pub async fn upsert_member(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpsertMemberRequest>,
) -> Result<Json<ProfileMemberDto>, ApiError> {
    auth.require_profile_access(&state, id, "admin").await?;
    let member = profile_repo::upsert_profile_member(
        &state.pool,
        id,
        req.user_id,
        &req.role_name,
        req.permissions_json,
    )
    .await?;
    Ok(Json(member))
}

#[utoipa::path(
    delete,
    path = "/profiles/{id}/members/{user_id}",
    params(
        ("id" = Uuid, Path, description = "Profile ID"),
        ("user_id" = Uuid, Path, description = "User ID")
    ),
    responses((status = 200, body = serde_json::Value)),
    security(("bearer_auth" = [])),
    tag = "Profiles"
)]
pub async fn remove_member(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, user_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Value>, ApiError> {
    auth.require_profile_access(&state, id, "admin").await?;
    profile_repo::remove_profile_member(&state.pool, id, user_id).await?;
    Ok(Json(json!({ "removed": true })))
}

#[utoipa::path(
    get,
    path = "/profiles/{id}/export",
    params(("id" = Uuid, Path, description = "Profile ID")),
    responses((status = 200, body = ProfileExportBundle)),
    security(("bearer_auth" = [])),
    tag = "Profiles"
)]
pub async fn export_profile_data(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ProfileExportBundle>, ApiError> {
    auth.require_profile_access(&state, id, "admin").await?;
    let profile = profile_repo::get_profile(&state.pool, id).await?;
    let settings = profile_repo::get_profile_settings(&state.pool, id).await?;
    let (contacts, _) = crm_repo::list_contacts(&state.pool, id, None, None, None, 5000, 0).await?;
    let email_templates = template_repo::list_email_templates(&state.pool, id).await?;
    let whatsapp_templates = template_repo::list_whatsapp_templates(&state.pool, id).await?;
    let _ = (
        campaign_repo::list_campaigns(&state.pool, id).await,
        automation_repo::list_workflows(&state.pool, id).await,
    );

    Ok(Json(ProfileExportBundle {
        profile,
        settings,
        contacts,
        email_templates,
        whatsapp_templates,
    }))
}

#[utoipa::path(
    post,
    path = "/profiles/import",
    request_body = ProfileExportBundle,
    responses((status = 200, body = ProfileDto)),
    security(("bearer_auth" = [])),
    tag = "Profiles"
)]
pub async fn import_profile_data(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(bundle): Json<ProfileExportBundle>,
) -> Result<Json<ProfileDto>, ApiError> {
    auth.require_global_admin()?;
    let created = profile_repo::create_profile(
        &state.pool,
        &format!("{} (Imported)", bundle.profile.name),
        &bundle.profile.description,
        &bundle.profile.profile_type,
        &bundle.profile.timezone,
        bundle.profile.logo_url.as_deref(),
        auth.user_id,
    )
    .await?;

    let _ = profile_repo::update_profile_settings(
        &state.pool,
        created.id,
        Some(&bundle.settings.default_channel),
        Some(&bundle.settings.default_email_provider),
        Some(bundle.settings.daily_email_limit),
        Some(bundle.settings.daily_whatsapp_limit),
        Some(bundle.settings.max_concurrent_jobs),
        Some(bundle.settings.email_cooldown_min_seconds),
        Some(bundle.settings.email_cooldown_max_seconds),
        Some(bundle.settings.email_batch_size),
        Some(bundle.settings.email_batch_pause_minutes),
        Some(bundle.settings.notification_preferences_json),
        Some(bundle.settings.automation_preferences_json),
    )
    .await;

    for c in bundle.contacts {
        let _ = crm_repo::create_contact(
            &state.pool,
            created.id,
            &c.full_name,
            c.email.as_deref(),
            c.phone.as_deref(),
            c.company.as_deref(),
            c.address.as_deref(),
            c.notes.as_deref(),
            "import",
            c.custom_fields_json,
            c.email_opt_in,
            c.whatsapp_opt_in,
        )
        .await;
    }

    for tpl in bundle.email_templates {
        let _ = template_repo::create_email_template(
            &state.pool,
            created.id,
            &tpl.name,
            &tpl.subject,
            &tpl.html_body,
            &tpl.text_body,
            &tpl.status,
        )
        .await;
    }

    for wt in bundle.whatsapp_templates {
        let _ = template_repo::upsert_whatsapp_template(
            &state.pool,
            created.id,
            &wt.name,
            &wt.language,
            &wt.category,
            &wt.status,
            wt.components_json,
            wt.meta_template_id.as_deref(),
            false,
        )
        .await;
    }

    Ok(Json(created))
}
