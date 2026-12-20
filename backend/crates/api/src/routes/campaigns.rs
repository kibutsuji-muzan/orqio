use crate::{error::ApiError, extractors::AuthUser, state::AppState};
use axum::{
    extract::{Path, State},
    Json,
};
use chrono::{DateTime, Utc};
use orqio_core::{models::CampaignDto, AppError};
use orqio_db::{campaign_repo, integration_repo, queue_repo, template_repo};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateCampaignRequest {
    pub name: String,
    pub channel: String, // email | whatsapp
    pub list_id: Option<Uuid>,
    pub tag_id: Option<Uuid>,
    pub email_template_id: Option<Uuid>,
    pub whatsapp_template_id: Option<Uuid>,
    pub subject_override: Option<String>,
    pub html_body_override: Option<String>,
    pub text_body_override: Option<String>,
    #[serde(default)]
    pub variables_json: Value,
    pub scheduled_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CampaignPreflightResponse {
    pub campaign_id: Uuid,
    pub total_matched: usize,
    pub eligible_count: usize,
    pub skipped_count: usize,
    pub provider_connected: bool,
    pub template_valid: bool,
    pub issues: Vec<String>,
}

#[utoipa::path(
    get,
    path = "/profiles/{id}/campaigns",
    params(("id" = Uuid, Path, description = "Profile ID")),
    responses((status = 200, body = [CampaignDto])),
    security(("bearer_auth" = [])),
    tag = "Campaigns"
)]
pub async fn list_campaigns(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<CampaignDto>>, ApiError> {
    auth.require_profile_access(&state, id, "viewer").await?;
    Ok(Json(campaign_repo::list_campaigns(&state.pool, id).await?))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/campaigns",
    params(("id" = Uuid, Path, description = "Profile ID")),
    request_body = CreateCampaignRequest,
    responses((status = 200, body = CampaignDto)),
    security(("bearer_auth" = [])),
    tag = "Campaigns"
)]
pub async fn create_campaign(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<CreateCampaignRequest>,
) -> Result<Json<CampaignDto>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    if req.name.trim().is_empty() {
        return Err(ApiError(AppError::Validation("Campaign name is required".into())));
    }
    let camp = campaign_repo::create_campaign(
        &state.pool,
        id,
        &req.name,
        &req.channel,
        req.list_id,
        req.tag_id,
        req.email_template_id,
        req.whatsapp_template_id,
        req.subject_override.as_deref(),
        req.html_body_override.as_deref(),
        req.text_body_override.as_deref(),
        req.variables_json,
        req.scheduled_at,
        auth.user_id,
    )
    .await?;
    Ok(Json(camp))
}

