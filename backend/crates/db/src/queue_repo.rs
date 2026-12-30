use crate::{begin_admin_tx, begin_profile_tx, map_db_err};
use chrono::{DateTime, Utc};
use orqio_core::{
    crypto::{decrypt_secret, encrypt_secret},
    models::{MessageDto, MessageJobDto},
    AppError, AppResult,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, FromRow)]
pub struct JobRow {
    pub id: Uuid,
    pub profile_id: Uuid,
    pub channel: String,
    pub contact_id: Option<Uuid>,
    pub campaign_id: Option<Uuid>,
    pub automation_run_id: Option<Uuid>,
    pub payload_json: Value,
    pub status: String,
    pub idempotency_key: String,
    pub attempts: i32,
    pub max_attempts: i32,
    pub scheduled_at: DateTime<Utc>,
    pub next_retry_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
    pub last_error: Option<String>,
    pub is_permanent_error: bool,
    pub created_at: DateTime<Utc>,
}

impl From<JobRow> for MessageJobDto {
    fn from(r: JobRow) -> Self {
        Self {
            id: r.id,
            profile_id: r.profile_id,
            channel: r.channel,
            contact_id: r.contact_id,
            campaign_id: r.campaign_id,
            automation_run_id: r.automation_run_id,
            status: r.status,
            idempotency_key: r.idempotency_key,
            attempts: r.attempts,
            max_attempts: r.max_attempts,
            scheduled_at: r.scheduled_at,
            next_retry_at: r.next_retry_at,
            completed_at: r.completed_at,
            last_error: r.last_error,
            is_permanent_error: r.is_permanent_error,
            created_at: r.created_at,
        }
    }
}

