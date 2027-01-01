use crate::{error::ApiError, extractors::AuthUser, state::AppState};
use axum::{
    extract::{Path, State},
    Json,
};
use orqio_core::{
    models::{EmailTemplateDto, WhatsAppTemplateDto},
    normalize::{extract_template_variables, render_template_strict},
};
use orqio_db::{queue_repo, template_repo};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateEmailTemplateRequest {
    pub name: String,
    pub subject: String,
    #[serde(default)]
    pub html_body: String,
    #[serde(default)]
    pub text_body: String,
    #[serde(default = "default_draft")]
    pub status: String,
}
fn default_draft() -> String {
    "draft".into()
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateEmailTemplateRequest {
    pub name: Option<String>,
    pub subject: Option<String>,
    pub html_body: Option<String>,
    pub text_body: Option<String>,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PreviewEmailTemplateRequest {
    pub subject: String,
    pub html_body: String,
    pub text_body: String,
    #[serde(default)]
    pub variables: HashMap<String, String>,
    #[serde(default)]
    pub strict: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PreviewEmailTemplateResponse {
    pub subject: String,
    pub html_body: String,
    pub text_body: String,
    pub detected_variables: Vec<String>,
    pub missing_variables: Vec<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct TestSendTemplateRequest {
    pub to_email: String,
    #[serde(default)]
    pub variables: HashMap<String, String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpsertWhatsAppTemplateRequest {
    pub name: String,
    #[serde(default = "default_lang")]
    pub language: String,
    #[serde(default = "default_cat")]
    pub category: String,
    #[serde(default = "default_approved")]
    pub status: String,
    #[serde(default)]
    pub components_json: Value,
}
fn default_lang() -> String {
    "en_US".into()
}
fn default_cat() -> String {
    "UTILITY".into()
}
fn default_approved() -> String {
    "APPROVED".into()
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TemplatesBundleResponse {
    pub email_templates: Vec<EmailTemplateDto>,
    pub whatsapp_templates: Vec<WhatsAppTemplateDto>,
}

#[utoipa::path(
    get,
    path = "/profiles/{id}/templates",
    params(("id" = Uuid, Path, description = "Profile ID")),
    responses((status = 200, body = TemplatesBundleResponse)),
    security(("bearer_auth" = [])),
    tag = "Templates"
)]
pub async fn list_templates(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<TemplatesBundleResponse>, ApiError> {
    auth.require_profile_access(&state, id, "viewer").await?;
    let email_templates = template_repo::list_email_templates(&state.pool, id).await?;
    let whatsapp_templates = template_repo::list_whatsapp_templates(&state.pool, id).await?;
    Ok(Json(TemplatesBundleResponse {
        email_templates,
        whatsapp_templates,
    }))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/templates",
    params(("id" = Uuid, Path, description = "Profile ID")),
    request_body = CreateEmailTemplateRequest,
    responses((status = 200, body = EmailTemplateDto)),
    security(("bearer_auth" = [])),
    tag = "Templates"
)]
pub async fn create_email_template(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<CreateEmailTemplateRequest>,
) -> Result<Json<EmailTemplateDto>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    let created = template_repo::create_email_template(
        &state.pool,
        id,
        &req.name,
        &req.subject,
        &req.html_body,
        &req.text_body,
        &req.status,
    )
    .await?;
    Ok(Json(created))
}

#[utoipa::path(
    patch,
    path = "/profiles/{id}/templates/{template_id}",
    params(
        ("id" = Uuid, Path, description = "Profile ID"),
        ("template_id" = Uuid, Path, description = "Template ID")
    ),
    request_body = UpdateEmailTemplateRequest,
    responses((status = 200, body = EmailTemplateDto)),
    security(("bearer_auth" = [])),
    tag = "Templates"
)]
pub async fn update_email_template(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, template_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<UpdateEmailTemplateRequest>,
) -> Result<Json<EmailTemplateDto>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    let updated = template_repo::update_email_template(
        &state.pool,
        id,
        template_id,
        req.name.as_deref(),
        req.subject.as_deref(),
        req.html_body.as_deref(),
        req.text_body.as_deref(),
        req.status.as_deref(),
    )
    .await?;
    Ok(Json(updated))
}

#[utoipa::path(
    delete,
    path = "/profiles/{id}/templates/{template_id}",
    params(
        ("id" = Uuid, Path, description = "Profile ID"),
        ("template_id" = Uuid, Path, description = "Template ID")
    ),
    responses((status = 200, body = serde_json::Value)),
    security(("bearer_auth" = [])),
    tag = "Templates"
)]
pub async fn delete_email_template(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, template_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Value>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    template_repo::delete_email_template(&state.pool, id, template_id).await?;
    Ok(Json(json!({ "deleted": true })))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/templates/{template_id}/duplicate",
    params(
        ("id" = Uuid, Path, description = "Profile ID"),
        ("template_id" = Uuid, Path, description = "Template ID")
    ),
    responses((status = 200, body = EmailTemplateDto)),
    security(("bearer_auth" = [])),
    tag = "Templates"
)]
pub async fn duplicate_email_template(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, template_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<EmailTemplateDto>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    let src = template_repo::get_email_template(&state.pool, id, template_id).await?;
    let dup = template_repo::create_email_template(
        &state.pool,
        id,
        &format!("{} (Copy)", src.name),
        &src.subject,
        &src.html_body,
        &src.text_body,
        "draft",
    )
    .await?;
    Ok(Json(dup))
}

