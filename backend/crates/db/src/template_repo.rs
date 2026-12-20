use crate::{begin_profile_tx, map_db_err};
use chrono::{DateTime, Utc};
use orqio_core::{
    models::{EmailTemplateDto, WhatsAppTemplateDto},
    normalize::extract_template_variables,
    AppError, AppResult,
};
use serde_json::Value;
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

#[derive(Debug, Clone, FromRow)]
struct EmailTemplateRow {
    id: Uuid,
    profile_id: Uuid,
    name: String,
    subject: String,
    html_body: String,
    text_body: String,
    variables_json: Value,
    status: String,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<EmailTemplateRow> for EmailTemplateDto {
    fn from(r: EmailTemplateRow) -> Self {
        Self {
            id: r.id,
            profile_id: r.profile_id,
            name: r.name,
            subject: r.subject,
            html_body: r.html_body,
            text_body: r.text_body,
            variables_json: r.variables_json,
            status: r.status,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(Debug, Clone, FromRow)]
struct WhatsAppTemplateRow {
    id: Uuid,
    profile_id: Uuid,
    name: String,
    language: String,
    category: String,
    status: String,
    components_json: Value,
    meta_template_id: Option<String>,
    last_synced_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

impl From<WhatsAppTemplateRow> for WhatsAppTemplateDto {
    fn from(r: WhatsAppTemplateRow) -> Self {
        Self {
            id: r.id,
            profile_id: r.profile_id,
            name: r.name,
            language: r.language,
            category: r.category,
            status: r.status,
            components_json: r.components_json,
            meta_template_id: r.meta_template_id,
            last_synced_at: r.last_synced_at,
            created_at: r.created_at,
        }
    }
}

pub async fn list_email_templates(
    pool: &PgPool,
    profile_id: Uuid,
) -> AppResult<Vec<EmailTemplateDto>> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let rows = sqlx::query_as::<_, EmailTemplateRow>(
        "SELECT id, profile_id, name, subject, html_body, text_body, variables_json, status, created_at, updated_at FROM email_templates WHERE profile_id = $1 ORDER BY updated_at DESC",
    )
    .bind(profile_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(rows.into_iter().map(Into::into).collect())
}

pub async fn get_email_template(
    pool: &PgPool,
    profile_id: Uuid,
    template_id: Uuid,
) -> AppResult<EmailTemplateDto> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let row = sqlx::query_as::<_, EmailTemplateRow>(
        "SELECT id, profile_id, name, subject, html_body, text_body, variables_json, status, created_at, updated_at FROM email_templates WHERE profile_id = $1 AND id = $2",
    )
    .bind(profile_id)
    .bind(template_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    row.map(Into::into)
        .ok_or_else(|| AppError::NotFound("Email template not found".into()))
}

pub async fn create_email_template(
    pool: &PgPool,
    profile_id: Uuid,
    name: &str,
    subject: &str,
    html_body: &str,
    text_body: &str,
    status: &str,
) -> AppResult<EmailTemplateDto> {
    let vars = extract_template_variables(&[subject, html_body, text_body]);
    let vars_json = serde_json::to_value(vars).unwrap_or_else(|_| Value::Array(vec![]));
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let row = sqlx::query_as::<_, EmailTemplateRow>(
        r#"
        INSERT INTO email_templates (profile_id, name, subject, html_body, text_body, variables_json, status)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        RETURNING id, profile_id, name, subject, html_body, text_body, variables_json, status, created_at, updated_at
        "#,
    )
    .bind(profile_id)
    .bind(name.trim())
    .bind(subject)
    .bind(html_body)
    .bind(text_body)
    .bind(vars_json)
    .bind(status)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(row.into())
}

pub async fn update_email_template(
    pool: &PgPool,
    profile_id: Uuid,
    template_id: Uuid,
    name: Option<&str>,
    subject: Option<&str>,
    html_body: Option<&str>,
    text_body: Option<&str>,
    status: Option<&str>,
) -> AppResult<EmailTemplateDto> {
    let existing = get_email_template(pool, profile_id, template_id).await?;
    let next_subj = subject.unwrap_or(&existing.subject);
    let next_html = html_body.unwrap_or(&existing.html_body);
    let next_text = text_body.unwrap_or(&existing.text_body);
    let vars = extract_template_variables(&[next_subj, next_html, next_text]);
    let vars_json = serde_json::to_value(vars).unwrap_or_else(|_| Value::Array(vec![]));

    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let row = sqlx::query_as::<_, EmailTemplateRow>(
        r#"
        UPDATE email_templates
        SET name = COALESCE($3, name),
            subject = $4,
            html_body = $5,
            text_body = $6,
            variables_json = $7,
            status = COALESCE($8, status)
        WHERE profile_id = $1 AND id = $2
        RETURNING id, profile_id, name, subject, html_body, text_body, variables_json, status, created_at, updated_at
        "#,
    )
    .bind(profile_id)
    .bind(template_id)
    .bind(name)
    .bind(next_subj)
    .bind(next_html)
    .bind(next_text)
    .bind(vars_json)
    .bind(status)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(row.into())
}

pub async fn delete_email_template(
    pool: &PgPool,
    profile_id: Uuid,
    template_id: Uuid,
) -> AppResult<()> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let res = sqlx::query("DELETE FROM email_templates WHERE profile_id = $1 AND id = $2")
        .bind(profile_id)
        .bind(template_id)
        .execute(&mut *tx)
        .await
        .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("Email template not found".into()));
    }
    Ok(())
}

pub async fn list_whatsapp_templates(
    pool: &PgPool,
    profile_id: Uuid,
) -> AppResult<Vec<WhatsAppTemplateDto>> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let rows = sqlx::query_as::<_, WhatsAppTemplateRow>(
        "SELECT id, profile_id, name, language, category, status, components_json, meta_template_id, last_synced_at, created_at FROM whatsapp_templates WHERE profile_id = $1 ORDER BY updated_at DESC",
    )
    .bind(profile_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(rows.into_iter().map(Into::into).collect())
}

pub async fn get_whatsapp_template(
    pool: &PgPool,
    profile_id: Uuid,
    template_id: Uuid,
) -> AppResult<WhatsAppTemplateDto> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let row = sqlx::query_as::<_, WhatsAppTemplateRow>(
        "SELECT id, profile_id, name, language, category, status, components_json, meta_template_id, last_synced_at, created_at FROM whatsapp_templates WHERE profile_id = $1 AND id = $2",
    )
    .bind(profile_id)
    .bind(template_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    row.map(Into::into)
        .ok_or_else(|| AppError::NotFound("WhatsApp template not found".into()))
}

pub async fn upsert_whatsapp_template(
    pool: &PgPool,
    profile_id: Uuid,
    name: &str,
    language: &str,
    category: &str,
    status: &str,
    components_json: Value,
    meta_template_id: Option<&str>,
    synced: bool,
) -> AppResult<WhatsAppTemplateDto> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let row = sqlx::query_as::<_, WhatsAppTemplateRow>(
        r#"
        INSERT INTO whatsapp_templates (
            profile_id, name, language, category, status, components_json, meta_template_id, last_synced_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, CASE WHEN $8 THEN NOW() ELSE NULL END)
        ON CONFLICT (profile_id, name, language) DO UPDATE
        SET category = EXCLUDED.category,
            status = EXCLUDED.status,
            components_json = EXCLUDED.components_json,
            meta_template_id = COALESCE(EXCLUDED.meta_template_id, whatsapp_templates.meta_template_id),
            last_synced_at = CASE WHEN $8 THEN NOW() ELSE whatsapp_templates.last_synced_at END
        RETURNING id, profile_id, name, language, category, status, components_json, meta_template_id, last_synced_at, created_at
        "#,
    )
    .bind(profile_id)
    .bind(name.trim())
    .bind(language.trim())
    .bind(category)
    .bind(status)
    .bind(components_json)
    .bind(meta_template_id)
    .bind(synced)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(row.into())
}

pub async fn delete_whatsapp_template(
    pool: &PgPool,
    profile_id: Uuid,
    template_id: Uuid,
) -> AppResult<()> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let res = sqlx::query("DELETE FROM whatsapp_templates WHERE profile_id = $1 AND id = $2")
        .bind(profile_id)
        .bind(template_id)
        .execute(&mut *tx)
        .await
        .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("WhatsApp template not found".into()));
    }
    Ok(())
}
