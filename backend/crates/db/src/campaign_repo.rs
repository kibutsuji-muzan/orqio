use crate::{begin_admin_tx, begin_profile_tx, map_db_err};
use chrono::{DateTime, Utc};
use orqio_core::{models::CampaignDto, AppError, AppResult};
use serde_json::Value;
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

#[derive(Debug, Clone, FromRow)]
struct CampaignRow {
    id: Uuid,
    profile_id: Uuid,
    name: String,
    channel: String,
    status: String,
    list_id: Option<Uuid>,
    tag_id: Option<Uuid>,
    email_template_id: Option<Uuid>,
    whatsapp_template_id: Option<Uuid>,
    subject_override: Option<String>,
    html_body_override: Option<String>,
    text_body_override: Option<String>,
    variables_json: Value,
    scheduled_at: Option<DateTime<Utc>>,
    started_at: Option<DateTime<Utc>>,
    completed_at: Option<DateTime<Utc>>,
    total_recipients: i32,
    sent_count: i32,
    delivered_count: i32,
    read_count: i32,
    failed_count: i32,
    skipped_count: i32,
    created_at: DateTime<Utc>,
}

impl From<CampaignRow> for CampaignDto {
    fn from(r: CampaignRow) -> Self {
        Self {
            id: r.id,
            profile_id: r.profile_id,
            name: r.name,
            channel: r.channel,
            status: r.status,
            list_id: r.list_id,
            tag_id: r.tag_id,
            email_template_id: r.email_template_id,
            whatsapp_template_id: r.whatsapp_template_id,
            subject_override: r.subject_override,
            html_body_override: r.html_body_override,
            text_body_override: r.text_body_override,
            variables_json: r.variables_json,
            scheduled_at: r.scheduled_at,
            started_at: r.started_at,
            completed_at: r.completed_at,
            total_recipients: r.total_recipients,
            sent_count: r.sent_count,
            delivered_count: r.delivered_count,
            read_count: r.read_count,
            failed_count: r.failed_count,
            skipped_count: r.skipped_count,
            created_at: r.created_at,
        }
    }
}

pub async fn list_campaigns(pool: &PgPool, profile_id: Uuid) -> AppResult<Vec<CampaignDto>> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let rows = sqlx::query_as::<_, CampaignRow>(
        r#"
        SELECT id, profile_id, name, channel, status, list_id, tag_id, email_template_id,
               whatsapp_template_id, subject_override, html_body_override, text_body_override,
               variables_json, scheduled_at, started_at, completed_at, total_recipients,
               sent_count, delivered_count, read_count, failed_count, skipped_count, created_at
        FROM campaigns
        WHERE profile_id = $1
        ORDER BY created_at DESC
        "#,
    )
    .bind(profile_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(rows.into_iter().map(Into::into).collect())
}

pub async fn get_campaign(
    pool: &PgPool,
    profile_id: Uuid,
    campaign_id: Uuid,
) -> AppResult<CampaignDto> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let row = sqlx::query_as::<_, CampaignRow>(
        r#"
        SELECT id, profile_id, name, channel, status, list_id, tag_id, email_template_id,
               whatsapp_template_id, subject_override, html_body_override, text_body_override,
               variables_json, scheduled_at, started_at, completed_at, total_recipients,
               sent_count, delivered_count, read_count, failed_count, skipped_count, created_at
        FROM campaigns
        WHERE profile_id = $1 AND id = $2
        "#,
    )
    .bind(profile_id)
    .bind(campaign_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    row.map(Into::into)
        .ok_or_else(|| AppError::NotFound("Campaign not found".into()))
}

