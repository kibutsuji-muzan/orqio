use crate::{begin_admin_tx, begin_profile_tx, map_db_err};
use chrono::{DateTime, Utc};
use orqio_core::{
    models::{AutomationStepDto, AutomationWorkflowDto},
    AppError, AppResult,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, FromRow)]
struct WorkflowRow {
    id: Uuid,
    profile_id: Uuid,
    name: String,
    description: String,
    trigger_type: String,
    trigger_config_json: Value,
    status: String,
    last_executed_at: Option<DateTime<Utc>>,
    next_scheduled_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<WorkflowRow> for AutomationWorkflowDto {
    fn from(r: WorkflowRow) -> Self {
        Self {
            id: r.id,
            profile_id: r.profile_id,
            name: r.name,
            description: r.description,
            trigger_type: r.trigger_type,
            trigger_config_json: r.trigger_config_json,
            status: r.status,
            last_executed_at: r.last_executed_at,
            next_scheduled_at: r.next_scheduled_at,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(Debug, Clone, FromRow)]
struct StepRow {
    id: Uuid,
    workflow_id: Uuid,
    profile_id: Uuid,
    step_order: i32,
    step_key: String,
    name: String,
    step_type: String,
    config_json: Value,
    next_step_key: Option<String>,
    branch_true_key: Option<String>,
    branch_false_key: Option<String>,
}

impl From<StepRow> for AutomationStepDto {
    fn from(r: StepRow) -> Self {
        Self {
            id: r.id,
            workflow_id: r.workflow_id,
            profile_id: r.profile_id,
            step_order: r.step_order,
            step_key: r.step_key,
            name: r.name,
            step_type: r.step_type,
            config_json: r.config_json,
            next_step_key: r.next_step_key,
            branch_true_key: r.branch_true_key,
            branch_false_key: r.branch_false_key,
        }
    }
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize, ToSchema)]
pub struct AutomationRunDto {
    pub id: Uuid,
    pub workflow_id: Uuid,
    pub profile_id: Uuid,
    pub contact_id: Option<Uuid>,
    pub trigger_event_id: Option<String>,
    pub status: String,
    pub current_step_key: Option<String>,
    pub context_json: Value,
    pub is_dry_run: bool,
    pub next_resume_at: Option<DateTime<Utc>>,
    pub error_message: Option<String>,
    pub started_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize, ToSchema)]
pub struct AutomationExecStepDto {
    pub id: Uuid,
    pub run_id: Uuid,
    pub step_key: String,
    pub step_type: String,
    pub status: String,
    pub input_json: Value,
    pub output_json: Value,
    pub error_message: Option<String>,
    pub executed_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct NewAutomationStep {
    pub step_order: i32,
    pub step_key: String,
    pub name: String,
    pub step_type: String,
    pub config_json: Value,
    pub next_step_key: Option<String>,
    pub branch_true_key: Option<String>,
    pub branch_false_key: Option<String>,
}

pub async fn list_workflows(
    pool: &PgPool,
    profile_id: Uuid,
) -> AppResult<Vec<AutomationWorkflowDto>> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let rows = sqlx::query_as::<_, WorkflowRow>(
        r#"
        SELECT id, profile_id, name, description, trigger_type, trigger_config_json,
               status, last_executed_at, next_scheduled_at, created_at, updated_at
        FROM automation_workflows
        WHERE profile_id = $1
        ORDER BY updated_at DESC
        "#,
    )
    .bind(profile_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(rows.into_iter().map(Into::into).collect())
}

pub async fn get_workflow(
    pool: &PgPool,
    profile_id: Uuid,
    workflow_id: Uuid,
) -> AppResult<(AutomationWorkflowDto, Vec<AutomationStepDto>)> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let wf = sqlx::query_as::<_, WorkflowRow>(
        r#"
        SELECT id, profile_id, name, description, trigger_type, trigger_config_json,
               status, last_executed_at, next_scheduled_at, created_at, updated_at
        FROM automation_workflows
        WHERE profile_id = $1 AND id = $2
        "#,
    )
    .bind(profile_id)
    .bind(workflow_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_db_err)?
    .ok_or_else(|| AppError::NotFound("Workflow not found".into()))?;

    let steps = sqlx::query_as::<_, StepRow>(
        r#"
        SELECT id, workflow_id, profile_id, step_order, step_key, name, step_type,
               config_json, next_step_key, branch_true_key, branch_false_key
        FROM automation_steps
        WHERE profile_id = $1 AND workflow_id = $2
        ORDER BY step_order ASC
        "#,
    )
    .bind(profile_id)
    .bind(workflow_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_db_err)?;