#[derive(Debug, Clone, FromRow)]
struct MessageRow {
    id: Uuid,
    profile_id: Uuid,
    contact_id: Option<Uuid>,
    campaign_id: Option<Uuid>,
    automation_run_id: Option<Uuid>,
    channel: String,
    direction: String,
    provider: String,
    provider_message_id: Option<String>,
    to_address: String,
    from_address: Option<String>,
    subject: Option<String>,
    body_preview: Option<String>,
    status: String,
    error_code: Option<String>,
    error_message: Option<String>,
    sent_at: Option<DateTime<Utc>>,
    delivered_at: Option<DateTime<Utc>>,
    read_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

impl From<MessageRow> for MessageDto {
    fn from(r: MessageRow) -> Self {
        Self {
            id: r.id,
            profile_id: r.profile_id,
            contact_id: r.contact_id,
            campaign_id: r.campaign_id,
            automation_run_id: r.automation_run_id,
            channel: r.channel,
            direction: r.direction,
            provider: r.provider,
            provider_message_id: r.provider_message_id,
            to_address: r.to_address,
            from_address: r.from_address,
            subject: r.subject,
            body_preview: r.body_preview,
            status: r.status,
            error_code: r.error_code,
            error_message: r.error_message,
            sent_at: r.sent_at,
            delivered_at: r.delivered_at,
            read_at: r.read_at,
            created_at: r.created_at,
        }
    }
}

pub async fn enqueue_message_job(
    pool: &PgPool,
    profile_id: Uuid,
    channel: &str,
    contact_id: Option<Uuid>,
    campaign_id: Option<Uuid>,
    automation_run_id: Option<Uuid>,
    payload_json: Value,
    idempotency_key: &str,
    scheduled_at: Option<DateTime<Utc>>,
    max_attempts: i32,
) -> AppResult<MessageJobDto> {
    let sched = scheduled_at.unwrap_or_else(Utc::now);
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let row = sqlx::query_as::<_, JobRow>(
        r#"
        INSERT INTO message_jobs (
            profile_id, channel, contact_id, campaign_id, automation_run_id,
            payload_json, status, idempotency_key, max_attempts, scheduled_at, next_retry_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, 'pending', $7, $8, $9, $9)
        ON CONFLICT (idempotency_key) DO UPDATE SET updated_at = NOW()
        RETURNING id, profile_id, channel, contact_id, campaign_id, automation_run_id,
                  payload_json, status, idempotency_key, attempts, max_attempts,
                  scheduled_at, next_retry_at, completed_at, last_error, is_permanent_error, created_at
        "#,
    )
    .bind(profile_id)
    .bind(channel)
    .bind(contact_id)
    .bind(campaign_id)
    .bind(automation_run_id)
    .bind(payload_json)
    .bind(idempotency_key)
    .bind(max_attempts)
    .bind(sched)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(row.into())
}

pub async fn claim_pending_jobs(
    pool: &PgPool,
    worker_id: &str,
    batch_size: i64,
) -> AppResult<Vec<JobRow>> {
    let mut tx = begin_admin_tx(pool).await?;
    let rows = sqlx::query_as::<_, JobRow>(
        r#"
        WITH active_per_profile AS (
            SELECT profile_id, COUNT(*)::int AS cnt
            FROM message_jobs
            WHERE status = 'processing'
            GROUP BY profile_id
        ),
        eligible AS (
            SELECT mj.id
            FROM message_jobs mj
            LEFT JOIN profile_settings ps ON ps.profile_id = mj.profile_id
            LEFT JOIN active_per_profile ap ON ap.profile_id = mj.profile_id
            LEFT JOIN campaigns c ON c.id = mj.campaign_id
            WHERE mj.status IN ('pending', 'failed')
              AND mj.is_permanent_error = false
              AND mj.attempts < mj.max_attempts
              AND mj.scheduled_at <= NOW()
              AND mj.next_retry_at <= NOW()
              AND (c.id IS NULL OR c.status NOT IN ('paused', 'cancelled'))
              AND COALESCE(ap.cnt, 0) < COALESCE(ps.max_concurrent_jobs, 4)
            ORDER BY mj.next_retry_at ASC, mj.created_at ASC
            LIMIT $1
            FOR UPDATE OF mj SKIP LOCKED
        )
        UPDATE message_jobs mj
        SET status = 'processing',
            locked_at = NOW(),
            locked_by = $2,
            attempts = mj.attempts + 1
        FROM eligible
        WHERE mj.id = eligible.id
        RETURNING mj.id, mj.profile_id, mj.channel, mj.contact_id, mj.campaign_id, mj.automation_run_id,
                  mj.payload_json, mj.status, mj.idempotency_key, mj.attempts, mj.max_attempts,
                  mj.scheduled_at, mj.next_retry_at, mj.completed_at, mj.last_error, mj.is_permanent_error, mj.created_at
        "#,
    )
    .bind(batch_size)
    .bind(worker_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(rows)
}

pub async fn recover_interrupted_jobs(pool: &PgPool, stale_seconds: i64) -> AppResult<u64> {
    let mut tx = begin_admin_tx(pool).await?;
    let res = sqlx::query(
        r#"
        UPDATE message_jobs
        SET status = 'pending',
            locked_at = NULL,
            locked_by = NULL,
            next_retry_at = NOW()
        WHERE status = 'processing'
          AND locked_at < NOW() - ($1 * INTERVAL '1 second')
        "#,
    )
    .bind(stale_seconds)
    .execute(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(res.rows_affected())
}

pub async fn complete_job(pool: &PgPool, profile_id: Uuid, job_id: Uuid) -> AppResult<()> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    sqlx::query(
        "UPDATE message_jobs SET status = 'completed', completed_at = NOW(), locked_at = NULL, locked_by = NULL WHERE profile_id = $1 AND id = $2",
    )
    .bind(profile_id)
    .bind(job_id)
    .execute(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(())
}

pub async fn fail_job(
    pool: &PgPool,
    profile_id: Uuid,
    job_id: Uuid,
    attempts: i32,
    max_attempts: i32,
    error_msg: &str,
    permanent: bool,
    next_retry_at: DateTime<Utc>,
) -> AppResult<()> {
    let status = if permanent || attempts >= max_attempts {
        "dead_letter"
    } else {
        "failed"
    };
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    sqlx::query(
        r#"
        UPDATE message_jobs
        SET status = $3,
            last_error = $4,
            is_permanent_error = $5,
            next_retry_at = $6,
            locked_at = NULL,
            locked_by = NULL
        WHERE profile_id = $1 AND id = $2
        "#,
    )
    .bind(profile_id)
    .bind(job_id)
    .bind(status)
    .bind(error_msg)
    .bind(permanent)
    .bind(next_retry_at)
    .execute(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(())
}

pub async fn cancel_job(pool: &PgPool, profile_id: Uuid, job_id: Uuid) -> AppResult<()> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let res = sqlx::query(
        "UPDATE message_jobs SET status = 'cancelled' WHERE profile_id = $1 AND id = $2 AND status IN ('pending', 'failed')",
    )
    .bind(profile_id)
    .bind(job_id)
    .execute(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    if res.rows_affected() == 0 {
        return Err(AppError::Validation("Job cannot be cancelled in its current state".into()));
    }
    Ok(())
}

pub async fn list_profile_jobs(
    pool: &PgPool,
    profile_id: Uuid,
    status: Option<&str>,
    limit: i64,
) -> AppResult<Vec<MessageJobDto>> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let rows = sqlx::query_as::<_, JobRow>(
        r#"
        SELECT id, profile_id, channel, contact_id, campaign_id, automation_run_id,
               payload_json, status, idempotency_key, attempts, max_attempts,
               scheduled_at, next_retry_at, completed_at, last_error, is_permanent_error, created_at
        FROM message_jobs
        WHERE profile_id = $1 AND ($2::text IS NULL OR status = $2)
        ORDER BY created_at DESC
        LIMIT $3
        "#,
    )
    .bind(profile_id)
    .bind(status)
    .bind(limit)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(rows.into_iter().map(Into::into).collect())
}

pub async fn list_global_jobs(pool: &PgPool, limit: i64) -> AppResult<Vec<MessageJobDto>> {
    let mut tx = begin_admin_tx(pool).await?;
    let rows = sqlx::query_as::<_, JobRow>(
        r#"
        SELECT id, profile_id, channel, contact_id, campaign_id, automation_run_id,
               payload_json, status, idempotency_key, attempts, max_attempts,
               scheduled_at, next_retry_at, completed_at, last_error, is_permanent_error, created_at
        FROM message_jobs
        ORDER BY created_at DESC
        LIMIT $1
        "#,
    )
    .bind(limit)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(rows.into_iter().map(Into::into).collect())
}

pub async fn record_message(
    pool: &PgPool,
    profile_id: Uuid,
    contact_id: Option<Uuid>,
    campaign_id: Option<Uuid>,
    automation_run_id: Option<Uuid>,
    job_id: Option<Uuid>,
    channel: &str,
    direction: &str,
    provider: &str,
    provider_message_id: Option<&str>,
    to_address: &str,
    from_address: Option<&str>,
    subject: Option<&str>,
    body_preview: Option<&str>,
    status: &str,
    error_code: Option<&str>,
    error_message: Option<&str>,
) -> AppResult<MessageDto> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let row = sqlx::query_as::<_, MessageRow>(
        r#"
        INSERT INTO messages (
            profile_id, contact_id, campaign_id, automation_run_id, job_id,
            channel, direction, provider, provider_message_id, to_address, from_address,
            subject, body_preview, status, error_code, error_message,
            sent_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16,
                CASE WHEN $14 IN ('sent', 'accepted', 'delivered', 'read') THEN NOW() ELSE NULL END)
        RETURNING id, profile_id, contact_id, campaign_id, automation_run_id, channel, direction,
                  provider, provider_message_id, to_address, from_address, subject, body_preview,
                  status, error_code, error_message, sent_at, delivered_at, read_at, created_at
        "#,
    )
    .bind(profile_id)
    .bind(contact_id)
    .bind(campaign_id)
    .bind(automation_run_id)
    .bind(job_id)
    .bind(channel)
    .bind(direction)
    .bind(provider)
    .bind(provider_message_id)
    .bind(to_address)
    .bind(from_address)
    .bind(subject)
    .bind(body_preview)
    .bind(status)
    .bind(error_code)
    .bind(error_message)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_db_err)?;

    sqlx::query(
        "INSERT INTO message_events (message_id, profile_id, event_type, provider_status) VALUES ($1, $2, $3, $3)",
    )
    .bind(row.id)
    .bind(profile_id)
    .bind(status)
    .execute(&mut *tx)
    .await
    .map_err(map_db_err)?;

    tx.commit().await.map_err(map_db_err)?;
    Ok(row.into())
}

pub async fn update_message_status_by_provider_id(
    pool: &PgPool,
    profile_id: Uuid,
    provider_message_id: &str,
    new_status: &str,
    error_code: Option<&str>,
    error_message: Option<&str>,
    raw_payload: Value,
) -> AppResult<Option<Uuid>> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let row: Option<(Uuid, Option<Uuid>)> = sqlx::query_as(
        r#"
        UPDATE messages
        SET status = $3,
            error_code = COALESCE($4, error_code),
            error_message = COALESCE($5, error_message),
            delivered_at = CASE WHEN $3 = 'delivered' THEN COALESCE(delivered_at, NOW()) ELSE delivered_at END,
            read_at = CASE WHEN $3 = 'read' THEN COALESCE(read_at, NOW()) ELSE read_at END
        WHERE profile_id = $1 AND provider_message_id = $2
        RETURNING id, campaign_id
        "#,
    )
    .bind(profile_id)
    .bind(provider_message_id)
    .bind(new_status)
    .bind(error_code)
    .bind(error_message)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_db_err)?;

    if let Some((msg_id, _)) = row {
        sqlx::query(
            r#"
            INSERT INTO message_events (message_id, profile_id, event_type, provider_status, raw_payload_json)
            VALUES ($1, $2, $3, $3, $4)
            "#,
        )
        .bind(msg_id)
        .bind(profile_id)
        .bind(new_status)
        .bind(raw_payload)
        .execute(&mut *tx)
        .await
        .map_err(map_db_err)?;
    }

    tx.commit().await.map_err(map_db_err)?;
    Ok(row.and_then(|r| r.1))
}