#[utoipa::path(
    get,
    path = "/profiles/{id}/campaigns/{campaign_id}/preflight",
    params(
        ("id" = Uuid, Path, description = "Profile ID"),
        ("campaign_id" = Uuid, Path, description = "Campaign ID")
    ),
    responses((status = 200, body = CampaignPreflightResponse)),
    security(("bearer_auth" = [])),
    tag = "Campaigns"
)]
pub async fn preflight_campaign(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, campaign_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<CampaignPreflightResponse>, ApiError> {
    auth.require_profile_access(&state, id, "viewer").await?;
    let camp = campaign_repo::get_campaign(&state.pool, id, campaign_id).await?;
    let recipients = campaign_repo::resolve_campaign_recipients(
        &state.pool,
        id,
        &camp.channel,
        camp.list_id,
        camp.tag_id,
    )
    .await?;
    let total_matched = recipients.len();
    let eligible_count = recipients.iter().filter(|r| r.eligible).count();
    let skipped_count = total_matched.saturating_sub(eligible_count);

    let mut issues = Vec::new();
    let provider_connected = integration_repo::require_active_integration(&state.pool, id, &camp.channel, None)
        .await
        .is_ok();
    if !provider_connected {
        issues.push(format!("No enabled {} integration for this profile", camp.channel));
    }

    let mut template_valid = true;
    if camp.channel == "email" {
        if let Some(tid) = camp.email_template_id {
            if template_repo::get_email_template(&state.pool, id, tid).await.is_err() {
                template_valid = false;
                issues.push("Selected email template not found".into());
            }
        } else if camp.subject_override.as_deref().unwrap_or("").is_empty() {
            template_valid = false;
            issues.push("Campaign must reference an email template or provide a subject".into());
        }
    } else if let Some(tid) = camp.whatsapp_template_id {
        match template_repo::get_whatsapp_template(&state.pool, id, tid).await {
            Ok(tpl) => {
                if tpl.status != "APPROVED" {
                    template_valid = false;
                    issues.push(format!("WhatsApp template '{}' is not APPROVED", tpl.name));
                }
            }
            Err(_) => {
                template_valid = false;
                issues.push("Selected WhatsApp template not found".into());
            }
        }
    } else {
        template_valid = false;
        issues.push("WhatsApp campaigns require an approved WhatsApp template".into());
    }

    if eligible_count == 0 {
        issues.push("No eligible opted-in, non-suppressed recipients matched".into());
    }

    Ok(Json(CampaignPreflightResponse {
        campaign_id,
        total_matched,
        eligible_count,
        skipped_count,
        provider_connected,
        template_valid,
        issues,
    }))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct TestCampaignRequest {
    pub to: String,
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/campaigns/{campaign_id}/test",
    params(
        ("id" = Uuid, Path, description = "Profile ID"),
        ("campaign_id" = Uuid, Path, description = "Campaign ID")
    ),
    request_body = TestCampaignRequest,
    responses((status = 200, body = orqio_core::models::MessageJobDto)),
    security(("bearer_auth" = [])),
    tag = "Campaigns"
)]
pub async fn test_campaign(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, campaign_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<TestCampaignRequest>,
) -> Result<Json<orqio_core::models::MessageJobDto>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    let camp = campaign_repo::get_campaign(&state.pool, id, campaign_id).await?;
    integration_repo::require_active_integration(&state.pool, id, &camp.channel, None).await?;

    let payload = if camp.channel == "email" {
        let tpl = if let Some(tid) = camp.email_template_id {
            Some(template_repo::get_email_template(&state.pool, id, tid).await?)
        } else {
            None
        };
        let subj = camp
            .subject_override
            .as_deref()
            .or_else(|| tpl.as_ref().map(|t| t.subject.as_str()))
            .unwrap_or("Campaign Test");
        let html = camp
            .html_body_override
            .as_deref()
            .or_else(|| tpl.as_ref().map(|t| t.html_body.as_str()))
            .unwrap_or("");
        let text = camp
            .text_body_override
            .as_deref()
            .or_else(|| tpl.as_ref().map(|t| t.text_body.as_str()))
            .unwrap_or("");
        json!({
            "to": req.to.trim(),
            "subject": format!("[TEST] {subj}"),
            "html_body": html,
            "text_body": text,
        })
    } else {
        let tpl = if let Some(tid) = camp.whatsapp_template_id {
            Some(template_repo::get_whatsapp_template(&state.pool, id, tid).await?)
        } else {
            None
        };
        json!({
            "to_phone": req.to.trim(),
            "message": {
                "type": "template",
                "template_name": tpl.as_ref().map(|t| t.name.as_str()).unwrap_or("hello_world"),
                "language_code": tpl.as_ref().map(|t| t.language.as_str()).unwrap_or("en_US"),
                "body_parameters": camp.variables_json.get("body_parameters").cloned().unwrap_or_else(|| json!([]))
            },
            "customer_service_window_open": false
        })
    };

    let job = queue_repo::enqueue_message_job(
        &state.pool,
        id,
        &camp.channel,
        None,
        None,
        None,
        payload,
        &format!("camp_test:{campaign_id}:{}", Uuid::new_v4()),
        None,
        3,
    )
    .await?;
    Ok(Json(job))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/campaigns/{campaign_id}/start",
    params(
        ("id" = Uuid, Path, description = "Profile ID"),
        ("campaign_id" = Uuid, Path, description = "Campaign ID")
    ),
    responses((status = 200, body = CampaignDto)),
    security(("bearer_auth" = [])),
    tag = "Campaigns"
)]
pub async fn start_campaign(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, campaign_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<CampaignDto>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    let camp = campaign_repo::get_campaign(&state.pool, id, campaign_id).await?;
    integration_repo::require_active_integration(&state.pool, id, &camp.channel, None).await?;
    orqio_worker::enqueue_campaign_jobs(&state.pool, &camp).await?;
    let updated = campaign_repo::get_campaign(&state.pool, id, campaign_id).await?;

    let _ = queue_repo::write_audit_log(
        &state.pool,
        Some(auth.user_id),
        Some(id),
        "campaign.start",
        "campaign",
        Some(&campaign_id.to_string()),
        json!({ "channel": updated.channel, "total_recipients": updated.total_recipients }),
        auth.ip_address.as_deref(),
    )
    .await;

    Ok(Json(updated))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/campaigns/{campaign_id}/pause",
    params(
        ("id" = Uuid, Path, description = "Profile ID"),
        ("campaign_id" = Uuid, Path, description = "Campaign ID")
    ),
    responses((status = 200, body = CampaignDto)),
    security(("bearer_auth" = [])),
    tag = "Campaigns"
)]
pub async fn pause_campaign(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, campaign_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<CampaignDto>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    let updated = campaign_repo::update_campaign_status(&state.pool, id, campaign_id, "paused").await?;
    Ok(Json(updated))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/campaigns/{campaign_id}/resume",
    params(
        ("id" = Uuid, Path, description = "Profile ID"),
        ("campaign_id" = Uuid, Path, description = "Campaign ID")
    ),
    responses((status = 200, body = CampaignDto)),
    security(("bearer_auth" = [])),
    tag = "Campaigns"
)]
pub async fn resume_campaign(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, campaign_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<CampaignDto>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    let updated = campaign_repo::update_campaign_status(&state.pool, id, campaign_id, "running").await?;
    Ok(Json(updated))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/campaigns/{campaign_id}/cancel",
    params(
        ("id" = Uuid, Path, description = "Profile ID"),
        ("campaign_id" = Uuid, Path, description = "Campaign ID")
    ),
    responses((status = 200, body = CampaignDto)),
    security(("bearer_auth" = [])),
    tag = "Campaigns"
)]
pub async fn cancel_campaign(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, campaign_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<CampaignDto>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    campaign_repo::cancel_campaign_jobs(&state.pool, id, campaign_id).await?;
    let updated = campaign_repo::update_campaign_status(&state.pool, id, campaign_id, "cancelled").await?;
    Ok(Json(updated))
}