fn with_name_aliases(mut vars: HashMap<String, String>) -> HashMap<String, String> {
    if !vars.contains_key("full_name") {
        if let Some(n) = vars.get("name").cloned() {
            vars.insert("full_name".into(), n);
        }
    }
    if !vars.contains_key("name") {
        if let Some(fn_) = vars.get("full_name").cloned() {
            vars.insert("name".into(), fn_);
        }
    }
    vars
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/templates/preview",
    params(("id" = Uuid, Path, description = "Profile ID")),
    request_body = PreviewEmailTemplateRequest,
    responses((status = 200, body = PreviewEmailTemplateResponse)),
    security(("bearer_auth" = [])),
    tag = "Templates"
)]
pub async fn preview_email_template(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<PreviewEmailTemplateRequest>,
) -> Result<Json<PreviewEmailTemplateResponse>, ApiError> {
    auth.require_profile_access(&state, id, "viewer").await?;
    let vars = with_name_aliases(req.variables);
    let detected = extract_template_variables(&[&req.subject, &req.html_body, &req.text_body]);
    let missing: Vec<String> = detected
        .iter()
        .filter(|v| !vars.contains_key(*v))
        .cloned()
        .collect();

    let allow_missing = !req.strict;
    let subject = render_template_strict(&req.subject, &vars, allow_missing)?;
    let html_body = render_template_strict(&req.html_body, &vars, allow_missing)?;
    let text_body = render_template_strict(&req.text_body, &vars, allow_missing)?;

    Ok(Json(PreviewEmailTemplateResponse {
        subject,
        html_body,
        text_body,
        detected_variables: detected,
        missing_variables: missing,
    }))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/templates/{template_id}/test-send",
    params(
        ("id" = Uuid, Path, description = "Profile ID"),
        ("template_id" = Uuid, Path, description = "Template ID")
    ),
    request_body = TestSendTemplateRequest,
    responses((status = 200, body = orqio_core::models::MessageJobDto)),
    security(("bearer_auth" = [])),
    tag = "Templates"
)]
pub async fn test_send_template(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, template_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<TestSendTemplateRequest>,
) -> Result<Json<orqio_core::models::MessageJobDto>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    let tpl = template_repo::get_email_template(&state.pool, id, template_id).await?;
    let vars = with_name_aliases(req.variables);
    let subject = render_template_strict(&tpl.subject, &vars, true)?;
    let html_body = render_template_strict(&tpl.html_body, &vars, true)?;
    let text_body = render_template_strict(&tpl.text_body, &vars, true)?;

    let job = queue_repo::enqueue_message_job(
        &state.pool,
        id,
        "email",
        None,
        None,
        None,
        json!({
            "to": req.to_email,
            "subject": subject,
            "html_body": html_body,
            "text_body": text_body,
        }),
        &format!("tpl_test:{template_id}:{}", Uuid::new_v4()),
        None,
        3,
    )
    .await?;
    Ok(Json(job))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/templates/whatsapp",
    params(("id" = Uuid, Path, description = "Profile ID")),
    request_body = UpsertWhatsAppTemplateRequest,
    responses((status = 200, body = WhatsAppTemplateDto)),
    security(("bearer_auth" = [])),
    tag = "Templates"
)]
pub async fn upsert_whatsapp_template(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpsertWhatsAppTemplateRequest>,
) -> Result<Json<WhatsAppTemplateDto>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    let tpl = template_repo::upsert_whatsapp_template(
        &state.pool,
        id,
        &req.name,
        &req.language,
        &req.category,
        &req.status,
        req.components_json,
        None,
        false,
    )
    .await?;
    Ok(Json(tpl))
}

#[utoipa::path(
    delete,
    path = "/profiles/{id}/templates/whatsapp/{template_id}",
    params(
        ("id" = Uuid, Path, description = "Profile ID"),
        ("template_id" = Uuid, Path, description = "WhatsApp Template ID")
    ),
    responses((status = 200, body = serde_json::Value)),
    security(("bearer_auth" = [])),
    tag = "Templates"
)]
pub async fn delete_whatsapp_template(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, template_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Value>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    template_repo::delete_whatsapp_template(&state.pool, id, template_id).await?;
    Ok(Json(json!({ "deleted": true })))
}
