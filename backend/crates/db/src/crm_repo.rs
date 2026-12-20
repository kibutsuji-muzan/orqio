use crate::{begin_profile_tx, map_db_err};
use chrono::{DateTime, Utc};
use orqio_core::{
    models::ContactDto,
    normalize::{normalize_email, normalize_phone},
    AppError, AppResult,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, FromRow)]
struct ContactRow {
    id: Uuid,
    profile_id: Uuid,
    full_name: String,
    email: Option<String>,
    phone: Option<String>,
    company: Option<String>,
    address: Option<String>,
    notes: Option<String>,
    source: String,
    custom_fields_json: Value,
    email_opt_in: bool,
    whatsapp_opt_in: bool,
    last_contacted_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<ContactRow> for ContactDto {
    fn from(r: ContactRow) -> Self {
        Self {
            id: r.id,
            profile_id: r.profile_id,
            full_name: r.full_name,
            email: r.email,
            phone: r.phone,
            company: r.company,
            address: r.address,
            notes: r.notes,
            source: r.source,
            custom_fields_json: r.custom_fields_json,
            email_opt_in: r.email_opt_in,
            whatsapp_opt_in: r.whatsapp_opt_in,
            last_contacted_at: r.last_contacted_at,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize, ToSchema)]
pub struct ContactListDto {
    pub id: Uuid,
    pub profile_id: Uuid,
    pub name: String,
    pub description: String,
    pub is_dynamic: bool,
    pub filter_json: Value,
    pub member_count: i64,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize, ToSchema)]
pub struct ContactTagDto {
    pub id: Uuid,
    pub profile_id: Uuid,
    pub name: String,
    pub color: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize, ToSchema)]
pub struct CustomFieldDefDto {
    pub id: Uuid,
    pub profile_id: Uuid,
    pub field_key: String,
    pub label: String,
    pub field_type: String,
    pub options_json: Value,
    pub is_required: bool,
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize, ToSchema)]
pub struct SuppressionEntryDto {
    pub id: Uuid,
    pub profile_id: Uuid,
    pub channel: String,
    pub identifier_normalized: String,
    pub reason: String,
    pub source: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize, ToSchema)]
pub struct ConsentRecordDto {
    pub id: Uuid,
    pub profile_id: Uuid,
    pub contact_id: Uuid,
    pub channel: String,
    pub status: String,
    pub source: String,
    pub recorded_at: DateTime<Utc>,
}

pub async fn list_contacts(
    pool: &PgPool,
    profile_id: Uuid,
    search: Option<&str>,
    list_id: Option<Uuid>,
    tag_id: Option<Uuid>,
    limit: i64,
    offset: i64,
) -> AppResult<(Vec<ContactDto>, i64)> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let search_like = search.map(|s| format!("%{}%", s.trim().to_lowercase()));

    let rows = sqlx::query_as::<_, ContactRow>(
        r#"
        SELECT c.id, c.profile_id, c.full_name, c.email, c.phone, c.company, c.address, c.notes,
               c.source, c.custom_fields_json, c.email_opt_in, c.whatsapp_opt_in,
               c.last_contacted_at, c.created_at, c.updated_at
        FROM contacts c
        WHERE c.profile_id = $1
          AND ($2::text IS NULL OR (
              LOWER(c.full_name) LIKE $2
              OR LOWER(COALESCE(c.email, '')) LIKE $2
              OR LOWER(COALESCE(c.phone, '')) LIKE $2
              OR LOWER(COALESCE(c.company, '')) LIKE $2
          ))
          AND ($3::uuid IS NULL OR EXISTS (
              SELECT 1 FROM contact_list_members clm WHERE clm.list_id = $3 AND clm.contact_id = c.id
          ))
          AND ($4::uuid IS NULL OR EXISTS (
              SELECT 1 FROM contact_tag_assignments cta WHERE cta.tag_id = $4 AND cta.contact_id = c.id
          ))
        ORDER BY c.created_at DESC
        LIMIT $5 OFFSET $6
        "#,
    )
    .bind(profile_id)
    .bind(&search_like)
    .bind(list_id)
    .bind(tag_id)
    .bind(limit)
    .bind(offset)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_db_err)?;

    let total: (i64,) = sqlx::query_as(
        r#"
        SELECT COUNT(*)
        FROM contacts c
        WHERE c.profile_id = $1
          AND ($2::text IS NULL OR (
              LOWER(c.full_name) LIKE $2
              OR LOWER(COALESCE(c.email, '')) LIKE $2
              OR LOWER(COALESCE(c.phone, '')) LIKE $2
              OR LOWER(COALESCE(c.company, '')) LIKE $2
          ))
          AND ($3::uuid IS NULL OR EXISTS (
              SELECT 1 FROM contact_list_members clm WHERE clm.list_id = $3 AND clm.contact_id = c.id
          ))
          AND ($4::uuid IS NULL OR EXISTS (
              SELECT 1 FROM contact_tag_assignments cta WHERE cta.tag_id = $4 AND cta.contact_id = c.id
          ))
        "#,
    )
    .bind(profile_id)
    .bind(&search_like)
    .bind(list_id)
    .bind(tag_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_db_err)?;

    tx.commit().await.map_err(map_db_err)?;
    Ok((rows.into_iter().map(Into::into).collect(), total.0))
}

