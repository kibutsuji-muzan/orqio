use crate::{error::ApiError, extractors::AuthUser, state::AppState};
use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Redirect},
    Json,
};
use chrono::{Duration, Utc};
use orqio_core::{
    crypto::{generate_random_token, verify_meta_webhook_signature},
    models::IntegrationDto,
    AppError,
};
use orqio_db::{
    auth_repo, campaign_repo, crm_repo, integration_repo, queue_repo, template_repo,
};
use orqio_providers::{
    build_google_auth_url, email::fetch_google_user_email, exchange_google_code, EmailAttachment,
    EmailMessageRequest, EmailProvider, GmailCredentials, GmailProvider, MetaWhatsAppConfig,
    MetaWhatsAppProvider, SmtpConfig, SmtpProvider, WhatsAppMessageRequest, WhatsAppMessageType,
    WhatsAppProvider,
};
use orqio_worker::workflow_engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Deserialize, ToSchema)]
pub struct GoogleConnectRequest {
    pub sender_name: Option<String>,
    pub sender_email: Option<String>,
    pub reply_to_email: Option<String>,
    pub signature: Option<String>,
    pub redirect_after: Option<String>,
    /// Optional per-profile Google OAuth 2.0 Client ID (falls back to Global Settings)
    pub oauth_client_id: Option<String>,
    /// Optional per-profile Google OAuth 2.0 Client Secret (encrypted per profile; falls back to Global Settings)
    pub oauth_client_secret: Option<String>,
    /// Optional per-profile Google OAuth Redirect URI
    pub oauth_redirect_uri: Option<String>,
    /// Optional simulated account email when SIMULATION_MODE=true and no Google OAuth client is configured
    pub simulated_email: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct GoogleConnectResponse {
    pub authorization_url: Option<String>,
    pub simulated_connected: bool,
    pub integration: Option<IntegrationDto>,
}

#[derive(Debug, Deserialize)]
pub struct GoogleCallbackQuery {
    pub code: Option<String>,
    pub state: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SmtpConfigRequest {
    pub is_enabled: bool,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: Option<String>,
    #[serde(default = "default_true")]
    pub use_tls: bool,
    pub sender_name: Option<String>,
    pub sender_email: String,
    pub reply_to_email: Option<String>,
    pub signature: Option<String>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateEmailIdentityRequest {
    pub provider: String, // gmail | smtp
    pub is_enabled: Option<bool>,
    pub sender_name: Option<String>,
    pub sender_email: Option<String>,
    pub reply_to_email: Option<String>,
    pub signature: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct TestEmailRequest {
    pub provider: Option<String>,
    pub to: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SendEmailRequest {
    pub contact_id: Option<Uuid>,
    pub to: String,
    pub subject: String,
    pub html_body: Option<String>,
    pub text_body: Option<String>,
    pub provider: Option<String>,
    pub scheduled_at: Option<chrono::DateTime<Utc>>,
    #[serde(default)]
    pub attachments: Vec<EmailAttachment>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct WhatsAppConnectRequest {
    pub is_enabled: bool,
    pub app_id: String,
    pub app_secret: Option<String>,
    pub waba_id: String,
    pub phone_number_id: String,
    pub access_token: Option<String>,
    #[serde(default = "default_graph_ver")]
    pub graph_api_version: String,
    pub webhook_verify_token: String,
    pub display_label: Option<String>,
}

fn default_graph_ver() -> String {
    "v21.0".into()
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SendWhatsAppRequest {
    pub contact_id: Option<Uuid>,
    pub to_phone: String,
    pub message: WhatsAppMessageType,
    #[serde(default)]
    pub customer_service_window_open: bool,
    pub scheduled_at: Option<chrono::DateTime<Utc>>,
}

#[derive(Debug, Deserialize)]
pub struct MetaWebhookVerifyQuery {
    #[serde(rename = "hub.mode")]
    pub hub_mode: Option<String>,
    #[serde(rename = "hub.verify_token")]
    pub hub_verify_token: Option<String>,
    #[serde(rename = "hub.challenge")]
    pub hub_challenge: Option<String>,
}

#[utoipa::path(
    get,
    path = "/profiles/{id}/integrations/email",
    params(("id" = Uuid, Path, description = "Profile ID")),
    responses((status = 200, body = [IntegrationDto])),
    security(("bearer_auth" = [])),
    tag = "Email"
)]
pub async fn get_email_integrations(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<IntegrationDto>>, ApiError> {
    auth.require_profile_access(&state, id, "viewer").await?;
    let all = integration_repo::list_integrations(&state.pool, id).await?;
    Ok(Json(
        all.into_iter().filter(|i| i.channel == "email").collect(),
    ))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/integrations/email/google/connect",
    params(("id" = Uuid, Path, description = "Profile ID")),
    request_body = GoogleConnectRequest,
    responses((status = 200, body = GoogleConnectResponse)),
    security(("bearer_auth" = [])),
    tag = "Email"
)]
pub async fn connect_google_email(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<GoogleConnectRequest>,
) -> Result<Json<GoogleConnectResponse>, ApiError> {
    auth.require_profile_access(&state, id, "admin").await?;

    let existing_cfg = integration_repo::get_integration(&state.pool, id, "email", "gmail")
        .await?
        .map(|i| i.config_json)
        .unwrap_or_else(|| json!({}));

    let mut cfg = existing_cfg.as_object().cloned().unwrap_or_default();
    if let Some(v) = &req.sender_name {
        cfg.insert("sender_name".into(), json!(v));
    }
    if let Some(v) = &req.sender_email {
        cfg.insert("sender_email".into(), json!(v));
    }
    if let Some(v) = &req.reply_to_email {
        cfg.insert("reply_to_email".into(), json!(v));
    }
    if let Some(v) = &req.signature {
        cfg.insert("signature".into(), json!(v));
    }
    if let Some(cid) = req.oauth_client_id.as_deref().map(str::trim) {
        if cid.is_empty() {
            cfg.remove("oauth_client_id");
        } else {
            cfg.insert("oauth_client_id".into(), json!(cid));
        }
    }
    if let Some(redir) = req.oauth_redirect_uri.as_deref().map(str::trim) {
        if redir.is_empty() {
            cfg.remove("oauth_redirect_uri");
        } else {
            cfg.insert("oauth_redirect_uri".into(), json!(redir));
        }
    }
    if req
        .oauth_client_secret
        .as_deref()
        .map(str::trim)
        .is_some_and(|s| !s.is_empty())
    {
        cfg.insert("has_oauth_client_secret".into(), json!(true));
    }

    // Store per-profile OAuth override secret encrypted before checking resolution
    if let Some(secret) = req
        .oauth_client_secret
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let pending_integ = integration_repo::upsert_integration(
            &state.pool,
            id,
            "email",
            "gmail",
            false,
            "pending",
            req.sender_name.as_deref(),
            req.sender_email.as_deref(),
            Value::Object(cfg.clone()),
        )
        .await?;
        integration_repo::store_encrypted_credential(
            &state.pool,
            &state.config.encryption_master_key,
            id,
            pending_integ.id,
            "oauth_client_secret",
            secret,
            None,
        )
        .await?;
    }

    // Resolve profile-level override first, then Global Settings
    let oauth = integration_repo::resolve_google_oauth_credentials(
        &state.pool,
        &state.config.encryption_master_key,
        &state.config.api_public_url,
        id,
    )
    .await?;

    // If OAuth client credentials exist, generate real Google OAuth URL
    if let (Some(client_id), Some(_)) = (oauth.client_id.as_deref(), oauth.client_secret.as_deref()) {
        integration_repo::upsert_integration(
            &state.pool,
            id,
            "email",
            "gmail",
            false,
            "pending",
            req.sender_name.as_deref(),
            req.sender_email.as_deref(),
            Value::Object(cfg),
        )
        .await?;

        let state_tok = generate_random_token(24);
        auth_repo::create_oauth_state(
            &state.pool,
            &state_tok,
            id,
            auth.user_id,
            "gmail",
            req.redirect_after.as_deref(),
            Utc::now() + Duration::minutes(15),
        )
        .await?;

        let url = build_google_auth_url(
            client_id,
            &oauth.redirect_uri,
            &state_tok,
        )?;
        return Ok(Json(GoogleConnectResponse {
            authorization_url: Some(url),
            simulated_connected: false,
            integration: None,
        }));
    }

    // Simulation mode fallback ONLY when explicitly enabled in configuration
    if state.config.simulation_mode {
        let email = req
            .simulated_email
            .or(req.sender_email)
            .unwrap_or_else(|| format!("profile-{}@gmail.local", &id.to_string()[..8]));
        cfg.entry("sender_email").or_insert_with(|| json!(email));
        let integ = integration_repo::upsert_integration(
            &state.pool,
            id,
            "email",
            "gmail",
            true,
            "connected",
            req.sender_name.as_deref(),
            Some(&email),
            Value::Object(cfg),
        )
        .await?;
        integration_repo::store_encrypted_credential(
            &state.pool,
            &state.config.encryption_master_key,
            id,
            integ.id,
            "access_token",
            &format!("sim_access_{}", Uuid::new_v4()),
            Some(Utc::now() + Duration::days(30)),
        )
        .await?;
        integration_repo::store_encrypted_credential(
            &state.pool,
            &state.config.encryption_master_key,
            id,
            integ.id,
            "refresh_token",
            &format!("sim_refresh_{}", Uuid::new_v4()),
            None,
        )
        .await?;

        let _ = queue_repo::write_audit_log(
            &state.pool,
            Some(auth.user_id),
            Some(id),
            "integration.gmail.connected_sim",
            "integration",
            Some(&integ.id.to_string()),
            json!({ "account": email }),
            auth.ip_address.as_deref(),
        )
        .await;

        return Ok(Json(GoogleConnectResponse {
            authorization_url: None,
            simulated_connected: true,
            integration: Some(integ),
        }));
    }

    Err(ApiError(AppError::Config(
        "Google OAuth Client ID and Client Secret are not configured. Set them in Global Settings or Profile Email Integration.".into(),
    )))
}

fn sanitize_redirect_after(raw: Option<&str>, public_app_url: &str, profile_id: Uuid) -> String {
    let fallback = format!(
        "{}/p/{}/integrations/email?connected=gmail",
        public_app_url.trim_end_matches('/'),
        profile_id
    );
    let Some(candidate) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return fallback;
    };
    if candidate.starts_with('/') && !candidate.starts_with("//") {
        return format!("{}{}", public_app_url.trim_end_matches('/'), candidate);
    }
    let base = public_app_url.trim_end_matches('/');
    if candidate == base || candidate.starts_with(&format!("{base}/")) || candidate.starts_with(&format!("{base}?")) {
        return candidate.to_string();
    }
    fallback
}

#[utoipa::path(
    get,
    path = "/integrations/email/google/callback",
    responses((status = 302, description = "Redirect back to profile email integration page")),
    tag = "Email"
)]
pub async fn google_oauth_callback(
    State(state): State<AppState>,
    Query(q): Query<GoogleCallbackQuery>,
) -> Result<impl IntoResponse, ApiError> {
    if let Some(err) = q.error {
        return Err(ApiError(AppError::Provider {
            code: "oauth_denied".into(),
            message: format!("Google OAuth failed: {err}"),
            permanent: true,
        }));
    }

    let state_tok = q
        .state
        .ok_or_else(|| ApiError(AppError::Validation("Missing OAuth state".into())))?;
    let code = q
        .code
        .ok_or_else(|| ApiError(AppError::Validation("Missing OAuth code".into())))?;

    let oauth_state = auth_repo::consume_oauth_state(&state.pool, &state_tok).await?;
    let oauth = integration_repo::resolve_google_oauth_credentials(
        &state.pool,
        &state.config.encryption_master_key,
        &state.config.api_public_url,
        oauth_state.profile_id,
    )
    .await?;
    let (Some(client_id), Some(client_secret)) =
        (oauth.client_id.as_deref(), oauth.client_secret.as_deref())
    else {
        return Err(ApiError(AppError::Config(
            "Google OAuth credentials missing. Configure them in Global Settings or Profile Email Integration.".into(),
        )));
    };

    let tok = exchange_google_code(
        client_id,
        client_secret,
        &oauth.redirect_uri,
        &code,
    )
    .await?;

    let email = fetch_google_user_email(&tok.access_token).await?;
    let existing = integration_repo::get_integration(&state.pool, oauth_state.profile_id, "email", "gmail")
        .await?
        .map(|i| i.config_json)
        .unwrap_or_else(|| json!({}));
    let mut cfg = existing.as_object().cloned().unwrap_or_default();
    cfg.entry("sender_email").or_insert_with(|| json!(email));

    let integ = integration_repo::upsert_integration(
        &state.pool,
        oauth_state.profile_id,
        "email",
        "gmail",
        true,
        "connected",
        None,
        Some(&email),
        Value::Object(cfg),
    )
    .await?;

    let expires_at = tok.expires_in.map(|s| Utc::now() + Duration::seconds(s));
    integration_repo::store_encrypted_credential(
        &state.pool,
        &state.config.encryption_master_key,
        oauth_state.profile_id,
        integ.id,
        "access_token",
        &tok.access_token,
        expires_at,
    )
    .await?;

    if let Some(ref_tok) = tok.refresh_token {
        integration_repo::store_encrypted_credential(
            &state.pool,
            &state.config.encryption_master_key,
            oauth_state.profile_id,
            integ.id,
            "refresh_token",
            &ref_tok,
            None,
        )
        .await?;
    }

    let _ = queue_repo::write_audit_log(
        &state.pool,
        Some(oauth_state.user_id),
        Some(oauth_state.profile_id),
        "integration.gmail.connected",
        "integration",
        Some(&integ.id.to_string()),
        json!({ "account": email }),
        None,
    )
    .await;

    let dest = sanitize_redirect_after(
        oauth_state.redirect_after.as_deref(),
        &state.config.public_app_url,
        oauth_state.profile_id,
    );
    Ok(Redirect::temporary(&dest))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/integrations/email/smtp",
    params(("id" = Uuid, Path, description = "Profile ID")),
    request_body = SmtpConfigRequest,
    responses((status = 200, body = IntegrationDto)),
    security(("bearer_auth" = [])),
    tag = "Email"
)]
pub async fn configure_smtp(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<SmtpConfigRequest>,
) -> Result<Json<IntegrationDto>, ApiError> {
    auth.require_profile_access(&state, id, "admin").await?;
    let cfg = json!({
        "host": req.host.trim(),
        "port": req.port,
        "username": req.username.trim(),
        "use_tls": req.use_tls,
        "sender_name": req.sender_name,
        "sender_email": req.sender_email.trim(),
        "reply_to_email": req.reply_to_email,
        "signature": req.signature,
    });

    let integ = integration_repo::upsert_integration(
        &state.pool,
        id,
        "email",
        "smtp",
        req.is_enabled,
        if req.is_enabled { "connected" } else { "disconnected" },
        req.sender_name.as_deref(),
        Some(req.sender_email.trim()),
        cfg,
    )
    .await?;

    if let Some(pw) = req.password.filter(|p| !p.is_empty()) {
        integration_repo::store_encrypted_credential(
            &state.pool,
            &state.config.encryption_master_key,
            id,
            integ.id,
            "smtp_password",
            &pw,
            None,
        )
        .await?;
    }

    let _ = queue_repo::write_audit_log(
        &state.pool,
        Some(auth.user_id),
        Some(id),
        "integration.smtp.configured",
        "integration",
        Some(&integ.id.to_string()),
        json!({ "host": req.host, "port": req.port }),
        auth.ip_address.as_deref(),
    )
    .await;

    Ok(Json(integ))
}

