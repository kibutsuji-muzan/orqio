use crate::{error::ApiError, extractors::AuthUser, state::AppState};
use axum::{
    extract::{Path, Query, State},
    Json,
};
use chrono::{DateTime, Utc};
use orqio_core::models::{AutomationStepDto, AutomationWorkflowDto};
use orqio_db::automation_repo::{
    self, AutomationExecStepDto, AutomationRunDto, NewAutomationStep,
};
use orqio_worker::workflow_engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Serialize, ToSchema)]
pub struct WorkflowDetailResponse {
    pub workflow: AutomationWorkflowDto,
    pub steps: Vec<AutomationStepDto>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateWorkflowRequest {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub trigger_type: String,
    #[serde(default)]
    pub trigger_config_json: Value,
    #[serde(default = "default_inactive")]
    pub status: String,
    pub next_scheduled_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub steps: Vec<NewAutomationStep>,
}
fn default_inactive() -> String {
    "inactive".into()
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateWorkflowRequest {
    pub name: Option<String>,
    pub description: Option<String>,
    pub trigger_type: Option<String>,
    pub trigger_config_json: Option<Value>,
    pub status: Option<String>,
    pub next_scheduled_at: Option<DateTime<Utc>>,
    pub steps: Option<Vec<NewAutomationStep>>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ExecuteWorkflowRequest {
    pub contact_id: Option<Uuid>,
    #[serde(default)]
    pub context_json: Value,
    #[serde(default)]
    pub is_dry_run: bool,
    pub idempotency_key: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ListRunsQuery {
    pub workflow_id: Option<Uuid>,
}

#[utoipa::path(
    get,
    path = "/profiles/{id}/automations",
    params(("id" = Uuid, Path, description = "Profile ID")),
    responses((status = 200, body = [AutomationWorkflowDto])),
    security(("bearer_auth" = [])),
    tag = "Automations"
)]
pub async fn list_automations(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<AutomationWorkflowDto>>, ApiError> {
    auth.require_profile_access(&state, id, "viewer").await?;
    Ok(Json(automation_repo::list_workflows(&state.pool, id).await?))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/automations",
    params(("id" = Uuid, Path, description = "Profile ID")),
    request_body = CreateWorkflowRequest,
    responses((status = 200, body = WorkflowDetailResponse)),
    security(("bearer_auth" = [])),
    tag = "Automations"
)]
pub async fn create_automation(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<CreateWorkflowRequest>,
) -> Result<Json<WorkflowDetailResponse>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    let (workflow, steps) = automation_repo::create_workflow(
        &state.pool,
        id,
        &req.name,
        &req.description,
        &req.trigger_type,
        req.trigger_config_json,
        &req.status,
        req.next_scheduled_at,
        req.steps,
        auth.user_id,
    )
    .await?;
    Ok(Json(WorkflowDetailResponse { workflow, steps }))
}

#[utoipa::path(
    get,
    path = "/profiles/{id}/automations/{automation_id}",
    params(
        ("id" = Uuid, Path, description = "Profile ID"),
        ("automation_id" = Uuid, Path, description = "Automation Workflow ID")
    ),
    responses((status = 200, body = WorkflowDetailResponse)),
    security(("bearer_auth" = [])),
    tag = "Automations"
)]
pub async fn get_automation(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, automation_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<WorkflowDetailResponse>, ApiError> {
    auth.require_profile_access(&state, id, "viewer").await?;
    let (workflow, steps) = automation_repo::get_workflow(&state.pool, id, automation_id).await?;
    Ok(Json(WorkflowDetailResponse { workflow, steps }))
}

#[utoipa::path(
    patch,
    path = "/profiles/{id}/automations/{automation_id}",
    params(
        ("id" = Uuid, Path, description = "Profile ID"),
        ("automation_id" = Uuid, Path, description = "Automation Workflow ID")
    ),
    request_body = UpdateWorkflowRequest,
    responses((status = 200, body = WorkflowDetailResponse)),
    security(("bearer_auth" = [])),
    tag = "Automations"
)]
pub async fn update_automation(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, automation_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<UpdateWorkflowRequest>,
) -> Result<Json<WorkflowDetailResponse>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    let (workflow, steps) = automation_repo::update_workflow(
        &state.pool,
        id,
        automation_id,
        req.name.as_deref(),
        req.description.as_deref(),
        req.trigger_type.as_deref(),
        req.trigger_config_json,
        req.status.as_deref(),
        req.next_scheduled_at,
        req.steps,
    )
    .await?;
    Ok(Json(WorkflowDetailResponse { workflow, steps }))
}