pub async fn list_profile_messages(
    pool: &PgPool,
    profile_id: Uuid,
    channel: Option<&str>,
    contact_id: Option<Uuid>,
    limit: i64,
) -> AppResult<Vec<MessageDto>> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let rows = sqlx::query_as::<_, MessageRow>(
        r#"
        SELECT id, profile_id, contact_id, campaign_id, automation_run_id, channel, direction,
               provider, provider_message_id, to_address, from_address, subject, body_preview,
               status, error_code, error_message, sent_at, delivered_at, read_at, created_at
        FROM messages
        WHERE profile_id = $1
          AND ($2::text IS NULL OR channel = $2)
          AND ($3::uuid IS NULL OR contact_id = $3)
        ORDER BY created_at DESC
        LIMIT $4
        "#,
    )
    .bind(profile_id)
    .bind(channel)
    .bind(contact_id)
    .bind(limit)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(rows.into_iter().map(Into::into).collect())
}

pub async fn record_webhook_event_if_new(
    pool: &PgPool,
    profile_id: Option<Uuid>,
    provider: &str,
    external_event_id: &str,
    event_type: &str,
    signature_valid: bool,
    payload_json: Value,
) -> AppResult<(Uuid, bool)> {
    let existing: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM webhook_events WHERE provider = $1 AND external_event_id = $2",
    )
    .bind(provider)
    .bind(external_event_id)
    .fetch_optional(pool)
    .await
    .map_err(map_db_err)?;

    if let Some((id,)) = existing {
        return Ok((id, false));
    }

    let id: (Uuid,) = sqlx::query_as(
        r#"
        INSERT INTO webhook_events (profile_id, provider, external_event_id, event_type, signature_valid, payload_json, status)
        VALUES ($1, $2, $3, $4, $5, $6, 'received')
        RETURNING id
        "#,
    )
    .bind(profile_id)
    .bind(provider)
    .bind(external_event_id)
    .bind(event_type)
    .bind(signature_valid)
    .bind(payload_json)
    .fetch_one(pool)
    .await
    .map_err(map_db_err)?;

    Ok((id.0, true))
}