pub async fn get_contact(
    pool: &PgPool,
    profile_id: Uuid,
    contact_id: Uuid,
) -> AppResult<ContactDto> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let row = sqlx::query_as::<_, ContactRow>(
        r#"
        SELECT id, profile_id, full_name, email, phone, company, address, notes,
               source, custom_fields_json, email_opt_in, whatsapp_opt_in,
               last_contacted_at, created_at, updated_at
        FROM contacts
        WHERE profile_id = $1 AND id = $2
        "#,
    )
    .bind(profile_id)
    .bind(contact_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    row.map(Into::into)
        .ok_or_else(|| AppError::NotFound("Contact not found".into()))
}

pub async fn create_contact(
    pool: &PgPool,
    profile_id: Uuid,
    full_name: &str,
    email: Option<&str>,
    phone: Option<&str>,
    company: Option<&str>,
    address: Option<&str>,
    notes: Option<&str>,
    source: &str,
    custom_fields_json: Value,
    email_opt_in: bool,
    whatsapp_opt_in: bool,
) -> AppResult<ContactDto> {
    let email_norm = email.and_then(normalize_email);
    let phone_norm = phone.and_then(normalize_phone);

    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let row = sqlx::query_as::<_, ContactRow>(
        r#"
        INSERT INTO contacts (
            profile_id, full_name, email, email_normalized, phone, phone_normalized,
            company, address, notes, source, custom_fields_json, email_opt_in, whatsapp_opt_in
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
        RETURNING id, profile_id, full_name, email, phone, company, address, notes,
                  source, custom_fields_json, email_opt_in, whatsapp_opt_in,
                  last_contacted_at, created_at, updated_at
        "#,
    )
    .bind(profile_id)
    .bind(full_name.trim())
    .bind(email.map(str::trim).filter(|s| !s.is_empty()))
    .bind(email_norm)
    .bind(phone.map(str::trim).filter(|s| !s.is_empty()))
    .bind(phone_norm)
    .bind(company.map(str::trim).filter(|s| !s.is_empty()))
    .bind(address.map(str::trim).filter(|s| !s.is_empty()))
    .bind(notes)
    .bind(source)
    .bind(custom_fields_json)
    .bind(email_opt_in)
    .bind(whatsapp_opt_in)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_db_err)?;

    sqlx::query(
        r#"
        INSERT INTO consent_records (profile_id, contact_id, channel, status, source)
        VALUES ($1, $2, 'email', $3, $4), ($1, $2, 'whatsapp', $5, $4)
        "#,
    )
    .bind(profile_id)
    .bind(row.id)
    .bind(if email_opt_in { "opted_in" } else { "opted_out" })
    .bind(source)
    .bind(if whatsapp_opt_in { "opted_in" } else { "opted_out" })
    .execute(&mut *tx)
    .await
    .map_err(map_db_err)?;

    tx.commit().await.map_err(map_db_err)?;
    Ok(row.into())
}

