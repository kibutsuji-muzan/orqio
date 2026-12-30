use crate::{begin_profile_tx, map_db_err};
use chrono::{DateTime, Utc};
use orqio_core::{
    crypto::{decrypt_secret, encrypt_secret},
    models::IntegrationDto,
    AppError, AppResult,
};
use serde_json::Value;
use sqlx::{FromRow, PgPool};
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Debug, Clone, FromRow)]
struct IntegrationRow {
    id: Uuid,
    profile_id: Uuid,
    channel: String,
    provider: String,
    is_enabled: bool,
    connection_status: String,
    display_label: Option<String>,
    account_identifier: Option<String>,
    config_json: Value,
    last_tested_at: Option<DateTime<Utc>>,
    last_success_at: Option<DateTime<Utc>>,
    last_webhook_at: Option<DateTime<Utc>>,
    last_error: Option<String>,
}

impl From<IntegrationRow> for IntegrationDto {
    fn from(r: IntegrationRow) -> Self {
        Self {
            id: r.id,
            profile_id: r.profile_id,
            channel: r.channel,
            provider: r.provider,
            is_enabled: r.is_enabled,
            connection_status: r.connection_status,
            display_label: r.display_label,
            account_identifier: r.account_identifier,
            config_json: r.config_json,
            last_tested_at: r.last_tested_at,
            last_success_at: r.last_success_at,
            last_webhook_at: r.last_webhook_at,
            last_error: r.last_error,
        }
    }
}

pub async fn list_integrations(pool: &PgPool, profile_id: Uuid) -> AppResult<Vec<IntegrationDto>> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let rows = sqlx::query_as::<_, IntegrationRow>(
        r#"
        SELECT id, profile_id, channel, provider, is_enabled, connection_status,
               display_label, account_identifier, config_json, last_tested_at,
               last_success_at, last_webhook_at, last_error
        FROM integrations
        WHERE profile_id = $1
        ORDER BY channel, provider
        "#,
    )
    .bind(profile_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(rows.into_iter().map(Into::into).collect())
}

pub async fn get_integration(
    pool: &PgPool,
    profile_id: Uuid,
    channel: &str,
    provider: &str,
) -> AppResult<Option<IntegrationDto>> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let row = sqlx::query_as::<_, IntegrationRow>(
        r#"
        SELECT id, profile_id, channel, provider, is_enabled, connection_status,
               display_label, account_identifier, config_json, last_tested_at,
               last_success_at, last_webhook_at, last_error
        FROM integrations
        WHERE profile_id = $1 AND channel = $2 AND provider = $3
        "#,
    )
    .bind(profile_id)
    .bind(channel)
    .bind(provider)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(row.map(Into::into))
}

pub async fn upsert_integration(
    pool: &PgPool,
    profile_id: Uuid,
    channel: &str,
    provider: &str,
    is_enabled: bool,
    connection_status: &str,
    display_label: Option<&str>,
    account_identifier: Option<&str>,
    config_json: Value,
) -> AppResult<IntegrationDto> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let row = sqlx::query_as::<_, IntegrationRow>(
        r#"
        INSERT INTO integrations (
            profile_id, channel, provider, is_enabled, connection_status,
            display_label, account_identifier, config_json
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        ON CONFLICT (profile_id, channel, provider) DO UPDATE
        SET is_enabled = EXCLUDED.is_enabled,
            connection_status = EXCLUDED.connection_status,
            display_label = COALESCE(EXCLUDED.display_label, integrations.display_label),
            account_identifier = COALESCE(EXCLUDED.account_identifier, integrations.account_identifier),
            config_json = EXCLUDED.config_json
        RETURNING id, profile_id, channel, provider, is_enabled, connection_status,
                  display_label, account_identifier, config_json, last_tested_at,
                  last_success_at, last_webhook_at, last_error
        "#,
    )
    .bind(profile_id)
    .bind(channel)
    .bind(provider)
    .bind(is_enabled)
    .bind(connection_status)
    .bind(display_label)
    .bind(account_identifier)
    .bind(config_json)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(row.into())
}

pub async fn set_integration_health(
    pool: &PgPool,
    profile_id: Uuid,
    integration_id: Uuid,
    status: &str,
    tested: bool,
    success: bool,
    error_msg: Option<&str>,
) -> AppResult<()> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    sqlx::query(
        r#"
        UPDATE integrations
        SET connection_status = $3,
            last_tested_at = CASE WHEN $4 THEN NOW() ELSE last_tested_at END,
            last_success_at = CASE WHEN $5 THEN NOW() ELSE last_success_at END,
            last_error = $6
        WHERE id = $1 AND profile_id = $2
        "#,
    )
    .bind(integration_id)
    .bind(profile_id)
    .bind(status)
    .bind(tested)
    .bind(success)
    .bind(error_msg)
    .execute(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(())
}