pub async fn mark_webhook_event_processed(
    pool: &PgPool,
    event_id: Uuid,
    status: &str,
    error_message: Option<&str>,
) -> AppResult<()> {
    sqlx::query(
        "UPDATE webhook_events SET status = $2, error_message = $3, processed_at = NOW() WHERE id = $1",
    )
    .bind(event_id)
    .bind(status)
    .bind(error_message)
    .execute(pool)
    .await
    .map_err(map_db_err)?;
    Ok(())
}

pub async fn write_audit_log(
    pool: &PgPool,
    actor_user_id: Option<Uuid>,
    profile_id: Option<Uuid>,
    action: &str,
    resource_type: &str,
    resource_id: Option<&str>,
    metadata_json: Value,
    ip_address: Option<&str>,
) -> AppResult<()> {
    sqlx::query(
        r#"
        INSERT INTO audit_logs (actor_user_id, profile_id, action, resource_type, resource_id, metadata_json, ip_address)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
    )
    .bind(actor_user_id)
    .bind(profile_id)
    .bind(action)
    .bind(resource_type)
    .bind(resource_id)
    .bind(metadata_json)
    .bind(ip_address)
    .execute(pool)
    .await
    .map_err(map_db_err)?;
    Ok(())
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize, ToSchema)]
pub struct AuditLogDto {
    pub id: Uuid,
    pub actor_user_id: Option<Uuid>,
    pub profile_id: Option<Uuid>,
    pub action: String,
    pub resource_type: String,
    pub resource_id: Option<String>,
    pub metadata_json: Value,
    pub ip_address: Option<String>,
    pub created_at: DateTime<Utc>,
}