#[utoipa::path(
    delete,
    path = "/profiles/{id}/automations/{automation_id}",
    params(
        ("id" = Uuid, Path, description = "Profile ID"),
        ("automation_id" = Uuid, Path, description = "Automation Workflow ID")
    ),
    responses((status = 200, body = serde_json::Value)),
    security(("bearer_auth" = [])),
    tag = "Automations"
)]
pub async fn delete_automation(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, automation_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Value>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    automation_repo::delete_workflow(&state.pool, id, automation_id).await?;
    Ok(Json(json!({ "deleted": true })))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/automations/{automation_id}/duplicate",
    params(
        ("id" = Uuid, Path, description = "Profile ID"),
        ("automation_id" = Uuid, Path, description = "Automation Workflow ID")
    ),
    responses((status = 200, body = WorkflowDetailResponse)),
    security(("bearer_auth" = [])),
    tag = "Automations"
)]
pub async fn duplicate_automation(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, automation_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<WorkflowDetailResponse>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    let (wf, steps) = automation_repo::get_workflow(&state.pool, id, automation_id).await?;
    let new_steps = steps
        .into_iter()
        .map(|s| NewAutomationStep {
            step_order: s.step_order,
            step_key: s.step_key,
            name: s.name,
            step_type: s.step_type,
            config_json: s.config_json,
            next_step_key: s.next_step_key,
            branch_true_key: s.branch_true_key,
            branch_false_key: s.branch_false_key,
        })
        .collect();
    let (workflow, created_steps) = automation_repo::create_workflow(
        &state.pool,
        id,
        &format!("{} (Copy)", wf.name),
        &wf.description,
        &wf.trigger_type,
        wf.trigger_config_json,
        "inactive",
        wf.next_scheduled_at,
        new_steps,
        auth.user_id,
    )
    .await?;
    Ok(Json(WorkflowDetailResponse {
        workflow,
        steps: created_steps,
    }))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/automations/{automation_id}/execute",
    params(
        ("id" = Uuid, Path, description = "Profile ID"),
        ("automation_id" = Uuid, Path, description = "Automation Workflow ID")
    ),
    request_body = ExecuteWorkflowRequest,
    responses((status = 200, body = AutomationRunDto)),
    security(("bearer_auth" = [])),
    tag = "Automations"
)]
pub async fn execute_automation(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, automation_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ExecuteWorkflowRequest>,
) -> Result<Json<AutomationRunDto>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    let (_, steps) = automation_repo::get_workflow(&state.pool, id, automation_id).await?;
    let first_key = steps.first().map(|s| s.step_key.as_str());
    let run = automation_repo::create_automation_run(
        &state.pool,
        id,
        automation_id,
        req.contact_id,
        Some("manual"),
        req.idempotency_key.as_deref(),
        first_key,
        req.context_json,
        req.is_dry_run,
    )
    .await?;

    // Immediately advance first turn so dry-run / immediate steps show right away
    let _ = workflow_engine::advance_automation_run(&state.pool, &state.config, run.clone()).await;
    let runs = automation_repo::list_workflow_runs(&state.pool, id, Some(automation_id)).await?;
    let updated = runs.into_iter().find(|r| r.id == run.id).unwrap_or(run);
    Ok(Json(updated))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/automations/{automation_id}/pause",
    params(
        ("id" = Uuid, Path, description = "Profile ID"),
        ("automation_id" = Uuid, Path, description = "Automation Workflow ID")
    ),
    responses((status = 200, body = AutomationWorkflowDto)),
    security(("bearer_auth" = [])),
    tag = "Automations"
)]
pub async fn pause_automation(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, automation_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<AutomationWorkflowDto>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    let (wf, _) = automation_repo::update_workflow(
        &state.pool,
        id,
        automation_id,
        None,
        None,
        None,
        None,
        Some("paused"),
        None,
        None,
    )
    .await?;
    Ok(Json(wf))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/automations/{automation_id}/resume",
    params(
        ("id" = Uuid, Path, description = "Profile ID"),
        ("automation_id" = Uuid, Path, description = "Automation Workflow ID")
    ),
    responses((status = 200, body = AutomationWorkflowDto)),
    security(("bearer_auth" = [])),
    tag = "Automations"
)]
pub async fn resume_automation(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, automation_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<AutomationWorkflowDto>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    let (wf, _) = automation_repo::update_workflow(
        &state.pool,
        id,
        automation_id,
        None,
        None,
        None,
        None,
        Some("active"),
        None,
        None,
    )
    .await?;
    Ok(Json(wf))
}

#[utoipa::path(
    get,
    path = "/profiles/{id}/automations/runs",
    params(("id" = Uuid, Path, description = "Profile ID")),
    responses((status = 200, body = [AutomationRunDto])),
    security(("bearer_auth" = [])),
    tag = "Automations"
)]
pub async fn list_runs(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Query(q): Query<ListRunsQuery>,
) -> Result<Json<Vec<AutomationRunDto>>, ApiError> {
    auth.require_profile_access(&state, id, "viewer").await?;
    Ok(Json(
        automation_repo::list_workflow_runs(&state.pool, id, q.workflow_id).await?,
    ))
}

#[utoipa::path(
    get,
    path = "/profiles/{id}/automations/runs/{run_id}/steps",
    params(
        ("id" = Uuid, Path, description = "Profile ID"),
        ("run_id" = Uuid, Path, description = "Run ID")
    ),
    responses((status = 200, body = [AutomationExecStepDto])),
    security(("bearer_auth" = [])),
    tag = "Automations"
)]
pub async fn list_run_steps(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, run_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Vec<AutomationExecStepDto>>, ApiError> {
    auth.require_profile_access(&state, id, "viewer").await?;
    Ok(Json(
        automation_repo::list_run_execution_steps(&state.pool, id, run_id).await?,
    ))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/automations/trigger",
    params(("id" = Uuid, Path, description = "Profile ID")),
    request_body = ExecuteWorkflowRequest,
    responses((status = 200, body = [AutomationRunDto])),
    security(("bearer_auth" = [])),
    tag = "Automations"
)]
pub async fn trigger_api_event(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<ExecuteWorkflowRequest>,
) -> Result<Json<Vec<AutomationRunDto>>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    let event_id = req
        .idempotency_key
        .unwrap_or_else(|| Uuid::new_v4().to_string());
    let runs = workflow_engine::trigger_workflows_for_event(
        &state.pool,
        id,
        "api_event",
        req.contact_id,
        &event_id,
        req.context_json,
    )
    .await?;
    Ok(Json(runs))
}