pub async fn disconnect_integration(
    pool: &PgPool,
    profile_id: Uuid,
    channel: &str,
    provider: &str,
) -> AppResult<()> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let row: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM integrations WHERE profile_id = $1 AND channel = $2 AND provider = $3",
    )
    .bind(profile_id)
    .bind(channel)
    .bind(provider)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_db_err)?;

    if let Some((integration_id,)) = row {
        sqlx::query("DELETE FROM encrypted_credentials WHERE profile_id = $1 AND integration_id = $2")
            .bind(profile_id)
            .bind(integration_id)
            .execute(&mut *tx)
            .await
            .map_err(map_db_err)?;

        sqlx::query(
            r#"
            UPDATE integrations
            SET is_enabled = false,
                connection_status = 'disconnected',
                account_identifier = NULL,
                last_error = NULL
            WHERE id = $1 AND profile_id = $2
            "#,
        )
        .bind(integration_id)
        .bind(profile_id)
        .execute(&mut *tx)
        .await
        .map_err(map_db_err)?;
    }

    tx.commit().await.map_err(map_db_err)?;
    Ok(())
}

pub async fn store_encrypted_credential(
    pool: &PgPool,
    master_key: &[u8; 32],
    profile_id: Uuid,
    integration_id: Uuid,
    credential_key: &str,
    plaintext: &str,
    expires_at: Option<DateTime<Utc>>,
) -> AppResult<()> {
    let (ciphertext, nonce) = encrypt_secret(master_key, plaintext)?;
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    sqlx::query(
        r#"
        INSERT INTO encrypted_credentials (
            profile_id, integration_id, credential_key, ciphertext, nonce, key_version, expires_at, rotated_at
        )
        VALUES ($1, $2, $3, $4, $5, 1, $6, NOW())
        ON CONFLICT (integration_id, credential_key) DO UPDATE
        SET ciphertext = EXCLUDED.ciphertext,
            nonce = EXCLUDED.nonce,
            expires_at = EXCLUDED.expires_at,
            rotated_at = NOW()
        "#,
    )
    .bind(profile_id)
    .bind(integration_id)
    .bind(credential_key)
    .bind(ciphertext)
    .bind(nonce)
    .bind(expires_at)
    .execute(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(())
}

pub async fn load_encrypted_credentials(
    pool: &PgPool,
    master_key: &[u8; 32],
    profile_id: Uuid,
    integration_id: Uuid,
) -> AppResult<HashMap<String, (String, Option<DateTime<Utc>>)>> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let rows: Vec<(String, Vec<u8>, Vec<u8>, Option<DateTime<Utc>>)> = sqlx::query_as(
        r#"
        SELECT credential_key, ciphertext, nonce, expires_at
        FROM encrypted_credentials
        WHERE profile_id = $1 AND integration_id = $2
        "#,
    )
    .bind(profile_id)
    .bind(integration_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;

    let mut out = HashMap::with_capacity(rows.len());
    for (k, ct, nonce, exp) in rows {
        let plain = decrypt_secret(master_key, &ct, &nonce)?;
        out.insert(k, (plain, exp));
    }
    Ok(out)
}

pub async fn find_whatsapp_integration_by_phone_number_id(
    pool: &PgPool,
    phone_number_id: &str,
) -> AppResult<Option<IntegrationDto>> {
    let mut tx = crate::begin_admin_tx(pool).await?;
    let row = sqlx::query_as::<_, IntegrationRow>(
        r#"
        SELECT id, profile_id, channel, provider, is_enabled, connection_status,
               display_label, account_identifier, config_json, last_tested_at,
               last_success_at, last_webhook_at, last_error
        FROM integrations
        WHERE channel = 'whatsapp' AND provider = 'meta_whatsapp'
          AND config_json->>'phone_number_id' = $1
        LIMIT 1
        "#,
    )
    .bind(phone_number_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(row.map(Into::into))
}

pub async fn find_whatsapp_integration_by_verify_token(
    pool: &PgPool,
    verify_token: &str,
) -> AppResult<Option<IntegrationDto>> {
    let mut tx = crate::begin_admin_tx(pool).await?;
    let row = sqlx::query_as::<_, IntegrationRow>(
        r#"
        SELECT id, profile_id, channel, provider, is_enabled, connection_status,
               display_label, account_identifier, config_json, last_tested_at,
               last_success_at, last_webhook_at, last_error
        FROM integrations
        WHERE channel = 'whatsapp' AND provider = 'meta_whatsapp'
          AND config_json->>'webhook_verify_token' = $1
        LIMIT 1
        "#,
    )
    .bind(verify_token)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(row.map(Into::into))
}

pub async fn mark_whatsapp_webhook_received(
    pool: &PgPool,
    profile_id: Uuid,
    integration_id: Uuid,
) -> AppResult<()> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    sqlx::query("UPDATE integrations SET last_webhook_at = NOW() WHERE id = $1 AND profile_id = $2")
        .bind(integration_id)
        .bind(profile_id)
        .execute(&mut *tx)
        .await
        .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(())
}

pub async fn require_active_integration(
    pool: &PgPool,
    profile_id: Uuid,
    channel: &str,
    provider: Option<&str>,
) -> AppResult<IntegrationDto> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let row = if let Some(prov) = provider {
        sqlx::query_as::<_, IntegrationRow>(
            r#"
            SELECT id, profile_id, channel, provider, is_enabled, connection_status,
                   display_label, account_identifier, config_json, last_tested_at,
                   last_success_at, last_webhook_at, last_error
            FROM integrations
            WHERE profile_id = $1 AND channel = $2 AND provider = $3 AND is_enabled = true
            "#,
        )
        .bind(profile_id)
        .bind(channel)
        .bind(prov)
        .fetch_optional(&mut *tx)
        .await
        .map_err(map_db_err)?
    } else {
        sqlx::query_as::<_, IntegrationRow>(
            r#"
            SELECT id, profile_id, channel, provider, is_enabled, connection_status,
                   display_label, account_identifier, config_json, last_tested_at,
                   last_success_at, last_webhook_at, last_error
            FROM integrations
            WHERE profile_id = $1 AND channel = $2 AND is_enabled = true
            ORDER BY CASE WHEN connection_status = 'connected' THEN 0 ELSE 1 END, updated_at DESC
            LIMIT 1
            "#,
        )
        .bind(profile_id)
        .bind(channel)
        .fetch_optional(&mut *tx)
        .await
        .map_err(map_db_err)?
    };
    tx.commit().await.map_err(map_db_err)?;
    row.map(Into::into).ok_or_else(|| {
        AppError::Validation(format!(
            "No enabled {channel} integration configured for this profile"
        ))
    })
}