#[utoipa::path(
    patch,
    path = "/profiles/{id}/integrations/email/identity",
    params(("id" = Uuid, Path, description = "Profile ID")),
    request_body = UpdateEmailIdentityRequest,
    responses((status = 200, body = IntegrationDto)),
    security(("bearer_auth" = [])),
    tag = "Email"
)]
pub async fn update_email_identity(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateEmailIdentityRequest>,
) -> Result<Json<IntegrationDto>, ApiError> {
    auth.require_profile_access(&state, id, "admin").await?;
    let existing = integration_repo::get_integration(&state.pool, id, "email", &req.provider)
        .await?
        .ok_or_else(|| ApiError(AppError::NotFound("Email integration not found".into())))?;

    let mut cfg = existing.config_json.as_object().cloned().unwrap_or_default();
    if let Some(v) = &req.sender_name {
        cfg.insert("sender_name".into(), json!(v));
    }
    if let Some(v) = &req.sender_email {
        cfg.insert("sender_email".into(), json!(v));
    }
    if let Some(v) = &req.reply_to_email {
        cfg.insert("reply_to_email".into(), json!(v));
    }
    if let Some(v) = &req.signature {
        cfg.insert("signature".into(), json!(v));
    }

    let updated = integration_repo::upsert_integration(
        &state.pool,
        id,
        "email",
        &req.provider,
        req.is_enabled.unwrap_or(existing.is_enabled),
        &existing.connection_status,
        req.sender_name.as_deref(),
        req.sender_email.as_deref(),
        Value::Object(cfg),
    )
    .await?;

    Ok(Json(updated))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/integrations/email/disconnect/{provider}",
    params(
        ("id" = Uuid, Path, description = "Profile ID"),
        ("provider" = String, Path, description = "Provider: gmail or smtp")
    ),
    responses((status = 200, body = serde_json::Value)),
    security(("bearer_auth" = [])),
    tag = "Email"
)]
pub async fn disconnect_email(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, provider)): Path<(Uuid, String)>,
) -> Result<Json<Value>, ApiError> {
    auth.require_profile_access(&state, id, "admin").await?;
    integration_repo::disconnect_integration(&state.pool, id, "email", &provider).await?;
    let _ = queue_repo::write_audit_log(
        &state.pool,
        Some(auth.user_id),
        Some(id),
        "integration.email.disconnected",
        "integration",
        None,
        json!({ "provider": provider }),
        auth.ip_address.as_deref(),
    )
    .await;
    Ok(Json(json!({ "disconnected": true })))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/integrations/email/test",
    params(("id" = Uuid, Path, description = "Profile ID")),
    request_body = TestEmailRequest,
    responses((status = 200, body = serde_json::Value)),
    security(("bearer_auth" = [])),
    tag = "Email"
)]
pub async fn test_email_integration(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<TestEmailRequest>,
) -> Result<Json<Value>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    let integ = integration_repo::require_active_integration(
        &state.pool,
        id,
        "email",
        req.provider.as_deref(),
    )
    .await?;
    let creds = integration_repo::load_encrypted_credentials(
        &state.pool,
        &state.config.encryption_master_key,
        id,
        integ.id,
    )
    .await?;

    let test_res = if integ.provider == "gmail" {
        let oauth = integration_repo::resolve_google_oauth_credentials(
            &state.pool,
            &state.config.encryption_master_key,
            &state.config.api_public_url,
            id,
        )
        .await?;
        let provider = GmailProvider::new(
            GmailCredentials {
                access_token: creds.get("access_token").map(|(v, _)| v.clone()).unwrap_or_default(),
                refresh_token: creds.get("refresh_token").map(|(v, _)| v.clone()),
                expires_at: creds.get("access_token").and_then(|(_, e)| *e),
                client_id: oauth.client_id,
                client_secret: oauth.client_secret,
                account_email: integ.account_identifier.clone(),
            },
            state.config.simulation_mode,
        );
        let msg = provider.test_connection().await?;
        if let Some(to) = req.to.as_deref().filter(|s| !s.is_empty()) {
            let from_email = integ
                .config_json
                .get("sender_email")
                .and_then(|v| v.as_str())
                .or(integ.account_identifier.as_deref())
                .unwrap_or("noreply@orqio.local")
                .to_string();
            let send_res = provider
                .send_email(&EmailMessageRequest {
                    to: to.to_string(),
                    from_name: integ.config_json.get("sender_name").and_then(|v| v.as_str()).map(ToString::to_string),
                    from_email: from_email.clone(),
                    reply_to: None,
                    subject: "Orqio Gmail Test Email".into(),
                    html_body: Some("<p>This is a verified test email from Orqio.</p>".into()),
                    text_body: Some("This is a verified test email from Orqio.".into()),
                    signature: None,
                    attachments: vec![],
                })
                .await?;
            let _ = queue_repo::record_message(
                &state.pool,
                id,
                None,
                None,
                None,
                None,
                "email",
                "outbound",
                "gmail",
                Some(&send_res.provider_message_id),
                to,
                Some(&from_email),
                Some("Orqio Gmail Test Email"),
                Some("Test email sent"),
                &send_res.status,
                None,
                None,
            )
            .await;
        }
        msg
    } else {
        let provider = SmtpProvider::new(
            SmtpConfig {
                host: integ.config_json.get("host").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                port: integ.config_json.get("port").and_then(|v| v.as_u64()).unwrap_or(587) as u16,
                username: integ.config_json.get("username").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                password: creds.get("smtp_password").map(|(v, _)| v.clone()).unwrap_or_default(),
                use_tls: integ.config_json.get("use_tls").and_then(|v| v.as_bool()).unwrap_or(true),
            },
            state.config.simulation_mode,
        );
        provider.test_connection().await?
    };

    integration_repo::set_integration_health(&state.pool, id, integ.id, "connected", true, true, None).await?;
    Ok(Json(json!({ "ok": true, "message": test_res })))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/email/send",
    params(("id" = Uuid, Path, description = "Profile ID")),
    request_body = SendEmailRequest,
    responses((status = 200, body = orqio_core::models::MessageJobDto)),
    security(("bearer_auth" = [])),
    tag = "Email"
)]
pub async fn send_email(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<SendEmailRequest>,
) -> Result<Json<orqio_core::models::MessageJobDto>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    let _ = integration_repo::require_active_integration(
        &state.pool,
        id,
        "email",
        req.provider.as_deref(),
    )
    .await?;

    if crm_repo::is_recipient_suppressed(&state.pool, id, "email", &req.to).await? {
        return Err(ApiError(AppError::Validation(
            "Recipient email is on the suppression list".into(),
        )));
    }

    let payload = json!({
        "to": req.to.trim(),
        "subject": req.subject,
        "html_body": req.html_body,
        "text_body": req.text_body,
        "provider": req.provider,
        "attachments": req.attachments,
    });
    let idem = format!("api_email:{}:{}", id, Uuid::new_v4());
    let job = queue_repo::enqueue_message_job(
        &state.pool,
        id,
        "email",
        req.contact_id,
        None,
        None,
        payload,
        &idem,
        req.scheduled_at,
        5,
    )
    .await?;
    Ok(Json(job))
}

