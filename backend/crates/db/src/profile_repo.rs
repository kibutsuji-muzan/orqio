use crate::{begin_admin_tx, map_db_err};
use chrono::{DateTime, Utc};
use orqio_core::{
    models::{ProfileDto, ProfileSettingsDto},
    normalize::slugify,
    AppError, AppResult,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, FromRow, Serialize, Deserialize, ToSchema)]
pub struct ProfileMemberDto {
    pub id: Uuid,
    pub profile_id: Uuid,
    pub user_id: Uuid,
    pub user_email: String,
    pub user_name: String,
    pub role_name: String,
    pub permissions_json: Value,
    pub created_at: DateTime<Utc>,
}

pub async fn list_profiles_for_user(
    pool: &PgPool,
    user_id: Uuid,
    global_role: &str,
) -> AppResult<Vec<ProfileDto>> {
    if global_role == "super_admin" || global_role == "admin" {
        sqlx::query_as::<_, ProfileRow>(
            r#"
            SELECT id, name, slug, description, profile_type, logo_url, timezone, status, created_at, updated_at
            FROM profiles
            ORDER BY created_at ASC
            "#,
        )
        .fetch_all(pool)
        .await
        .map(|rows| rows.into_iter().map(Into::into).collect())
        .map_err(map_db_err)
    } else {
        sqlx::query_as::<_, ProfileRow>(
            r#"
            SELECT p.id, p.name, p.slug, p.description, p.profile_type, p.logo_url, p.timezone, p.status, p.created_at, p.updated_at
            FROM profiles p
            INNER JOIN profile_memberships pm ON pm.profile_id = p.id
            WHERE pm.user_id = $1
            ORDER BY p.created_at ASC
            "#,
        )
        .bind(user_id)
        .fetch_all(pool)
        .await
        .map(|rows| rows.into_iter().map(Into::into).collect())
        .map_err(map_db_err)
    }
}

#[derive(Debug, Clone, FromRow)]
struct ProfileRow {
    id: Uuid,
    name: String,
    slug: String,
    description: String,
    profile_type: String,
    logo_url: Option<String>,
    timezone: String,
    status: String,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<ProfileRow> for ProfileDto {
    fn from(r: ProfileRow) -> Self {
        Self {
            id: r.id,
            name: r.name,
            slug: r.slug,
            description: r.description,
            profile_type: r.profile_type,
            logo_url: r.logo_url,
            timezone: r.timezone,
            status: r.status,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(Debug, Clone, FromRow)]
struct ProfileSettingsRow {
    profile_id: Uuid,
    default_channel: String,
    default_email_provider: String,
    daily_email_limit: i32,
    daily_whatsapp_limit: i32,
    max_concurrent_jobs: i32,
    email_cooldown_min_seconds: i32,
    email_cooldown_max_seconds: i32,
    email_batch_size: i32,
    email_batch_pause_minutes: i32,
    notification_preferences_json: Value,
    automation_preferences_json: Value,
}

impl From<ProfileSettingsRow> for ProfileSettingsDto {
    fn from(r: ProfileSettingsRow) -> Self {
        Self {
            profile_id: r.profile_id,
            default_channel: r.default_channel,
            default_email_provider: r.default_email_provider,
            daily_email_limit: r.daily_email_limit,
            daily_whatsapp_limit: r.daily_whatsapp_limit,
            max_concurrent_jobs: r.max_concurrent_jobs,
            email_cooldown_min_seconds: r.email_cooldown_min_seconds,
            email_cooldown_max_seconds: r.email_cooldown_max_seconds,
            email_batch_size: r.email_batch_size,
            email_batch_pause_minutes: r.email_batch_pause_minutes,
            notification_preferences_json: r.notification_preferences_json,
            automation_preferences_json: r.automation_preferences_json,
        }
    }
}

pub async fn create_profile(
    pool: &PgPool,
    name: &str,
    description: &str,
    profile_type: &str,
    timezone: &str,
    logo_url: Option<&str>,
    created_by: Uuid,
) -> AppResult<ProfileDto> {
    let base_slug = slugify(name);
    let slug = if base_slug.is_empty() {
        format!("profile-{}", &Uuid::new_v4().to_string()[..8])
    } else {
        let exists: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM profiles WHERE slug = $1")
            .bind(&base_slug)
            .fetch_optional(pool)
            .await
            .map_err(map_db_err)?;
        if exists.is_some() {
            format!("{}-{}", base_slug, &Uuid::new_v4().to_string()[..6])
        } else {
            base_slug
        }
    };

    let mut tx = begin_admin_tx(pool).await?;
    let profile = sqlx::query_as::<_, ProfileRow>(
        r#"
        INSERT INTO profiles (name, slug, description, profile_type, logo_url, timezone, created_by)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        RETURNING id, name, slug, description, profile_type, logo_url, timezone, status, created_at, updated_at
        "#,
    )
    .bind(name.trim())
    .bind(slug)
    .bind(description.trim())
    .bind(profile_type)
    .bind(logo_url)
    .bind(timezone)
    .bind(created_by)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_db_err)?;

    sqlx::query("INSERT INTO profile_settings (profile_id) VALUES ($1)")
        .bind(profile.id)
        .execute(&mut *tx)
        .await
        .map_err(map_db_err)?;

    sqlx::query(
        r#"
        INSERT INTO profile_memberships (profile_id, user_id, role_name)
        VALUES ($1, $2, 'owner')
        ON CONFLICT (profile_id, user_id) DO NOTHING
        "#,
    )
    .bind(profile.id)
    .bind(created_by)
    .execute(&mut *tx)
    .await
    .map_err(map_db_err)?;

    tx.commit().await.map_err(map_db_err)?;
    Ok(profile.into())
}

pub async fn get_profile(pool: &PgPool, profile_id: Uuid) -> AppResult<ProfileDto> {
    sqlx::query_as::<_, ProfileRow>(
        "SELECT id, name, slug, description, profile_type, logo_url, timezone, status, created_at, updated_at FROM profiles WHERE id = $1",
    )
    .bind(profile_id)
    .fetch_optional(pool)
    .await
    .map_err(map_db_err)?
    .map(Into::into)
    .ok_or_else(|| AppError::NotFound("Profile not found".into()))
}

pub async fn update_profile(
    pool: &PgPool,
    profile_id: Uuid,
    name: Option<&str>,
    description: Option<&str>,
    profile_type: Option<&str>,
    timezone: Option<&str>,
    logo_url: Option<&str>,
    status: Option<&str>,
) -> AppResult<ProfileDto> {
    sqlx::query_as::<_, ProfileRow>(
        r#"
        UPDATE profiles
        SET name = COALESCE($2, name),
            description = COALESCE($3, description),
            profile_type = COALESCE($4, profile_type),
            timezone = COALESCE($5, timezone),
            logo_url = COALESCE($6, logo_url),
            status = COALESCE($7, status)
        WHERE id = $1
        RETURNING id, name, slug, description, profile_type, logo_url, timezone, status, created_at, updated_at
        "#,
    )
    .bind(profile_id)
    .bind(name)
    .bind(description)
    .bind(profile_type)
    .bind(timezone)
    .bind(logo_url)
    .bind(status)
    .fetch_optional(pool)
    .await
    .map_err(map_db_err)?
    .map(Into::into)
    .ok_or_else(|| AppError::NotFound("Profile not found".into()))
}

pub async fn delete_profile(pool: &PgPool, profile_id: Uuid) -> AppResult<()> {
    let res = sqlx::query("DELETE FROM profiles WHERE id = $1")
        .bind(profile_id)
        .execute(pool)
        .await
        .map_err(map_db_err)?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("Profile not found".into()));
    }
    Ok(())
}