#[derive(Debug, Clone)]
pub struct ResolvedGoogleOAuth {
    pub client_id: Option<String>,
    pub client_secret: Option<String>,
    pub redirect_uri: String,
}

/// Resolve Google OAuth credentials with profile-first precedence, falling back
/// to Global Settings (`system_settings.provider_config_json` + `system_secrets`).
pub async fn resolve_google_oauth_credentials(
    pool: &PgPool,
    master_key: &[u8; 32],
    api_public_url: &str,
    profile_id: Uuid,
) -> AppResult<ResolvedGoogleOAuth> {
    let profile_gmail = get_integration(pool, profile_id, "email", "gmail").await?;
    let global = crate::queue_repo::get_system_settings(pool).await.ok();
    let global_cfg = global
        .as_ref()
        .map(|s| &s.provider_config_json);

    let mut client_id = profile_gmail
        .as_ref()
        .and_then(|i| i.config_json.get("oauth_client_id"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);

    let mut client_secret = if let Some(ref i) = profile_gmail {
        let creds = load_encrypted_credentials(pool, master_key, profile_id, i.id).await?;
        creds
            .get("oauth_client_secret")
            .map(|(v, _)| v.trim().to_string())
            .filter(|s| !s.is_empty())
    } else {
        None
    };

    if client_id.is_none() {
        client_id = global_cfg
            .and_then(|c| c.get("google_oauth_client_id"))
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);
    }

    if client_secret.is_none() {
        client_secret = crate::queue_repo::load_system_secret(
            pool,
            master_key,
            "google_oauth_client_secret",
        )
        .await?
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    }

    let redirect_uri = profile_gmail
        .as_ref()
        .and_then(|i| i.config_json.get("oauth_redirect_uri"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .or_else(|| {
            global_cfg
                .and_then(|c| c.get("google_oauth_redirect_uri"))
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string)
        })
        .unwrap_or_else(|| {
            format!(
                "{}/api/v1/integrations/email/google/callback",
                api_public_url.trim_end_matches('/')
            )
        });

    Ok(ResolvedGoogleOAuth {
        client_id,
        client_secret,
        redirect_uri,
    })
}

/// Resolve Google Places & Maps JS credentials (profile override first, global fallback second).
pub async fn resolve_google_places_credentials(
    pool: &PgPool,
    master_key: &[u8; 32],
    profile_id: Uuid,
) -> AppResult<(Option<IntegrationDto>, Option<String>, Option<String>)> {
    let profile_maps = get_integration(pool, profile_id, "maps", "google_maps").await?;
    let global = crate::queue_repo::get_system_settings(pool).await.ok();

    let mut places_api_key = if let Some(ref i) = profile_maps {
        let creds = load_encrypted_credentials(pool, master_key, profile_id, i.id).await?;
        creds
            .get("places_api_key")
            .map(|(v, _)| v.trim().to_string())
            .filter(|s| !s.is_empty())
    } else {
        None
    };

    if places_api_key.is_none() {
        places_api_key =
            crate::queue_repo::load_system_secret(pool, master_key, "google_places_api_key")
                .await?
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
    }

    let maps_js_api_key = profile_maps
        .as_ref()
        .and_then(|i| i.config_json.get("maps_js_api_key"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .or_else(|| {
            global
                .as_ref()
                .and_then(|g| g.provider_config_json.get("google_maps_js_api_key"))
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string)
        });

    Ok((profile_maps, places_api_key, maps_js_api_key))
}