#[utoipa::path(
    get,
    path = "/profiles/{id}/integrations/whatsapp",
    params(("id" = Uuid, Path, description = "Profile ID")),
    responses((status = 200, body = [IntegrationDto])),
    security(("bearer_auth" = [])),
    tag = "WhatsApp"
)]
pub async fn get_whatsapp_integration(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<IntegrationDto>>, ApiError> {
    let role = auth.require_profile_access(&state, id, "viewer").await?;
    let is_admin = matches!(role.as_str(), "owner" | "admin");
    let all = integration_repo::list_integrations(&state.pool, id).await?;
    let filtered = all
        .into_iter()
        .filter(|i| i.channel == "whatsapp")
        .map(|mut i| {
            if !is_admin {
                if let Some(obj) = i.config_json.as_object_mut() {
                    if obj.contains_key("webhook_verify_token") {
                        obj.insert("webhook_verify_token".into(), json!("••••••••"));
                    }
                }
            }
            i
        })
        .collect();
    Ok(Json(filtered))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/integrations/whatsapp/connect",
    params(("id" = Uuid, Path, description = "Profile ID")),
    request_body = WhatsAppConnectRequest,
    responses((status = 200, body = IntegrationDto)),
    security(("bearer_auth" = [])),
    tag = "WhatsApp"
)]
pub async fn connect_whatsapp(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<WhatsAppConnectRequest>,
) -> Result<Json<IntegrationDto>, ApiError> {
    auth.require_profile_access(&state, id, "admin").await?;
    if req.phone_number_id.trim().is_empty() || req.waba_id.trim().is_empty() {
        return Err(ApiError(AppError::Validation(
            "WABA ID and Phone Number ID are required".into(),
        )));
    }

    let webhook_url = format!("{}/api/v1/webhooks/whatsapp", state.config.api_public_url);
    let cfg = json!({
        "app_id": req.app_id.trim(),
        "waba_id": req.waba_id.trim(),
        "phone_number_id": req.phone_number_id.trim(),
        "graph_api_version": req.graph_api_version.trim(),
        "webhook_verify_token": req.webhook_verify_token.trim(),
        "webhook_callback_url": webhook_url,
        "has_app_secret": req.app_secret.as_ref().map(|s| !s.is_empty()).unwrap_or(false),
        "has_access_token": req.access_token.as_ref().map(|s| !s.is_empty()).unwrap_or(false),
    });

    let integ = integration_repo::upsert_integration(
        &state.pool,
        id,
        "whatsapp",
        "meta_whatsapp",
        req.is_enabled,
        if req.is_enabled { "connected" } else { "disconnected" },
        req.display_label.as_deref(),
        Some(req.phone_number_id.trim()),
        cfg,
    )
    .await?;

    if let Some(secret) = req.app_secret.filter(|s| !s.is_empty()) {
        integration_repo::store_encrypted_credential(
            &state.pool,
            &state.config.encryption_master_key,
            id,
            integ.id,
            "app_secret",
            &secret,
            None,
        )
        .await?;
    }
    if let Some(tok) = req.access_token.filter(|s| !s.is_empty()) {
        integration_repo::store_encrypted_credential(
            &state.pool,
            &state.config.encryption_master_key,
            id,
            integ.id,
            "access_token",
            &tok,
            None,
        )
        .await?;
    }

    let _ = queue_repo::write_audit_log(
        &state.pool,
        Some(auth.user_id),
        Some(id),
        "integration.whatsapp.configured",
        "integration",
        Some(&integ.id.to_string()),
        json!({ "phone_number_id": req.phone_number_id }),
        auth.ip_address.as_deref(),
    )
    .await;

    Ok(Json(integ))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/integrations/whatsapp/disconnect",
    params(("id" = Uuid, Path, description = "Profile ID")),
    responses((status = 200, body = serde_json::Value)),
    security(("bearer_auth" = [])),
    tag = "WhatsApp"
)]
pub async fn disconnect_whatsapp(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    auth.require_profile_access(&state, id, "admin").await?;
    integration_repo::disconnect_integration(&state.pool, id, "whatsapp", "meta_whatsapp").await?;
    Ok(Json(json!({ "disconnected": true })))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/integrations/whatsapp/test",
    params(("id" = Uuid, Path, description = "Profile ID")),
    responses((status = 200, body = serde_json::Value)),
    security(("bearer_auth" = [])),
    tag = "WhatsApp"
)]
pub async fn test_whatsapp(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    let integ = integration_repo::require_active_integration(
        &state.pool,
        id,
        "whatsapp",
        Some("meta_whatsapp"),
    )
    .await?;
    let creds = integration_repo::load_encrypted_credentials(
        &state.pool,
        &state.config.encryption_master_key,
        id,
        integ.id,
    )
    .await?;

    let provider = MetaWhatsAppProvider::new(
        MetaWhatsAppConfig {
            app_id: integ.config_json.get("app_id").and_then(|v| v.as_str()).unwrap_or("").into(),
            app_secret: creds.get("app_secret").map(|(v, _)| v.clone()).unwrap_or_default(),
            waba_id: integ.config_json.get("waba_id").and_then(|v| v.as_str()).unwrap_or("").into(),
            phone_number_id: integ.config_json.get("phone_number_id").and_then(|v| v.as_str()).unwrap_or("").into(),
            access_token: creds.get("access_token").map(|(v, _)| v.clone()).unwrap_or_default(),
            graph_api_version: integ.config_json.get("graph_api_version").and_then(|v| v.as_str()).unwrap_or("v21.0").into(),
            webhook_verify_token: integ.config_json.get("webhook_verify_token").and_then(|v| v.as_str()).unwrap_or("").into(),
        },
        state.config.simulation_mode,
    );

    match provider.test_connection().await {
        Ok(msg) => {
            integration_repo::set_integration_health(&state.pool, id, integ.id, "connected", true, true, None).await?;
            Ok(Json(json!({ "ok": true, "message": msg })))
        }
        Err(err) => {
            let err_s = err.to_string();
            let _ = integration_repo::set_integration_health(&state.pool, id, integ.id, "error", true, false, Some(&err_s)).await;
            Err(ApiError(err))
        }
    }
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/integrations/whatsapp/sync-templates",
    params(("id" = Uuid, Path, description = "Profile ID")),
    responses((status = 200, body = [orqio_core::models::WhatsAppTemplateDto])),
    security(("bearer_auth" = [])),
    tag = "WhatsApp"
)]
pub async fn sync_whatsapp_templates(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<orqio_core::models::WhatsAppTemplateDto>>, ApiError> {
    auth.require_profile_access(&state, id, "admin").await?;
    let integ = integration_repo::require_active_integration(
        &state.pool,
        id,
        "whatsapp",
        Some("meta_whatsapp"),
    )
    .await?;
    let creds = integration_repo::load_encrypted_credentials(
        &state.pool,
        &state.config.encryption_master_key,
        id,
        integ.id,
    )
    .await?;

    let provider = MetaWhatsAppProvider::new(
        MetaWhatsAppConfig {
            app_id: integ.config_json.get("app_id").and_then(|v| v.as_str()).unwrap_or("").into(),
            app_secret: creds.get("app_secret").map(|(v, _)| v.clone()).unwrap_or_default(),
            waba_id: integ.config_json.get("waba_id").and_then(|v| v.as_str()).unwrap_or("").into(),
            phone_number_id: integ.config_json.get("phone_number_id").and_then(|v| v.as_str()).unwrap_or("").into(),
            access_token: creds.get("access_token").map(|(v, _)| v.clone()).unwrap_or_default(),
            graph_api_version: integ.config_json.get("graph_api_version").and_then(|v| v.as_str()).unwrap_or("v21.0").into(),
            webhook_verify_token: integ.config_json.get("webhook_verify_token").and_then(|v| v.as_str()).unwrap_or("").into(),
        },
        state.config.simulation_mode,
    );

    let synced = provider.sync_templates().await?;
    for tpl in synced {
        template_repo::upsert_whatsapp_template(
            &state.pool,
            id,
            &tpl.name,
            &tpl.language,
            &tpl.category,
            &tpl.status,
            tpl.components,
            Some(&tpl.id),
            true,
        )
        .await?;
    }

    let list = template_repo::list_whatsapp_templates(&state.pool, id).await?;
    Ok(Json(list))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/whatsapp/send",
    params(("id" = Uuid, Path, description = "Profile ID")),
    request_body = SendWhatsAppRequest,
    responses((status = 200, body = orqio_core::models::MessageJobDto)),
    security(("bearer_auth" = [])),
    tag = "WhatsApp"
)]
pub async fn send_whatsapp(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<SendWhatsAppRequest>,
) -> Result<Json<orqio_core::models::MessageJobDto>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    let _ = integration_repo::require_active_integration(
        &state.pool,
        id,
        "whatsapp",
        Some("meta_whatsapp"),
    )
    .await?;

    if crm_repo::is_recipient_suppressed(&state.pool, id, "whatsapp", &req.to_phone).await? {
        return Err(ApiError(AppError::Validation(
            "Recipient phone number is on the suppression list".into(),
        )));
    }

    // Validate policy upfront before enqueuing
    match &req.message {
        WhatsAppMessageType::Text { .. } | WhatsAppMessageType::Media { .. } => {
            if !req.customer_service_window_open {
                return Err(ApiError(AppError::Validation(
                    "Free-form text/media WhatsApp messages require an open 24-hour customer service window; use an approved template message instead".into(),
                )));
            }
        }
        WhatsAppMessageType::Template { .. } => {}
    }

    let _ = WhatsAppMessageRequest {
        to_phone: req.to_phone.clone(),
        message: req.message.clone(),
        customer_service_window_open: req.customer_service_window_open,
    };

    let payload = json!({
        "to_phone": req.to_phone.trim(),
        "message": req.message,
        "customer_service_window_open": req.customer_service_window_open,
    });
    let idem = format!("api_wa:{}:{}", id, Uuid::new_v4());
    let job = queue_repo::enqueue_message_job(
        &state.pool,
        id,
        "whatsapp",
        req.contact_id,
        None,
        None,
        payload,
        &idem,
        req.scheduled_at,
        5,
    )
    .await?;
    Ok(Json(job))
}