    tx.commit().await.map_err(map_db_err)?;
    Ok((wf.into(), steps.into_iter().map(Into::into).collect()))
}

pub async fn create_workflow(
    pool: &PgPool,
    profile_id: Uuid,
    name: &str,
    description: &str,
    trigger_type: &str,
    trigger_config_json: Value,
    status: &str,
    next_scheduled_at: Option<DateTime<Utc>>,
    steps: Vec<NewAutomationStep>,
    created_by: Uuid,
) -> AppResult<(AutomationWorkflowDto, Vec<AutomationStepDto>)> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let wf = sqlx::query_as::<_, WorkflowRow>(
        r#"
        INSERT INTO automation_workflows (
            profile_id, name, description, trigger_type, trigger_config_json,
            status, next_scheduled_at, created_by
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        RETURNING id, profile_id, name, description, trigger_type, trigger_config_json,
                  status, last_executed_at, next_scheduled_at, created_at, updated_at
        "#,
    )
    .bind(profile_id)
    .bind(name.trim())
    .bind(description.trim())
    .bind(trigger_type)
    .bind(trigger_config_json)
    .bind(status)
    .bind(next_scheduled_at)
    .bind(created_by)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_db_err)?;

    let mut inserted_steps = Vec::with_capacity(steps.len());
    for s in steps {
        let row = sqlx::query_as::<_, StepRow>(
            r#"
            INSERT INTO automation_steps (
                workflow_id, profile_id, step_order, step_key, name, step_type,
                config_json, next_step_key, branch_true_key, branch_false_key
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
            RETURNING id, workflow_id, profile_id, step_order, step_key, name, step_type,
                      config_json, next_step_key, branch_true_key, branch_false_key
            "#,
        )
        .bind(wf.id)
        .bind(profile_id)
        .bind(s.step_order)
        .bind(s.step_key)
        .bind(s.name)
        .bind(s.step_type)
        .bind(s.config_json)
        .bind(s.next_step_key)
        .bind(s.branch_true_key)
        .bind(s.branch_false_key)
        .fetch_one(&mut *tx)
        .await
        .map_err(map_db_err)?;
        inserted_steps.push(row.into());
    }

    tx.commit().await.map_err(map_db_err)?;
    Ok((wf.into(), inserted_steps))
}

pub async fn update_workflow(
    pool: &PgPool,
    profile_id: Uuid,
    workflow_id: Uuid,
    name: Option<&str>,
    description: Option<&str>,
    trigger_type: Option<&str>,
    trigger_config_json: Option<Value>,
    status: Option<&str>,
    next_scheduled_at: Option<DateTime<Utc>>,
    steps: Option<Vec<NewAutomationStep>>,
) -> AppResult<(AutomationWorkflowDto, Vec<AutomationStepDto>)> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let wf = sqlx::query_as::<_, WorkflowRow>(
        r#"
        UPDATE automation_workflows
        SET name = COALESCE($3, name),
            description = COALESCE($4, description),
            trigger_type = COALESCE($5, trigger_type),
            trigger_config_json = COALESCE($6, trigger_config_json),
            status = COALESCE($7, status),
            next_scheduled_at = COALESCE($8, next_scheduled_at)
        WHERE profile_id = $1 AND id = $2
        RETURNING id, profile_id, name, description, trigger_type, trigger_config_json,
                  status, last_executed_at, next_scheduled_at, created_at, updated_at
        "#,
    )
    .bind(profile_id)
    .bind(workflow_id)
    .bind(name)
    .bind(description)
    .bind(trigger_type)
    .bind(trigger_config_json)
    .bind(status)
    .bind(next_scheduled_at)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_db_err)?
    .ok_or_else(|| AppError::NotFound("Workflow not found".into()))?;

    if let Some(new_steps) = steps {
        sqlx::query("DELETE FROM automation_steps WHERE profile_id = $1 AND workflow_id = $2")
            .bind(profile_id)
            .bind(workflow_id)
            .execute(&mut *tx)
            .await
            .map_err(map_db_err)?;

        for s in new_steps {
            sqlx::query(
                r#"
                INSERT INTO automation_steps (
                    workflow_id, profile_id, step_order, step_key, name, step_type,
                    config_json, next_step_key, branch_true_key, branch_false_key
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
                "#,
            )
            .bind(workflow_id)
            .bind(profile_id)
            .bind(s.step_order)
            .bind(s.step_key)
            .bind(s.name)
            .bind(s.step_type)
            .bind(s.config_json)
            .bind(s.next_step_key)
            .bind(s.branch_true_key)
            .bind(s.branch_false_key)
            .execute(&mut *tx)
            .await
            .map_err(map_db_err)?;
        }
    }

    let step_rows = sqlx::query_as::<_, StepRow>(
        r#"
        SELECT id, workflow_id, profile_id, step_order, step_key, name, step_type,
               config_json, next_step_key, branch_true_key, branch_false_key
        FROM automation_steps
        WHERE profile_id = $1 AND workflow_id = $2
        ORDER BY step_order ASC
        "#,
    )
    .bind(profile_id)
    .bind(workflow_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_db_err)?;

    tx.commit().await.map_err(map_db_err)?;
    Ok((wf.into(), step_rows.into_iter().map(Into::into).collect()))
}