pub async fn list_audit_logs(
    pool: &PgPool,
    profile_id: Option<Uuid>,
    limit: i64,
) -> AppResult<Vec<AuditLogDto>> {
    sqlx::query_as::<_, AuditLogDto>(
        r#"
        SELECT id, actor_user_id, profile_id, action, resource_type, resource_id, metadata_json, ip_address, created_at
        FROM audit_logs
        WHERE ($1::uuid IS NULL OR profile_id = $1)
        ORDER BY created_at DESC
        LIMIT $2
        "#,
    )
    .bind(profile_id)
    .bind(limit)
    .fetch_all(pool)
    .await
    .map_err(map_db_err)
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize, ToSchema)]
pub struct SystemSettingsDto {
    pub app_name: String,
    pub branding_json: Value,
    pub public_url: String,
    pub default_timezone: String,
    pub default_locale: String,
    pub default_email_provider: String,
    pub rate_limits_json: Value,
    pub auth_settings_json: Value,
    pub provider_config_json: Value,
    pub data_retention_days: i32,
    pub backup_settings_json: Value,
    pub maintenance_mode: bool,
    pub updated_at: DateTime<Utc>,
}

pub async fn get_system_settings(pool: &PgPool) -> AppResult<SystemSettingsDto> {
    sqlx::query_as::<_, SystemSettingsDto>(
        r#"
        SELECT app_name, branding_json, public_url, default_timezone, default_locale,
               default_email_provider, rate_limits_json, auth_settings_json, provider_config_json,
               data_retention_days, backup_settings_json, maintenance_mode, updated_at
        FROM system_settings WHERE id = 1
        "#,
    )
    .fetch_one(pool)
    .await
    .map_err(map_db_err)
}

#[allow(clippy::too_many_arguments)]
pub async fn update_system_settings(
    pool: &PgPool,
    app_name: Option<&str>,
    public_url: Option<&str>,
    default_timezone: Option<&str>,
    default_locale: Option<&str>,
    default_email_provider: Option<&str>,
    rate_limits_json: Option<Value>,
    auth_settings_json: Option<Value>,
    provider_config_json: Option<Value>,
    data_retention_days: Option<i32>,
    backup_settings_json: Option<Value>,
    maintenance_mode: Option<bool>,
) -> AppResult<SystemSettingsDto> {
    sqlx::query_as::<_, SystemSettingsDto>(
        r#"
        UPDATE system_settings
        SET app_name = COALESCE($1, app_name),
            public_url = COALESCE($2, public_url),
            default_timezone = COALESCE($3, default_timezone),
            default_locale = COALESCE($4, default_locale),
            default_email_provider = COALESCE($5, default_email_provider),
            rate_limits_json = COALESCE($6, rate_limits_json),
            auth_settings_json = COALESCE($7, auth_settings_json),
            provider_config_json = COALESCE($8, provider_config_json),
            data_retention_days = COALESCE($9, data_retention_days),
            backup_settings_json = COALESCE($10, backup_settings_json),
            maintenance_mode = COALESCE($11, maintenance_mode),
            updated_at = NOW()
        WHERE id = 1
        RETURNING app_name, branding_json, public_url, default_timezone, default_locale,
                  default_email_provider, rate_limits_json, auth_settings_json, provider_config_json,
                  data_retention_days, backup_settings_json, maintenance_mode, updated_at
        "#,
    )
    .bind(app_name)
    .bind(public_url)
    .bind(default_timezone)
    .bind(default_locale)
    .bind(default_email_provider)
    .bind(rate_limits_json)
    .bind(auth_settings_json)
    .bind(provider_config_json)
    .bind(data_retention_days)
    .bind(backup_settings_json)
    .bind(maintenance_mode)
    .fetch_one(pool)
    .await
    .map_err(map_db_err)
}

pub async fn store_system_secret(
    pool: &PgPool,
    master_key: &[u8; 32],
    secret_key: &str,
    plaintext: &str,
) -> AppResult<()> {
    let (ciphertext, nonce) = encrypt_secret(master_key, plaintext)?;
    sqlx::query(
        r#"
        INSERT INTO system_secrets (secret_key, ciphertext, nonce, key_version, rotated_at)
        VALUES ($1, $2, $3, 1, NOW())
        ON CONFLICT (secret_key) DO UPDATE
        SET ciphertext = EXCLUDED.ciphertext,
            nonce = EXCLUDED.nonce,
            rotated_at = NOW()
        "#,
    )
    .bind(secret_key)
    .bind(ciphertext)
    .bind(nonce)
    .execute(pool)
    .await
    .map_err(map_db_err)?;
    Ok(())
}