pub async fn update_contact(
    pool: &PgPool,
    profile_id: Uuid,
    contact_id: Uuid,
    full_name: Option<&str>,
    email: Option<&str>,
    phone: Option<&str>,
    company: Option<&str>,
    address: Option<&str>,
    notes: Option<&str>,
    custom_fields_json: Option<Value>,
    email_opt_in: Option<bool>,
    whatsapp_opt_in: Option<bool>,
) -> AppResult<ContactDto> {
    let email_norm = email.map(|e| normalize_email(e));
    let phone_norm = phone.map(|p| normalize_phone(p));

    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let row = sqlx::query_as::<_, ContactRow>(
        r#"
        UPDATE contacts
        SET full_name = COALESCE($3, full_name),
            email = COALESCE($4, email),
            email_normalized = CASE WHEN $4 IS NOT NULL THEN $5 ELSE email_normalized END,
            phone = COALESCE($6, phone),
            phone_normalized = CASE WHEN $6 IS NOT NULL THEN $7 ELSE phone_normalized END,
            company = COALESCE($8, company),
            address = COALESCE($9, address),
            notes = COALESCE($10, notes),
            custom_fields_json = COALESCE($11, custom_fields_json),
            email_opt_in = COALESCE($12, email_opt_in),
            whatsapp_opt_in = COALESCE($13, whatsapp_opt_in)
        WHERE profile_id = $1 AND id = $2
        RETURNING id, profile_id, full_name, email, phone, company, address, notes,
                  source, custom_fields_json, email_opt_in, whatsapp_opt_in,
                  last_contacted_at, created_at, updated_at
        "#,
    )
    .bind(profile_id)
    .bind(contact_id)
    .bind(full_name)
    .bind(email)
    .bind(email_norm.flatten())
    .bind(phone)
    .bind(phone_norm.flatten())
    .bind(company)
    .bind(address)
    .bind(notes)
    .bind(custom_fields_json)
    .bind(email_opt_in)
    .bind(whatsapp_opt_in)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_db_err)?;

    tx.commit().await.map_err(map_db_err)?;
    row.map(Into::into)
        .ok_or_else(|| AppError::NotFound("Contact not found".into()))
}

pub async fn delete_contact(pool: &PgPool, profile_id: Uuid, contact_id: Uuid) -> AppResult<()> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let res = sqlx::query("DELETE FROM contacts WHERE profile_id = $1 AND id = $2")
        .bind(profile_id)
        .bind(contact_id)
        .execute(&mut *tx)
        .await
        .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("Contact not found".into()));
    }
    Ok(())
}

pub async fn is_recipient_suppressed(
    pool: &PgPool,
    profile_id: Uuid,
    channel: &str,
    identifier: &str,
) -> AppResult<bool> {
    let normalized = if channel == "email" {
        normalize_email(identifier).unwrap_or_else(|| identifier.trim().to_lowercase())
    } else {
        normalize_phone(identifier).unwrap_or_else(|| identifier.trim().to_string())
    };
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let exists: Option<(Uuid,)> = sqlx::query_as(
        r#"
        SELECT id FROM suppression_entries
        WHERE profile_id = $1 AND channel = $2 AND identifier_normalized = $3
        "#,
    )
    .bind(profile_id)
    .bind(channel)
    .bind(normalized)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(exists.is_some())
}

pub async fn add_suppression_entry(
    pool: &PgPool,
    profile_id: Uuid,
    channel: &str,
    identifier: &str,
    reason: &str,
    source: &str,
) -> AppResult<SuppressionEntryDto> {
    let normalized = if channel == "email" {
        normalize_email(identifier)
            .ok_or_else(|| AppError::Validation("Invalid email for suppression".into()))?
    } else {
        normalize_phone(identifier)
            .ok_or_else(|| AppError::Validation("Invalid phone for suppression".into()))?
    };

    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let row = sqlx::query_as::<_, SuppressionEntryDto>(
        r#"
        INSERT INTO suppression_entries (profile_id, channel, identifier_normalized, reason, source)
        VALUES ($1, $2, $3, $4, $5)
        ON CONFLICT (profile_id, channel, identifier_normalized) DO UPDATE
        SET reason = EXCLUDED.reason, source = EXCLUDED.source
        RETURNING id, profile_id, channel, identifier_normalized, reason, source, created_at
        "#,
    )
    .bind(profile_id)
    .bind(channel)
    .bind(&normalized)
    .bind(reason)
    .bind(source)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_db_err)?;

    if channel == "email" {
        sqlx::query("UPDATE contacts SET email_opt_in = false WHERE profile_id = $1 AND email_normalized = $2")
            .bind(profile_id)
            .bind(&normalized)
            .execute(&mut *tx)
            .await
            .map_err(map_db_err)?;
    } else {
        sqlx::query("UPDATE contacts SET whatsapp_opt_in = false WHERE profile_id = $1 AND phone_normalized = $2")
            .bind(profile_id)
            .bind(&normalized)
            .execute(&mut *tx)
            .await
            .map_err(map_db_err)?;
    }

    tx.commit().await.map_err(map_db_err)?;
    Ok(row)
}