pub async fn delete_workflow(
    pool: &PgPool,
    profile_id: Uuid,
    workflow_id: Uuid,
) -> AppResult<()> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let res = sqlx::query("DELETE FROM automation_workflows WHERE profile_id = $1 AND id = $2")
        .bind(profile_id)
        .bind(workflow_id)
        .execute(&mut *tx)
        .await
        .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("Workflow not found".into()));
    }
    Ok(())
}

pub async fn create_automation_run(
    pool: &PgPool,
    profile_id: Uuid,
    workflow_id: Uuid,
    contact_id: Option<Uuid>,
    trigger_event_id: Option<&str>,
    idempotency_key: Option<&str>,
    first_step_key: Option<&str>,
    context_json: Value,
    is_dry_run: bool,
) -> AppResult<AutomationRunDto> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let run = sqlx::query_as::<_, AutomationRunDto>(
        r#"
        INSERT INTO automation_runs (
            workflow_id, profile_id, contact_id, trigger_event_id, idempotency_key,
            status, current_step_key, context_json, is_dry_run, next_resume_at
        )
        VALUES ($1, $2, $3, $4, $5, 'running', $6, $7, $8, NOW())
        ON CONFLICT (idempotency_key) DO UPDATE SET updated_at = NOW()
        RETURNING id, workflow_id, profile_id, contact_id, trigger_event_id, status,
                  current_step_key, context_json, is_dry_run, next_resume_at,
                  error_message, started_at, completed_at
        "#,
    )
    .bind(workflow_id)
    .bind(profile_id)
    .bind(contact_id)
    .bind(trigger_event_id)
    .bind(idempotency_key)
    .bind(first_step_key)
    .bind(context_json)
    .bind(is_dry_run)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_db_err)?;

    sqlx::query("UPDATE automation_workflows SET last_executed_at = NOW() WHERE id = $1 AND profile_id = $2")
        .bind(workflow_id)
        .bind(profile_id)
        .execute(&mut *tx)
        .await
        .map_err(map_db_err)?;

    tx.commit().await.map_err(map_db_err)?;
    Ok(run)
}

pub async fn list_workflow_runs(
    pool: &PgPool,
    profile_id: Uuid,
    workflow_id: Option<Uuid>,
) -> AppResult<Vec<AutomationRunDto>> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let rows = sqlx::query_as::<_, AutomationRunDto>(
        r#"
        SELECT id, workflow_id, profile_id, contact_id, trigger_event_id, status,
               current_step_key, context_json, is_dry_run, next_resume_at,
               error_message, started_at, completed_at
        FROM automation_runs
        WHERE profile_id = $1 AND ($2::uuid IS NULL OR workflow_id = $2)
        ORDER BY started_at DESC
        LIMIT 100
        "#,
    )
    .bind(profile_id)
    .bind(workflow_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(rows)
}

pub async fn list_run_execution_steps(
    pool: &PgPool,
    profile_id: Uuid,
    run_id: Uuid,
) -> AppResult<Vec<AutomationExecStepDto>> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let rows = sqlx::query_as::<_, AutomationExecStepDto>(
        r#"
        SELECT id, run_id, step_key, step_type, status, input_json, output_json, error_message, executed_at
        FROM automation_execution_steps
        WHERE profile_id = $1 AND run_id = $2
        ORDER BY executed_at ASC
        "#,
    )
    .bind(profile_id)
    .bind(run_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(rows)
}