pub async fn load_system_secret(
    pool: &PgPool,
    master_key: &[u8; 32],
    secret_key: &str,
) -> AppResult<Option<String>> {
    let row: Option<(Vec<u8>, Vec<u8>)> =
        sqlx::query_as("SELECT ciphertext, nonce FROM system_secrets WHERE secret_key = $1")
            .bind(secret_key)
            .fetch_optional(pool)
            .await
            .map_err(map_db_err)?;
    match row {
        Some((ct, nonce)) => Ok(Some(decrypt_secret(master_key, &ct, &nonce)?)),
        None => Ok(None),
    }
}

pub async fn delete_system_secret(pool: &PgPool, secret_key: &str) -> AppResult<()> {
    sqlx::query("DELETE FROM system_secrets WHERE secret_key = $1")
        .bind(secret_key)
        .execute(pool)
        .await
        .map_err(map_db_err)?;
    Ok(())
}

pub async fn list_stored_system_secret_keys(pool: &PgPool) -> AppResult<Vec<String>> {
    let rows: Vec<(String,)> =
        sqlx::query_as("SELECT secret_key FROM system_secrets ORDER BY secret_key ASC")
            .fetch_all(pool)
            .await
            .map_err(map_db_err)?;
    Ok(rows.into_iter().map(|r| r.0).collect())
}

pub async fn upsert_worker_heartbeat(
    pool: &PgPool,
    worker_id: &str,
    hostname: &str,
    active_jobs: i32,
    processed_delta: i64,
    failed_delta: i64,
) -> AppResult<()> {
    sqlx::query(
        r#"
        INSERT INTO worker_heartbeats (worker_id, hostname, status, active_jobs, processed_total, failed_total, last_seen_at)
        VALUES ($1, $2, 'healthy', $3, $4, $5, NOW())
        ON CONFLICT (worker_id) DO UPDATE
        SET hostname = EXCLUDED.hostname,
            status = 'healthy',
            active_jobs = EXCLUDED.active_jobs,
            processed_total = worker_heartbeats.processed_total + EXCLUDED.processed_total,
            failed_total = worker_heartbeats.failed_total + EXCLUDED.failed_total,
            last_seen_at = NOW()
        "#,
    )
    .bind(worker_id)
    .bind(hostname)
    .bind(active_jobs)
    .bind(processed_delta)
    .bind(failed_delta)
    .execute(pool)
    .await
    .map_err(map_db_err)?;
    Ok(())
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize, ToSchema)]
pub struct WorkerHeartbeatDto {
    pub worker_id: String,
    pub hostname: String,
    pub status: String,
    pub active_jobs: i32,
    pub processed_total: i64,
    pub failed_total: i64,
    pub last_seen_at: DateTime<Utc>,
    pub started_at: DateTime<Utc>,
}