pub async fn list_suppressions(
    pool: &PgPool,
    profile_id: Uuid,
) -> AppResult<Vec<SuppressionEntryDto>> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let rows = sqlx::query_as::<_, SuppressionEntryDto>(
        "SELECT id, profile_id, channel, identifier_normalized, reason, source, created_at FROM suppression_entries WHERE profile_id = $1 ORDER BY created_at DESC",
    )
    .bind(profile_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(rows)
}

pub async fn remove_suppression_entry(
    pool: &PgPool,
    profile_id: Uuid,
    entry_id: Uuid,
) -> AppResult<()> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    sqlx::query("DELETE FROM suppression_entries WHERE profile_id = $1 AND id = $2")
        .bind(profile_id)
        .bind(entry_id)
        .execute(&mut *tx)
        .await
        .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(())
}

pub async fn list_contact_lists(pool: &PgPool, profile_id: Uuid) -> AppResult<Vec<ContactListDto>> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let rows = sqlx::query_as::<_, ContactListDto>(
        r#"
        SELECT l.id, l.profile_id, l.name, l.description, l.is_dynamic, l.filter_json,
               COUNT(clm.contact_id) AS member_count, l.created_at
        FROM contact_lists l
        LEFT JOIN contact_list_members clm ON clm.list_id = l.id
        WHERE l.profile_id = $1
        GROUP BY l.id
        ORDER BY l.created_at DESC
        "#,
    )
    .bind(profile_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(rows)
}

pub async fn create_contact_list(
    pool: &PgPool,
    profile_id: Uuid,
    name: &str,
    description: &str,
    is_dynamic: bool,
    filter_json: Value,
) -> AppResult<ContactListDto> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let id: (Uuid,) = sqlx::query_as(
        r#"
        INSERT INTO contact_lists (profile_id, name, description, is_dynamic, filter_json)
        VALUES ($1, $2, $3, $4, $5)
        RETURNING id
        "#,
    )
    .bind(profile_id)
    .bind(name.trim())
    .bind(description.trim())
    .bind(is_dynamic)
    .bind(filter_json)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_db_err)?;

    let dto = sqlx::query_as::<_, ContactListDto>(
        r#"
        SELECT l.id, l.profile_id, l.name, l.description, l.is_dynamic, l.filter_json,
               0::bigint AS member_count, l.created_at
        FROM contact_lists l WHERE l.id = $1
        "#,
    )
    .bind(id.0)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(dto)
}

pub async fn add_contact_to_list(
    pool: &PgPool,
    profile_id: Uuid,
    list_id: Uuid,
    contact_id: Uuid,
) -> AppResult<()> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    sqlx::query(
        r#"
        INSERT INTO contact_list_members (list_id, contact_id, profile_id)
        VALUES ($1, $2, $3)
        ON CONFLICT (list_id, contact_id) DO NOTHING
        "#,
    )
    .bind(list_id)
    .bind(contact_id)
    .bind(profile_id)
    .execute(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(())
}

pub async fn remove_contact_from_list(
    pool: &PgPool,
    profile_id: Uuid,
    list_id: Uuid,
    contact_id: Uuid,
) -> AppResult<()> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    sqlx::query(
        "DELETE FROM contact_list_members WHERE profile_id = $1 AND list_id = $2 AND contact_id = $3",
    )
    .bind(profile_id)
    .bind(list_id)
    .bind(contact_id)
    .execute(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(())
}

pub async fn list_tags(pool: &PgPool, profile_id: Uuid) -> AppResult<Vec<ContactTagDto>> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let rows = sqlx::query_as::<_, ContactTagDto>(
        "SELECT id, profile_id, name, color, created_at FROM contact_tags WHERE profile_id = $1 ORDER BY name ASC",
    )
    .bind(profile_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(rows)
}

pub async fn create_or_get_tag(
    pool: &PgPool,
    profile_id: Uuid,
    name: &str,
    color: Option<&str>,
) -> AppResult<ContactTagDto> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let row = sqlx::query_as::<_, ContactTagDto>(
        r#"
        INSERT INTO contact_tags (profile_id, name, color)
        VALUES ($1, $2, $3)
        ON CONFLICT (profile_id, name) DO UPDATE SET name = EXCLUDED.name
        RETURNING id, profile_id, name, color, created_at
        "#,
    )
    .bind(profile_id)
    .bind(name.trim())
    .bind(color.unwrap_or("#10b981"))
    .fetch_one(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(row)
}