#[utoipa::path(
    get,
    path = "/webhooks/whatsapp",
    responses((status = 200, body = String)),
    tag = "WhatsApp"
)]
pub async fn verify_whatsapp_webhook(
    State(state): State<AppState>,
    Query(q): Query<MetaWebhookVerifyQuery>,
) -> Result<impl IntoResponse, ApiError> {
    if q.hub_mode.as_deref() != Some("subscribe") {
        return Err(ApiError(AppError::Validation("Invalid hub.mode".into())));
    }
    let token = q
        .hub_verify_token
        .as_deref()
        .ok_or_else(|| ApiError(AppError::Unauthorized("Missing verify_token".into())))?;
    let challenge = q
        .hub_challenge
        .ok_or_else(|| ApiError(AppError::Validation("Missing hub.challenge".into())))?;

    let integ = integration_repo::find_whatsapp_integration_by_verify_token(&state.pool, token)
        .await?
        .ok_or_else(|| ApiError(AppError::Forbidden("Webhook verify token mismatch".into())))?;

    let _ = integration_repo::mark_whatsapp_webhook_received(&state.pool, integ.profile_id, integ.id).await;
    Ok((StatusCode::OK, challenge))
}

#[utoipa::path(
    post,
    path = "/webhooks/whatsapp",
    request_body(content = serde_json::Value, content_type = "application/json"),
    responses((status = 200, body = serde_json::Value)),
    tag = "WhatsApp"
)]
pub async fn receive_whatsapp_webhook(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    let payload: Value = serde_json::from_slice(&body)
        .map_err(|e| ApiError(AppError::Validation(format!("Invalid JSON webhook body: {e}"))))?;

    let phone_number_id = payload
        .pointer("/entry/0/changes/0/value/metadata/phone_number_id")
        .and_then(|v| v.as_str())
        .unwrap_or("");

    let integ = if !phone_number_id.is_empty() {
        integration_repo::find_whatsapp_integration_by_phone_number_id(&state.pool, phone_number_id)
            .await?
    } else {
        None
    };

    let mut sig_valid = false;
    if let Some(ref intg) = integ {
        let creds = integration_repo::load_encrypted_credentials(
            &state.pool,
            &state.config.encryption_master_key,
            intg.profile_id,
            intg.id,
        )
        .await?;
        if let Some((app_secret, _)) = creds.get("app_secret") {
            let sig_hdr = headers
                .get("x-hub-signature-256")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("");
            sig_valid = verify_meta_webhook_signature(app_secret, &body, sig_hdr);
            if !sig_valid {
                return Err(ApiError(AppError::Forbidden(
                    "Invalid Meta X-Hub-Signature-256".into(),
                )));
            }
        } else if state.config.simulation_mode {
            sig_valid = true;
        } else {
            return Err(ApiError(AppError::Forbidden(
                "WhatsApp webhook app_secret is not configured for signature verification".into(),
            )));
        }
        let _ = integration_repo::mark_whatsapp_webhook_received(&state.pool, intg.profile_id, intg.id).await;
    }

    let profile_id = integ.as_ref().map(|i| i.profile_id);
    // Build deterministic event key for deduplication
    let ext_id = payload
        .pointer("/entry/0/changes/0/value/statuses/0/id")
        .or_else(|| payload.pointer("/entry/0/changes/0/value/messages/0/id"))
        .and_then(|v| v.as_str())
        .map(|id_str| {
            let st = payload
                .pointer("/entry/0/changes/0/value/statuses/0/status")
                .and_then(|v| v.as_str())
                .unwrap_or("msg");
            format!("{id_str}:{st}")
        })
        .unwrap_or_else(|| orqio_core::crypto::hash_token(&String::from_utf8_lossy(&body)));

    let (wh_id, is_new) = queue_repo::record_webhook_event_if_new(
        &state.pool,
        profile_id,
        "meta_whatsapp",
        &ext_id,
        "whatsapp_webhook",
        sig_valid,
        payload.clone(),
    )
    .await?;

    if !is_new {
        return Ok(Json(json!({ "received": true, "duplicate": true })));
    }

    if let Some(pid) = profile_id {
        if let Some(entries) = payload.get("entry").and_then(|e| e.as_array()) {
            for entry in entries {
                if let Some(changes) = entry.get("changes").and_then(|c| c.as_array()) {
                    for change in changes {
                        let val = change.get("value").unwrap_or(&Value::Null);
                        // Status webhooks (sent, delivered, read, failed)
                        if let Some(statuses) = val.get("statuses").and_then(|s| s.as_array()) {
                            for st in statuses {
                                if let (Some(wamid), Some(status_str)) = (
                                    st.get("id").and_then(|v| v.as_str()),
                                    st.get("status").and_then(|v| v.as_str()),
                                ) {
                                    let mapped = match status_str {
                                        "sent" => "sent",
                                        "delivered" => "delivered",
                                        "read" => "read",
                                        "failed" => "failed",
                                        _ => "accepted",
                                    };
                                    let err_code = st.pointer("/errors/0/code").and_then(|v| v.as_i64()).map(|c| c.to_string());
                                    let err_msg = st.pointer("/errors/0/title").and_then(|v| v.as_str()).map(ToString::to_string);
                                    if let Ok(Some(camp_id)) = queue_repo::update_message_status_by_provider_id(
                                        &state.pool,
                                        pid,
                                        wamid,
                                        mapped,
                                        err_code.as_deref(),
                                        err_msg.as_deref(),
                                        st.clone(),
                                    )
                                    .await
                                    {
                                        let _ = campaign_repo::refresh_campaign_counters(&state.pool, pid, camp_id).await;
                                    }
                                }
                            }
                        }
                        // Incoming messages
                        if let Some(msgs) = val.get("messages").and_then(|m| m.as_array()) {
                            for msg in msgs {
                                let from_phone = msg.get("from").and_then(|v| v.as_str()).unwrap_or("");
                                let wamid = msg.get("id").and_then(|v| v.as_str());
                                let body_text = msg
                                    .pointer("/text/body")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("[Media/Interactive message]");
                                let contact = crm_repo::find_contact_by_phone(&state.pool, pid, from_phone).await?;
                                let _ = queue_repo::record_message(
                                    &state.pool,
                                    pid,
                                    contact.as_ref().map(|c| c.id),
                                    None,
                                    None,
                                    None,
                                    "whatsapp",
                                    "inbound",
                                    "meta_whatsapp",
                                    wamid,
                                    phone_number_id,
                                    Some(from_phone),
                                    None,
                                    Some(body_text),
                                    "delivered",
                                    None,
                                    None,
                                )
                                .await;

                                if let Some(c) = contact {
                                    let _ = workflow_engine::trigger_workflows_for_event(
                                        &state.pool,
                                        pid,
                                        "incoming_whatsapp",
                                        Some(c.id),
                                        wamid.unwrap_or(&ext_id),
                                        json!({ "from": from_phone, "text": body_text }),
                                    )
                                    .await;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    queue_repo::mark_webhook_event_processed(&state.pool, wh_id, "processed", None).await?;
    Ok(Json(json!({ "received": true, "duplicate": false })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitize_redirect_after() {
        let pid = Uuid::nil();
        let base = "https://app.orqio.example";
        let fallback = format!("{base}/p/{pid}/integrations/email?connected=gmail");
        assert_eq!(
            sanitize_redirect_after(Some("/p/abc?ok=1"), base, pid),
            "https://app.orqio.example/p/abc?ok=1"
        );
        assert_eq!(
            sanitize_redirect_after(Some("https://app.orqio.example/settings"), base, pid),
            "https://app.orqio.example/settings"
        );
        assert_eq!(
            sanitize_redirect_after(Some("//evil.com/phish"), base, pid),
            fallback
        );
        assert_eq!(
            sanitize_redirect_after(Some("https://evil.com/phish"), base, pid),
            fallback
        );
        assert_eq!(
            sanitize_redirect_after(Some("https://app.orqio.example.evil.com/"), base, pid),
            fallback
        );
    }
}