pub async fn list_worker_heartbeats(pool: &PgPool) -> AppResult<Vec<WorkerHeartbeatDto>> {
    sqlx::query_as::<_, WorkerHeartbeatDto>(
        "SELECT worker_id, hostname, status, active_jobs, processed_total, failed_total, last_seen_at, started_at FROM worker_heartbeats ORDER BY last_seen_at DESC",
    )
    .fetch_all(pool)
    .await
    .map_err(map_db_err)
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct TimeSeriesPoint {
    pub day: String,
    pub email_sent: i64,
    pub whatsapp_sent: i64,
    pub failed: i64,
    pub delivered: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct GlobalMetricsDto {
    pub total_profiles: i64,
    pub active_profiles: i64,
    pub connected_gmail_accounts: i64,
    pub connected_whatsapp_accounts: i64,
    pub total_contacts: i64,
    pub total_emails_sent: i64,
    pub total_whatsapp_sent: i64,
    pub successful_messages: i64,
    pub failed_messages: i64,
    pub pending_jobs: i64,
    pub active_workflows: i64,
    pub time_series: Vec<TimeSeriesPoint>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ProfileMetricsDto {
    pub profile_id: Uuid,
    pub total_contacts: i64,
    pub emails_sent: i64,
    pub whatsapp_sent: i64,
    pub successful_messages: i64,
    pub delivered_messages: i64,
    pub read_messages: i64,
    pub failed_messages: i64,
    pub pending_jobs: i64,
    pub active_workflows: i64,
    pub workflow_runs: i64,
    pub campaigns_total: i64,
    pub time_series: Vec<TimeSeriesPoint>,
}

#[derive(Debug, Clone, FromRow)]
struct TimeSeriesRow {
    day: String,
    email_sent: i64,
    whatsapp_sent: i64,
    failed: i64,
    delivered: i64,
}

pub async fn get_global_metrics(pool: &PgPool, days: i32) -> AppResult<GlobalMetricsDto> {
    let mut tx = begin_admin_tx(pool).await?;
    let total_profiles: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM profiles")
        .fetch_one(&mut *tx)
        .await
        .map_err(map_db_err)?;
    let active_profiles: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM profiles WHERE status = 'active'")
            .fetch_one(&mut *tx)
            .await
            .map_err(map_db_err)?;
    let connected_gmail: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM integrations WHERE channel = 'email' AND provider = 'gmail' AND is_enabled = true AND connection_status = 'connected'",
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(map_db_err)?;
    let connected_wa: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM integrations WHERE channel = 'whatsapp' AND is_enabled = true AND connection_status = 'connected'",
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(map_db_err)?;
    let total_contacts: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM contacts")
        .fetch_one(&mut *tx)
        .await
        .map_err(map_db_err)?;
    let emails_sent: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM messages WHERE channel = 'email' AND direction = 'outbound' AND status IN ('sent', 'accepted', 'delivered', 'read')",
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(map_db_err)?;
    let wa_sent: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM messages WHERE channel = 'whatsapp' AND direction = 'outbound' AND status IN ('sent', 'accepted', 'delivered', 'read')",
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(map_db_err)?;
    let successful: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM messages WHERE direction = 'outbound' AND status IN ('sent', 'accepted', 'delivered', 'read')",
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(map_db_err)?;
    let failed: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM messages WHERE direction = 'outbound' AND status = 'failed'",
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(map_db_err)?;
    let pending_jobs: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM message_jobs WHERE status IN ('pending', 'processing', 'failed')",
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(map_db_err)?;
    let active_workflows: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM automation_workflows WHERE status = 'active'")
            .fetch_one(&mut *tx)
            .await
            .map_err(map_db_err)?;

    let series_rows = sqlx::query_as::<_, TimeSeriesRow>(
        r#"
        WITH days AS (
            SELECT generate_series(
                CURRENT_DATE - ($1::int - 1) * INTERVAL '1 day',
                CURRENT_DATE,
                INTERVAL '1 day'
            )::date AS d
        )
        SELECT to_char(days.d, 'YYYY-MM-DD') AS day,
               COALESCE(COUNT(*) FILTER (WHERE m.channel = 'email' AND m.status IN ('sent', 'accepted', 'delivered', 'read')), 0) AS email_sent,
               COALESCE(COUNT(*) FILTER (WHERE m.channel = 'whatsapp' AND m.status IN ('sent', 'accepted', 'delivered', 'read')), 0) AS whatsapp_sent,
               COALESCE(COUNT(*) FILTER (WHERE m.status = 'failed'), 0) AS failed,
               COALESCE(COUNT(*) FILTER (WHERE m.status IN ('delivered', 'read')), 0) AS delivered
        FROM days
        LEFT JOIN messages m ON m.created_at::date = days.d AND m.direction = 'outbound'
        GROUP BY days.d
        ORDER BY days.d ASC
        "#,
    )
    .bind(days.max(1).min(90))
    .fetch_all(&mut *tx)
    .await
    .map_err(map_db_err)?;

    tx.commit().await.map_err(map_db_err)?;
    Ok(GlobalMetricsDto {
        total_profiles: total_profiles.0,
        active_profiles: active_profiles.0,
        connected_gmail_accounts: connected_gmail.0,
        connected_whatsapp_accounts: connected_wa.0,
        total_contacts: total_contacts.0,
        total_emails_sent: emails_sent.0,
        total_whatsapp_sent: wa_sent.0,
        successful_messages: successful.0,
        failed_messages: failed.0,
        pending_jobs: pending_jobs.0,
        active_workflows: active_workflows.0,
        time_series: series_rows
            .into_iter()
            .map(|r| TimeSeriesPoint {
                day: r.day,
                email_sent: r.email_sent,
                whatsapp_sent: r.whatsapp_sent,
                failed: r.failed,
                delivered: r.delivered,
            })
            .collect(),
    })
}

pub async fn count_profile_messages_today(
    pool: &PgPool,
    profile_id: Uuid,
    channel: &str,
) -> AppResult<i64> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let cnt: (i64,) = sqlx::query_as(
        r#"
        SELECT COUNT(*)
        FROM messages
        WHERE profile_id = $1
          AND channel = $2
          AND direction = 'outbound'
          AND created_at >= date_trunc('day', NOW())
          AND status IN ('sent', 'accepted', 'delivered', 'read')
        "#,
    )
    .bind(profile_id)
    .bind(channel)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(cnt.0)
}

pub async fn get_profile_metrics(
    pool: &PgPool,
    profile_id: Uuid,
    days: i32,
) -> AppResult<ProfileMetricsDto> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let total_contacts: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM contacts WHERE profile_id = $1")
            .bind(profile_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(map_db_err)?;
    let emails_sent: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM messages WHERE profile_id = $1 AND channel = 'email' AND direction = 'outbound' AND status IN ('sent', 'accepted', 'delivered', 'read')",
    )
    .bind(profile_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_db_err)?;
    let wa_sent: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM messages WHERE profile_id = $1 AND channel = 'whatsapp' AND direction = 'outbound' AND status IN ('sent', 'accepted', 'delivered', 'read')",
    )
    .bind(profile_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_db_err)?;
    let successful: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM messages WHERE profile_id = $1 AND direction = 'outbound' AND status IN ('sent', 'accepted', 'delivered', 'read')",
    )
    .bind(profile_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_db_err)?;
    let delivered: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM messages WHERE profile_id = $1 AND direction = 'outbound' AND status IN ('delivered', 'read')",
    )
    .bind(profile_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_db_err)?;
    let read_msgs: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM messages WHERE profile_id = $1 AND direction = 'outbound' AND status = 'read'",
    )
    .bind(profile_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_db_err)?;
    let failed: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM messages WHERE profile_id = $1 AND direction = 'outbound' AND status = 'failed'",
    )
    .bind(profile_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_db_err)?;
    let pending_jobs: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM message_jobs WHERE profile_id = $1 AND status IN ('pending', 'processing', 'failed')",
    )
    .bind(profile_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_db_err)?;
    let active_workflows: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM automation_workflows WHERE profile_id = $1 AND status = 'active'",
    )
    .bind(profile_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_db_err)?;
    let workflow_runs: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM automation_runs WHERE profile_id = $1")
            .bind(profile_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(map_db_err)?;
    let campaigns_total: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM campaigns WHERE profile_id = $1")
            .bind(profile_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(map_db_err)?;

    let series_rows = sqlx::query_as::<_, TimeSeriesRow>(
        r#"
        WITH days AS (
            SELECT generate_series(
                CURRENT_DATE - ($2::int - 1) * INTERVAL '1 day',
                CURRENT_DATE,
                INTERVAL '1 day'
            )::date AS d
        )
        SELECT to_char(days.d, 'YYYY-MM-DD') AS day,
               COALESCE(COUNT(*) FILTER (WHERE m.channel = 'email' AND m.status IN ('sent', 'accepted', 'delivered', 'read')), 0) AS email_sent,
               COALESCE(COUNT(*) FILTER (WHERE m.channel = 'whatsapp' AND m.status IN ('sent', 'accepted', 'delivered', 'read')), 0) AS whatsapp_sent,
               COALESCE(COUNT(*) FILTER (WHERE m.status = 'failed'), 0) AS failed,
               COALESCE(COUNT(*) FILTER (WHERE m.status IN ('delivered', 'read')), 0) AS delivered
        FROM days
        LEFT JOIN messages m ON m.created_at::date = days.d AND m.profile_id = $1 AND m.direction = 'outbound'
        GROUP BY days.d
        ORDER BY days.d ASC
        "#,
    )
    .bind(profile_id)
    .bind(days.max(1).min(90))
    .fetch_all(&mut *tx)
    .await
    .map_err(map_db_err)?;

    tx.commit().await.map_err(map_db_err)?;
    Ok(ProfileMetricsDto {
        profile_id,
        total_contacts: total_contacts.0,
        emails_sent: emails_sent.0,
        whatsapp_sent: wa_sent.0,
        successful_messages: successful.0,
        delivered_messages: delivered.0,
        read_messages: read_msgs.0,
        failed_messages: failed.0,
        pending_jobs: pending_jobs.0,
        active_workflows: active_workflows.0,
        workflow_runs: workflow_runs.0,
        campaigns_total: campaigns_total.0,
        time_series: series_rows
            .into_iter()
            .map(|r| TimeSeriesPoint {
                day: r.day,
                email_sent: r.email_sent,
                whatsapp_sent: r.whatsapp_sent,
                failed: r.failed,
                delivered: r.delivered,
            })
            .collect(),
    })
}