pub async fn record_execution_step(
    pool: &PgPool,
    profile_id: Uuid,
    run_id: Uuid,
    step_key: &str,
    step_type: &str,
    status: &str,
    input_json: Value,
    output_json: Value,
    error_message: Option<&str>,
) -> AppResult<()> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    sqlx::query(
        r#"
        INSERT INTO automation_execution_steps (
            run_id, profile_id, step_key, step_type, status, input_json, output_json, error_message
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        "#,
    )
    .bind(run_id)
    .bind(profile_id)
    .bind(step_key)
    .bind(step_type)
    .bind(status)
    .bind(input_json)
    .bind(output_json)
    .bind(error_message)
    .execute(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(())
}

pub async fn claim_due_automation_runs(
    pool: &PgPool,
    worker_id: &str,
    limit: i64,
) -> AppResult<Vec<AutomationRunDto>> {
    let mut tx = begin_admin_tx(pool).await?;
    let rows = sqlx::query_as::<_, AutomationRunDto>(
        r#"
        WITH picked AS (
            SELECT id
            FROM automation_runs
            WHERE status IN ('running', 'waiting')
              AND (next_resume_at IS NULL OR next_resume_at <= NOW())
              AND (locked_at IS NULL OR locked_at < NOW() - INTERVAL '120 seconds')
            ORDER BY COALESCE(next_resume_at, started_at) ASC
            LIMIT $1
            FOR UPDATE SKIP LOCKED
        )
        UPDATE automation_runs ar
        SET locked_at = NOW(), locked_by = $2, status = 'running'
        FROM picked
        WHERE ar.id = picked.id
        RETURNING ar.id, ar.workflow_id, ar.profile_id, ar.contact_id, ar.trigger_event_id,
                  ar.status, ar.current_step_key, ar.context_json, ar.is_dry_run,
                  ar.next_resume_at, ar.error_message, ar.started_at, ar.completed_at
        "#,
    )
    .bind(limit)
    .bind(worker_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(rows)
}

pub async fn update_automation_run_state(
    pool: &PgPool,
    profile_id: Uuid,
    run_id: Uuid,
    status: &str,
    current_step_key: Option<&str>,
    context_json: Value,
    next_resume_at: Option<DateTime<Utc>>,
    error_message: Option<&str>,
) -> AppResult<()> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    sqlx::query(
        r#"
        UPDATE automation_runs
        SET status = $3,
            current_step_key = $4,
            context_json = $5,
            next_resume_at = $6,
            error_message = $7,
            locked_at = NULL,
            locked_by = NULL,
            completed_at = CASE WHEN $3 IN ('completed', 'failed', 'cancelled') THEN NOW() ELSE completed_at END
        WHERE profile_id = $1 AND id = $2
        "#,
    )
    .bind(profile_id)
    .bind(run_id)
    .bind(status)
    .bind(current_step_key)
    .bind(context_json)
    .bind(next_resume_at)
    .bind(error_message)
    .execute(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(())
}

pub async fn find_active_workflows_by_trigger(
    pool: &PgPool,
    profile_id: Uuid,
    trigger_type: &str,
) -> AppResult<Vec<AutomationWorkflowDto>> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let rows = sqlx::query_as::<_, WorkflowRow>(
        r#"
        SELECT id, profile_id, name, description, trigger_type, trigger_config_json,
               status, last_executed_at, next_scheduled_at, created_at, updated_at
        FROM automation_workflows
        WHERE profile_id = $1 AND trigger_type = $2 AND status = 'active'
        "#,
    )
    .bind(profile_id)
    .bind(trigger_type)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(rows.into_iter().map(Into::into).collect())
}

pub async fn claim_due_scheduled_workflows(pool: &PgPool) -> AppResult<Vec<AutomationWorkflowDto>> {
    let mut tx = begin_admin_tx(pool).await?;
    let rows = sqlx::query_as::<_, WorkflowRow>(
        r#"
        SELECT id, profile_id, name, description, trigger_type, trigger_config_json,
               status, last_executed_at, next_scheduled_at, created_at, updated_at
        FROM automation_workflows
        WHERE status = 'active'
          AND trigger_type IN ('scheduled_once', 'scheduled_recurring')
          AND next_scheduled_at IS NOT NULL
          AND next_scheduled_at <= NOW()
        FOR UPDATE SKIP LOCKED
        LIMIT 20
        "#,
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(map_db_err)?;

    for wf in &rows {
        let interval_secs = wf
            .trigger_config_json
            .get("interval_seconds")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        if wf.trigger_type == "scheduled_recurring" && interval_secs > 0 {
            sqlx::query(
                "UPDATE automation_workflows SET next_scheduled_at = NOW() + ($2 * INTERVAL '1 second') WHERE id = $1",
            )
            .bind(wf.id)
            .bind(interval_secs)
            .execute(&mut *tx)
            .await
            .map_err(map_db_err)?;
        } else {
            sqlx::query("UPDATE automation_workflows SET next_scheduled_at = NULL WHERE id = $1")
                .bind(wf.id)
                .execute(&mut *tx)
                .await
                .map_err(map_db_err)?;
        }
    }

    tx.commit().await.map_err(map_db_err)?;
    Ok(rows.into_iter().map(Into::into).collect())
}