pub async fn assign_tag_to_contact(
    pool: &PgPool,
    profile_id: Uuid,
    tag_id: Uuid,
    contact_id: Uuid,
) -> AppResult<()> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    sqlx::query(
        r#"
        INSERT INTO contact_tag_assignments (tag_id, contact_id, profile_id)
        VALUES ($1, $2, $3)
        ON CONFLICT (tag_id, contact_id) DO NOTHING
        "#,
    )
    .bind(tag_id)
    .bind(contact_id)
    .bind(profile_id)
    .execute(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(())
}

pub async fn remove_tag_from_contact(
    pool: &PgPool,
    profile_id: Uuid,
    tag_id: Uuid,
    contact_id: Uuid,
) -> AppResult<()> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    sqlx::query(
        "DELETE FROM contact_tag_assignments WHERE profile_id = $1 AND tag_id = $2 AND contact_id = $3",
    )
    .bind(profile_id)
    .bind(tag_id)
    .bind(contact_id)
    .execute(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(())
}

pub async fn get_contact_tags(
    pool: &PgPool,
    profile_id: Uuid,
    contact_id: Uuid,
) -> AppResult<Vec<ContactTagDto>> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let rows = sqlx::query_as::<_, ContactTagDto>(
        r#"
        SELECT t.id, t.profile_id, t.name, t.color, t.created_at
        FROM contact_tags t
        INNER JOIN contact_tag_assignments cta ON cta.tag_id = t.id
        WHERE t.profile_id = $1 AND cta.contact_id = $2
        ORDER BY t.name ASC
        "#,
    )
    .bind(profile_id)
    .bind(contact_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(rows)
}

pub async fn list_custom_fields(
    pool: &PgPool,
    profile_id: Uuid,
) -> AppResult<Vec<CustomFieldDefDto>> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let rows = sqlx::query_as::<_, CustomFieldDefDto>(
        "SELECT id, profile_id, field_key, label, field_type, options_json, is_required FROM contact_custom_fields WHERE profile_id = $1 ORDER BY created_at ASC",
    )
    .bind(profile_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(rows)
}

pub async fn upsert_custom_field(
    pool: &PgPool,
    profile_id: Uuid,
    field_key: &str,
    label: &str,
    field_type: &str,
    options_json: Value,
    is_required: bool,
) -> AppResult<CustomFieldDefDto> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let row = sqlx::query_as::<_, CustomFieldDefDto>(
        r#"
        INSERT INTO contact_custom_fields (profile_id, field_key, label, field_type, options_json, is_required)
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT (profile_id, field_key) DO UPDATE
        SET label = EXCLUDED.label, field_type = EXCLUDED.field_type,
            options_json = EXCLUDED.options_json, is_required = EXCLUDED.is_required
        RETURNING id, profile_id, field_key, label, field_type, options_json, is_required
        "#,
    )
    .bind(profile_id)
    .bind(field_key.trim())
    .bind(label.trim())
    .bind(field_type)
    .bind(options_json)
    .bind(is_required)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(row)
}

pub async fn get_contact_consent_history(
    pool: &PgPool,
    profile_id: Uuid,
    contact_id: Uuid,
) -> AppResult<Vec<ConsentRecordDto>> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let rows = sqlx::query_as::<_, ConsentRecordDto>(
        "SELECT id, profile_id, contact_id, channel, status, source, recorded_at FROM consent_records WHERE profile_id = $1 AND contact_id = $2 ORDER BY recorded_at DESC",
    )
    .bind(profile_id)
    .bind(contact_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(rows)
}

pub async fn find_contact_by_phone(
    pool: &PgPool,
    profile_id: Uuid,
    phone: &str,
) -> AppResult<Option<ContactDto>> {
    let norm = normalize_phone(phone).unwrap_or_else(|| phone.trim().to_string());
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let row = sqlx::query_as::<_, ContactRow>(
        r#"
        SELECT id, profile_id, full_name, email, phone, company, address, notes,
               source, custom_fields_json, email_opt_in, whatsapp_opt_in,
               last_contacted_at, created_at, updated_at
        FROM contacts
        WHERE profile_id = $1 AND phone_normalized = $2
        LIMIT 1
        "#,
    )
    .bind(profile_id)
    .bind(norm)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(row.map(Into::into))
}

pub async fn touch_contact_last_contacted(
    pool: &PgPool,
    profile_id: Uuid,
    contact_id: Uuid,
) -> AppResult<()> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    sqlx::query("UPDATE contacts SET last_contacted_at = NOW() WHERE profile_id = $1 AND id = $2")
        .bind(profile_id)
        .bind(contact_id)
        .execute(&mut *tx)
        .await
        .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(())
}