pub async fn create_campaign(
    pool: &PgPool,
    profile_id: Uuid,
    name: &str,
    channel: &str,
    list_id: Option<Uuid>,
    tag_id: Option<Uuid>,
    email_template_id: Option<Uuid>,
    whatsapp_template_id: Option<Uuid>,
    subject_override: Option<&str>,
    html_body_override: Option<&str>,
    text_body_override: Option<&str>,
    variables_json: Value,
    scheduled_at: Option<DateTime<Utc>>,
    created_by: Uuid,
) -> AppResult<CampaignDto> {
    let status = if scheduled_at.is_some() { "scheduled" } else { "draft" };
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let row = sqlx::query_as::<_, CampaignRow>(
        r#"
        INSERT INTO campaigns (
            profile_id, name, channel, status, list_id, tag_id, email_template_id,
            whatsapp_template_id, subject_override, html_body_override, text_body_override,
            variables_json, scheduled_at, created_by
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
        RETURNING id, profile_id, name, channel, status, list_id, tag_id, email_template_id,
                  whatsapp_template_id, subject_override, html_body_override, text_body_override,
                  variables_json, scheduled_at, started_at, completed_at, total_recipients,
                  sent_count, delivered_count, read_count, failed_count, skipped_count, created_at
        "#,
    )
    .bind(profile_id)
    .bind(name.trim())
    .bind(channel)
    .bind(status)
    .bind(list_id)
    .bind(tag_id)
    .bind(email_template_id)
    .bind(whatsapp_template_id)
    .bind(subject_override)
    .bind(html_body_override)
    .bind(text_body_override)
    .bind(variables_json)
    .bind(scheduled_at)
    .bind(created_by)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(row.into())
}

#[derive(Debug, Clone)]
pub struct EligibleContact {
    pub id: Uuid,
    pub full_name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub company: Option<String>,
    pub address: Option<String>,
    pub custom_fields_json: Value,
    pub eligible: bool,
    pub skip_reason: Option<String>,
}

pub async fn resolve_campaign_recipients(
    pool: &PgPool,
    profile_id: Uuid,
    channel: &str,
    list_id: Option<Uuid>,
    tag_id: Option<Uuid>,
) -> AppResult<Vec<EligibleContact>> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let rows: Vec<(
        Uuid,
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Value,
        bool,
        bool,
        Option<String>,
        Option<String>,
    )> = sqlx::query_as(
        r#"
        SELECT c.id, c.full_name, c.email, c.phone, c.company, c.address, c.custom_fields_json,
               c.email_opt_in, c.whatsapp_opt_in, c.email_normalized, c.phone_normalized
        FROM contacts c
        WHERE c.profile_id = $1
          AND ($2::uuid IS NULL OR EXISTS (
              SELECT 1 FROM contact_list_members clm WHERE clm.list_id = $2 AND clm.contact_id = c.id
          ))
          AND ($3::uuid IS NULL OR EXISTS (
              SELECT 1 FROM contact_tag_assignments cta WHERE cta.tag_id = $3 AND cta.contact_id = c.id
          ))
        ORDER BY c.created_at ASC
        "#,
    )
    .bind(profile_id)
    .bind(list_id)
    .bind(tag_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_db_err)?;

    let suppressed: Vec<(String,)> = sqlx::query_as(
        "SELECT identifier_normalized FROM suppression_entries WHERE profile_id = $1 AND channel = $2",
    )
    .bind(profile_id)
    .bind(channel)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;

    let suppressed_set: std::collections::HashSet<String> =
        suppressed.into_iter().map(|s| s.0).collect();

    let mut out = Vec::with_capacity(rows.len());
    for (id, full_name, email, phone, company, address, cf, email_ok, wa_ok, email_n, phone_n) in
        rows
    {
        let (eligible, skip_reason) = if channel == "email" {
            if email.as_deref().unwrap_or("").is_empty() {
                (false, Some("missing_email".into()))
            } else if !email_ok {
                (false, Some("no_email_consent".into()))
            } else if email_n.as_deref().map(|e| suppressed_set.contains(e)).unwrap_or(false) {
                (false, Some("suppressed".into()))
            } else {
                (true, None)
            }
        } else if phone.as_deref().unwrap_or("").is_empty() {
            (false, Some("missing_phone".into()))
        } else if !wa_ok {
            (false, Some("no_whatsapp_consent".into()))
        } else if phone_n.as_deref().map(|p| suppressed_set.contains(p)).unwrap_or(false) {
            (false, Some("suppressed".into()))
        } else {
            (true, None)
        };

        out.push(EligibleContact {
            id,
            full_name,
            email,
            phone,
            company,
            address,
            custom_fields_json: cf,
            eligible,
            skip_reason,
        });
    }
    Ok(out)
}

pub async fn update_campaign_status(
    pool: &PgPool,
    profile_id: Uuid,
    campaign_id: Uuid,
    status: &str,
) -> AppResult<CampaignDto> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let row = sqlx::query_as::<_, CampaignRow>(
        r#"
        UPDATE campaigns
        SET status = $3,
            started_at = CASE WHEN $3 = 'running' AND started_at IS NULL THEN NOW() ELSE started_at END,
            completed_at = CASE WHEN $3 IN ('completed', 'cancelled', 'failed') THEN NOW() ELSE completed_at END
        WHERE profile_id = $1 AND id = $2
        RETURNING id, profile_id, name, channel, status, list_id, tag_id, email_template_id,
                  whatsapp_template_id, subject_override, html_body_override, text_body_override,
                  variables_json, scheduled_at, started_at, completed_at, total_recipients,
                  sent_count, delivered_count, read_count, failed_count, skipped_count, created_at
        "#,
    )
    .bind(profile_id)
    .bind(campaign_id)
    .bind(status)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    row.map(Into::into)
        .ok_or_else(|| AppError::NotFound("Campaign not found".into()))
}