pub async fn check_user_profile_role(
    pool: &PgPool,
    user_id: Uuid,
    global_role: &str,
    profile_id: Uuid,
) -> AppResult<String> {
    // Ensure profile exists
    let exists: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM profiles WHERE id = $1")
        .bind(profile_id)
        .fetch_optional(pool)
        .await
        .map_err(map_db_err)?;
    if exists.is_none() {
        return Err(AppError::NotFound("Profile not found".into()));
    }

    if global_role == "super_admin" || global_role == "admin" {
        return Ok("owner".to_string());
    }

    let row: Option<(String,)> = sqlx::query_as(
        "SELECT role_name FROM profile_memberships WHERE profile_id = $1 AND user_id = $2",
    )
    .bind(profile_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await
    .map_err(map_db_err)?;

    row.map(|r| r.0)
        .ok_or_else(|| AppError::Forbidden("You do not have access to this profile".into()))
}

pub async fn get_profile_settings(pool: &PgPool, profile_id: Uuid) -> AppResult<ProfileSettingsDto> {
    let mut tx = begin_admin_tx(pool).await?;
    let row = sqlx::query_as::<_, ProfileSettingsRow>(
        r#"
        SELECT profile_id, default_channel, default_email_provider, daily_email_limit, daily_whatsapp_limit,
               max_concurrent_jobs, email_cooldown_min_seconds, email_cooldown_max_seconds,
               email_batch_size, email_batch_pause_minutes,
               notification_preferences_json, automation_preferences_json
        FROM profile_settings
        WHERE profile_id = $1
        "#,
    )
    .bind(profile_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    row.map(Into::into)
        .ok_or_else(|| AppError::NotFound("Profile settings not found".into()))
}

#[allow(clippy::too_many_arguments)]
pub async fn update_profile_settings(
    pool: &PgPool,
    profile_id: Uuid,
    default_channel: Option<&str>,
    default_email_provider: Option<&str>,
    daily_email_limit: Option<i32>,
    daily_whatsapp_limit: Option<i32>,
    max_concurrent_jobs: Option<i32>,
    email_cooldown_min_seconds: Option<i32>,
    email_cooldown_max_seconds: Option<i32>,
    email_batch_size: Option<i32>,
    email_batch_pause_minutes: Option<i32>,
    notification_preferences_json: Option<Value>,
    automation_preferences_json: Option<Value>,
) -> AppResult<ProfileSettingsDto> {
    let mut tx = begin_admin_tx(pool).await?;
    let row = sqlx::query_as::<_, ProfileSettingsRow>(
        r#"
        UPDATE profile_settings
        SET default_channel = COALESCE($2, default_channel),
            default_email_provider = COALESCE($3, default_email_provider),
            daily_email_limit = COALESCE($4, daily_email_limit),
            daily_whatsapp_limit = COALESCE($5, daily_whatsapp_limit),
            max_concurrent_jobs = COALESCE($6, max_concurrent_jobs),
            email_cooldown_min_seconds = COALESCE($7, email_cooldown_min_seconds),
            email_cooldown_max_seconds = COALESCE($8, email_cooldown_max_seconds),
            email_batch_size = COALESCE($9, email_batch_size),
            email_batch_pause_minutes = COALESCE($10, email_batch_pause_minutes),
            notification_preferences_json = COALESCE($11, notification_preferences_json),
            automation_preferences_json = COALESCE($12, automation_preferences_json)
        WHERE profile_id = $1
        RETURNING profile_id, default_channel, default_email_provider, daily_email_limit, daily_whatsapp_limit,
                  max_concurrent_jobs, email_cooldown_min_seconds, email_cooldown_max_seconds,
                  email_batch_size, email_batch_pause_minutes,
                  notification_preferences_json, automation_preferences_json
        "#,
    )
    .bind(profile_id)
    .bind(default_channel)
    .bind(default_email_provider)
    .bind(daily_email_limit)
    .bind(daily_whatsapp_limit)
    .bind(max_concurrent_jobs)
    .bind(email_cooldown_min_seconds)
    .bind(email_cooldown_max_seconds)
    .bind(email_batch_size)
    .bind(email_batch_pause_minutes)
    .bind(notification_preferences_json)
    .bind(automation_preferences_json)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    row.map(Into::into)
        .ok_or_else(|| AppError::NotFound("Profile settings not found".into()))
}

pub async fn list_profile_members(
    pool: &PgPool,
    profile_id: Uuid,
) -> AppResult<Vec<ProfileMemberDto>> {
    sqlx::query_as::<_, ProfileMemberDto>(
        r#"
        SELECT pm.id, pm.profile_id, pm.user_id, u.email AS user_email, u.full_name AS user_name,
               pm.role_name, pm.permissions_json, pm.created_at
        FROM profile_memberships pm
        INNER JOIN users u ON u.id = pm.user_id
        WHERE pm.profile_id = $1
        ORDER BY pm.created_at ASC
        "#,
    )
    .bind(profile_id)
    .fetch_all(pool)
    .await
    .map_err(map_db_err)
}

pub async fn upsert_profile_member(
    pool: &PgPool,
    profile_id: Uuid,
    user_id: Uuid,
    role_name: &str,
    permissions_json: Value,
) -> AppResult<ProfileMemberDto> {
    let id: (Uuid,) = sqlx::query_as(
        r#"
        INSERT INTO profile_memberships (profile_id, user_id, role_name, permissions_json)
        VALUES ($1, $2, $3, $4)
        ON CONFLICT (profile_id, user_id) DO UPDATE
        SET role_name = EXCLUDED.role_name,
            permissions_json = EXCLUDED.permissions_json
        RETURNING id
        "#,
    )
    .bind(profile_id)
    .bind(user_id)
    .bind(role_name)
    .bind(permissions_json)
    .fetch_one(pool)
    .await
    .map_err(map_db_err)?;

    sqlx::query_as::<_, ProfileMemberDto>(
        r#"
        SELECT pm.id, pm.profile_id, pm.user_id, u.email AS user_email, u.full_name AS user_name,
               pm.role_name, pm.permissions_json, pm.created_at
        FROM profile_memberships pm
        INNER JOIN users u ON u.id = pm.user_id
        WHERE pm.id = $1
        "#,
    )
    .bind(id.0)
    .fetch_one(pool)
    .await
    .map_err(map_db_err)
}

pub async fn remove_profile_member(
    pool: &PgPool,
    profile_id: Uuid,
    user_id: Uuid,
) -> AppResult<()> {
    sqlx::query("DELETE FROM profile_memberships WHERE profile_id = $1 AND user_id = $2")
        .bind(profile_id)
        .bind(user_id)
        .execute(pool)
        .await
        .map_err(map_db_err)?;
    Ok(())
}