pub async fn cancel_campaign_jobs(
    pool: &PgPool,
    profile_id: Uuid,
    campaign_id: Uuid,
) -> AppResult<()> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    sqlx::query(
        "UPDATE message_jobs SET status = 'cancelled' WHERE profile_id = $1 AND campaign_id = $2 AND status IN ('pending', 'failed')",
    )
    .bind(profile_id)
    .bind(campaign_id)
    .execute(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(())
}

pub async fn fetch_due_scheduled_campaigns(pool: &PgPool) -> AppResult<Vec<CampaignDto>> {
    let mut tx = begin_admin_tx(pool).await?;
    let rows = sqlx::query_as::<_, CampaignRow>(
        r#"
        SELECT id, profile_id, name, channel, status, list_id, tag_id, email_template_id,
               whatsapp_template_id, subject_override, html_body_override, text_body_override,
               variables_json, scheduled_at, started_at, completed_at, total_recipients,
               sent_count, delivered_count, read_count, failed_count, skipped_count, created_at
        FROM campaigns
        WHERE status = 'scheduled' AND scheduled_at <= NOW()
        FOR UPDATE SKIP LOCKED
        LIMIT 20
        "#,
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(rows.into_iter().map(Into::into).collect())
}

pub async fn set_campaign_totals(
    pool: &PgPool,
    profile_id: Uuid,
    campaign_id: Uuid,
    total_recipients: i32,
    skipped_count: i32,
) -> AppResult<()> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    sqlx::query(
        "UPDATE campaigns SET total_recipients = $3, skipped_count = $4 WHERE profile_id = $1 AND id = $2",
    )
    .bind(profile_id)
    .bind(campaign_id)
    .bind(total_recipients)
    .bind(skipped_count)
    .execute(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(())
}

pub async fn upsert_campaign_recipient(
    pool: &PgPool,
    profile_id: Uuid,
    campaign_id: Uuid,
    contact_id: Uuid,
    status: &str,
    skip_reason: Option<&str>,
) -> AppResult<()> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    sqlx::query(
        r#"
        INSERT INTO campaign_recipients (campaign_id, profile_id, contact_id, status, skip_reason)
        VALUES ($1, $2, $3, $4, $5)
        ON CONFLICT (campaign_id, contact_id) DO UPDATE
        SET status = EXCLUDED.status, skip_reason = EXCLUDED.skip_reason
        "#,
    )
    .bind(campaign_id)
    .bind(profile_id)
    .bind(contact_id)
    .bind(status)
    .bind(skip_reason)
    .execute(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(())
}

pub async fn refresh_campaign_counters(
    pool: &PgPool,
    profile_id: Uuid,
    campaign_id: Uuid,
) -> AppResult<()> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    sqlx::query(
        r#"
        UPDATE campaigns c
        SET sent_count = (SELECT COUNT(*)::int FROM messages m WHERE m.campaign_id = c.id AND m.status IN ('sent', 'accepted', 'delivered', 'read')),
            delivered_count = (SELECT COUNT(*)::int FROM messages m WHERE m.campaign_id = c.id AND m.status IN ('delivered', 'read')),
            read_count = (SELECT COUNT(*)::int FROM messages m WHERE m.campaign_id = c.id AND m.status = 'read'),
            failed_count = (SELECT COUNT(*)::int FROM messages m WHERE m.campaign_id = c.id AND m.status = 'failed'),
            status = CASE
                WHEN c.status = 'running' AND NOT EXISTS (
                    SELECT 1 FROM message_jobs mj WHERE mj.campaign_id = c.id AND mj.status IN ('pending', 'processing')
                ) THEN 'completed'
                ELSE c.status
            END,
            completed_at = CASE
                WHEN c.status = 'running' AND NOT EXISTS (
                    SELECT 1 FROM message_jobs mj WHERE mj.campaign_id = c.id AND mj.status IN ('pending', 'processing')
                ) THEN COALESCE(c.completed_at, NOW())
                ELSE c.completed_at
            END
        WHERE c.profile_id = $1 AND c.id = $2
        "#,
    )
    .bind(profile_id)
    .bind(campaign_id)
    .execute(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(())
}
