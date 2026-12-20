use chrono::{Duration, Utc};
use orqio_core::{
    models::{AutomationStepDto, ContactDto},
    normalize::{build_contact_variables, render_template_strict},
    AppConfig, AppError, AppResult,
};
use orqio_db::{
    automation_repo::{self, AutomationRunDto},
    crm_repo, queue_repo, template_repo,
};
use serde_json::{json, Value};
use sqlx::PgPool;
use std::collections::HashMap;
use uuid::Uuid;

pub async fn trigger_workflows_for_event(
    pool: &PgPool,
    profile_id: Uuid,
    trigger_type: &str,
    contact_id: Option<Uuid>,
    event_id: &str,
    context_json: Value,
) -> AppResult<Vec<AutomationRunDto>> {
    let workflows =
        automation_repo::find_active_workflows_by_trigger(pool, profile_id, trigger_type).await?;
    let mut runs = Vec::new();
    for wf in workflows {
        let (_, steps) = automation_repo::get_workflow(pool, profile_id, wf.id).await?;
        let first_step = steps.first().map(|s| s.step_key.as_str());
        let idem = format!("trig:{}:{}:{}", wf.id, trigger_type, event_id);
        let run = automation_repo::create_automation_run(
            pool,
            profile_id,
            wf.id,
            contact_id,
            Some(event_id),
            Some(&idem),
            first_step,
            context_json.clone(),
            false,
        )
        .await?;
        runs.push(run);
    }
    Ok(runs)
}

pub async fn advance_automation_run(
    pool: &PgPool,
    _config: &AppConfig,
    mut run: AutomationRunDto,
) -> AppResult<()> {
    let (wf, steps) = automation_repo::get_workflow(pool, run.profile_id, run.workflow_id).await?;
    if wf.status == "paused" && !run.is_dry_run {
        automation_repo::update_automation_run_state(
            pool,
            run.profile_id,
            run.id,
            "paused",
            run.current_step_key.as_deref(),
            run.context_json,
            None,
            None,
        )
        .await?;
        return Ok(());
    }

    let step_map: HashMap<String, AutomationStepDto> = steps
        .iter()
        .cloned()
        .map(|s| (s.step_key.clone(), s))
        .collect();

    let mut current_key = run
        .current_step_key
        .clone()
        .or_else(|| steps.first().map(|s| s.step_key.clone()));

    let mut contact = if let Some(cid) = run.contact_id {
        crm_repo::get_contact(pool, run.profile_id, cid).await.ok()
    } else {
        None
    };

    for _iter in 0..50 {
        let Some(key) = current_key.clone() else {
            automation_repo::update_automation_run_state(
                pool,
                run.profile_id,
                run.id,
                "completed",
                None,
                run.context_json,
                None,
                None,
            )
            .await?;
            return Ok(());
        };

        let Some(step) = step_map.get(&key) else {
            automation_repo::update_automation_run_state(
                pool,
                run.profile_id,
                run.id,
                "failed",
                Some(&key),
                run.context_json,
                None,
                Some(&format!("Step '{key}' not found")),
            )
            .await?;
            return Ok(());
        };

        match step.step_type.as_str() {
            "stop" => {
                let _ = automation_repo::record_execution_step(
                    pool,
                    run.profile_id,
                    run.id,
                    &step.step_key,
                    &step.step_type,
                    "completed",
                    step.config_json.clone(),
                    json!({ "stopped": true }),
                    None,
                )
                .await;
                automation_repo::update_automation_run_state(
                    pool,
                    run.profile_id,
                    run.id,
                    "completed",
                    None,
                    run.context_json,
                    None,
                    None,
                )
                .await?;
                return Ok(());
            }
            "wait" => {
                let wait_seconds = step
                    .config_json
                    .get("duration_seconds")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(60)
                    .max(1);

                let next_key = step.next_step_key.as_deref();
                if run.is_dry_run {
                    let _ = automation_repo::record_execution_step(
                        pool,
                        run.profile_id,
                        run.id,
                        &step.step_key,
                        "wait",
                        "completed",
                        step.config_json.clone(),
                        json!({ "dry_run_skipped_wait_seconds": wait_seconds }),
                        None,
                    )
                    .await;
                    current_key = next_key.map(ToString::to_string);
                    continue;
                }

                let resume_at = Utc::now() + Duration::seconds(wait_seconds);
                let _ = automation_repo::record_execution_step(
                    pool,
                    run.profile_id,
                    run.id,
                    &step.step_key,
                    "wait",
                    "waiting",
                    step.config_json.clone(),
                    json!({ "resume_at": resume_at }),
                    None,
                )
                .await;
                automation_repo::update_automation_run_state(
                    pool,
                    run.profile_id,
                    run.id,
                    "waiting",
                    next_key,
                    run.context_json,
                    Some(resume_at),
                    None,
                )
                .await?;
                return Ok(());
            }
            "condition" | "branch" => {
                let passed = evaluate_condition(pool, run.profile_id, contact.as_ref(), &run.context_json, &step.config_json).await?;
                let next_key = if passed {
                    step.branch_true_key
                        .clone()
                        .or_else(|| step.next_step_key.clone())
                } else {
                    step.branch_false_key.clone()
                };
                let _ = automation_repo::record_execution_step(
                    pool,
                    run.profile_id,
                    run.id,
                    &step.step_key,
                    &step.step_type,
                    "completed",
                    step.config_json.clone(),
                    json!({ "result": passed, "next_step": next_key }),
                    None,
                )
                .await;
                run.context_json["last_step_status"] = json!(if passed { "true" } else { "false" });
                current_key = next_key;
            }
            "action" => {
                let action_res = execute_action(
                    pool,
                    &run,
                    step,
                    contact.as_ref(),
                )
                .await;
                match action_res {
                    Ok(out) => {
                        let _ = automation_repo::record_execution_step(
                            pool,
                            run.profile_id,
                            run.id,
                            &step.step_key,
                            "action",
                            "completed",
                            step.config_json.clone(),
                            out,
                            None,
                        )
                        .await;
                        run.context_json["last_step_status"] = json!("completed");
                        // Refresh contact in case action updated it
                        if let Some(cid) = run.contact_id {
                            contact = crm_repo::get_contact(pool, run.profile_id, cid).await.ok();
                        }
                        current_key = step.next_step_key.clone();
                    }
                    Err(e) => {
                        let err_s = e.to_string();
                        let _ = automation_repo::record_execution_step(
                            pool,
                            run.profile_id,
                            run.id,
                            &step.step_key,
                            "action",
                            "failed",
                            step.config_json.clone(),
                            json!({}),
                            Some(&err_s),
                        )
                        .await;
                        run.context_json["last_step_status"] = json!("failed");
                        automation_repo::update_automation_run_state(
                            pool,
                            run.profile_id,
                            run.id,
                            "failed",
                            Some(&step.step_key),
                            run.context_json,
                            None,
                            Some(&err_s),
                        )
                        .await?;
                        return Ok(());
                    }
                }
            }
            other => {
                return Err(AppError::Validation(format!("Unknown step_type '{other}'")));
            }
        }
    }

    automation_repo::update_automation_run_state(
        pool,
        run.profile_id,
        run.id,
        "failed",
        current_key.as_deref(),
        run.context_json,
        None,
        Some("Workflow exceeded maximum step execution limit (50)"),
    )
    .await?;
    Ok(())
}

async fn evaluate_condition(
    pool: &PgPool,
    profile_id: Uuid,
    contact: Option<&ContactDto>,
    ctx: &Value,
    cfg: &Value,
) -> AppResult<bool> {
    let kind = cfg
        .get("condition_type")
        .and_then(|v| v.as_str())
        .unwrap_or("email_available");

    match kind {
        "email_available" => Ok(contact
            .map(|c| c.email_opt_in && c.email.as_deref().map(|s| !s.is_empty()).unwrap_or(false))
            .unwrap_or(false)),
        "whatsapp_available" => Ok(contact
            .map(|c| c.whatsapp_opt_in && c.phone.as_deref().map(|s| !s.is_empty()).unwrap_or(false))
            .unwrap_or(false)),
        "contact_field" | "custom_field" => {
            let Some(c) = contact else { return Ok(false); };
            let field = cfg.get("field").and_then(|v| v.as_str()).unwrap_or("");
            let op = cfg.get("operator").and_then(|v| v.as_str()).unwrap_or("equals");
            let expected = cfg.get("value").and_then(|v| v.as_str()).unwrap_or("");

            let actual = match field {
                "full_name" | "name" => Some(c.full_name.clone()),
                "email" => c.email.clone(),
                "phone" => c.phone.clone(),
                "company" => c.company.clone(),
                "source" => Some(c.source.clone()),
                other => c.custom_fields_json.get(other).map(|v| match v {
                    Value::String(s) => s.clone(),
                    other_v => other_v.to_string(),
                }),
            }
            .unwrap_or_default();

            Ok(match op {
                "equals" => actual.eq_ignore_ascii_case(expected),
                "not_equals" => !actual.eq_ignore_ascii_case(expected),
                "contains" => actual.to_lowercase().contains(&expected.to_lowercase()),
                "is_not_empty" => !actual.trim().is_empty(),
                _ => false,
            })
        }
        "tag" => {
            let Some(c) = contact else { return Ok(false); };
            let tag_name = cfg.get("tag_name").and_then(|v| v.as_str()).unwrap_or("");
            let tags = crm_repo::get_contact_tags(pool, profile_id, c.id).await?;
            Ok(tags.iter().any(|t| t.name.eq_ignore_ascii_case(tag_name)))
        }
        "list_membership" => {
            let Some(c) = contact else { return Ok(false); };
            let list_id_str = cfg.get("list_id").and_then(|v| v.as_str()).unwrap_or("");
            let Ok(list_id) = Uuid::parse_str(list_id_str) else {
                return Ok(false);
            };
            let (members, _) =
                crm_repo::list_contacts(pool, profile_id, None, Some(list_id), None, 1000, 0)
                    .await?;
            Ok(members.iter().any(|m| m.id == c.id))
        }
        "previous_step_status" => {
            let expected = cfg.get("expected").and_then(|v| v.as_str()).unwrap_or("completed");
            Ok(ctx
                .get("last_step_status")
                .and_then(|v| v.as_str())
                .map(|s| s == expected)
                .unwrap_or(false))
        }
        "datetime_window" => {
            let hour = Utc::now().format("%H").to_string().parse::<u32>().unwrap_or(12);
            let start = cfg.get("start_hour_utc").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let end = cfg.get("end_hour_utc").and_then(|v| v.as_u64()).unwrap_or(23) as u32;
            Ok(hour >= start && hour <= end)
        }
        _ => Ok(true),
    }
}

async fn execute_action(
    pool: &PgPool,
    run: &AutomationRunDto,
    step: &AutomationStepDto,
    contact: Option<&ContactDto>,
) -> AppResult<Value> {
    let action_type = step
        .config_json
        .get("action_type")
        .and_then(|v| v.as_str())
        .unwrap_or("");

    match action_type {
        "send_email" => {
            let c = contact.ok_or_else(|| {
                AppError::Validation("send_email action requires a contact".into())
            })?;
            let to = c.email.clone().ok_or_else(|| {
                AppError::Validation("Contact has no email address".into())
            })?;
            let vars = build_contact_variables(
                &c.full_name,
                c.email.as_deref(),
                c.phone.as_deref(),
                c.company.as_deref(),
                c.address.as_deref(),
                &c.custom_fields_json,
                Some(&run.context_json),
            );

            let (subj_tpl, html_tpl, text_tpl) = if let Some(tid_str) =
                step.config_json.get("template_id").and_then(|v| v.as_str())
            {
                let tid = Uuid::parse_str(tid_str)
                    .map_err(|_| AppError::Validation("Invalid template_id UUID".into()))?;
                let tpl = template_repo::get_email_template(pool, run.profile_id, tid).await?;
                (tpl.subject, tpl.html_body, tpl.text_body)
            } else {
                (
                    step.config_json
                        .get("subject")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Automated message")
                        .to_string(),
                    step.config_json
                        .get("html_body")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    step.config_json
                        .get("text_body")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                )
            };

            let subject = render_template_strict(&subj_tpl, &vars, true)?;
            let html_body = render_template_strict(&html_tpl, &vars, true)?;
            let text_body = render_template_strict(&text_tpl, &vars, true)?;

            if run.is_dry_run {
                return Ok(json!({ "dry_run": true, "channel": "email", "to": to, "subject": subject }));
            }

            let idem = format!("wf:{}:{}", run.id, step.step_key);
            let job = queue_repo::enqueue_message_job(
                pool,
                run.profile_id,
                "email",
                Some(c.id),
                None,
                Some(run.id),
                json!({
                    "to": to,
                    "subject": subject,
                    "html_body": html_body,
                    "text_body": text_body,
                }),
                &idem,
                None,
                5,
            )
            .await?;
            Ok(json!({ "enqueued_job_id": job.id }))
        }
        "send_whatsapp" => {
            let c = contact.ok_or_else(|| {
                AppError::Validation("send_whatsapp action requires a contact".into())
            })?;
            let to_phone = c.phone.clone().ok_or_else(|| {
                AppError::Validation("Contact has no phone number".into())
            })?;
            let template_name = step
                .config_json
                .get("template_name")
                .and_then(|v| v.as_str())
                .unwrap_or("hello_world");
            let language_code = step
                .config_json
                .get("language_code")
                .and_then(|v| v.as_str())
                .unwrap_or("en_US");
            let vars = build_contact_variables(
                &c.full_name,
                c.email.as_deref(),
                c.phone.as_deref(),
                c.company.as_deref(),
                c.address.as_deref(),
                &c.custom_fields_json,
                Some(&run.context_json),
            );
            let params: Vec<String> = step
                .config_json
                .get("body_parameters")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str())
                        .map(|s| render_template_strict(s, &vars, true).unwrap_or_else(|_| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();

            if run.is_dry_run {
                return Ok(json!({
                    "dry_run": true,
                    "channel": "whatsapp",
                    "to_phone": to_phone,
                    "template_name": template_name
                }));
            }

            let idem = format!("wf:{}:{}", run.id, step.step_key);
            let job = queue_repo::enqueue_message_job(
                pool,
                run.profile_id,
                "whatsapp",
                Some(c.id),
                None,
                Some(run.id),
                json!({
                    "to_phone": to_phone,
                    "message": {
                        "type": "template",
                        "template_name": template_name,
                        "language_code": language_code,
                        "body_parameters": params
                    },
                    "customer_service_window_open": false
                }),
                &idem,
                None,
                5,
            )
            .await?;
            Ok(json!({ "enqueued_job_id": job.id }))
        }
        "add_tag" => {
            let c = contact.ok_or_else(|| AppError::Validation("add_tag requires a contact".into()))?;
            let tag_name = step
                .config_json
                .get("tag_name")
                .and_then(|v| v.as_str())
                .ok_or_else(|| AppError::Validation("tag_name is required".into()))?;
            if run.is_dry_run {
                return Ok(json!({ "dry_run": true, "add_tag": tag_name }));
            }
            let tag = crm_repo::create_or_get_tag(pool, run.profile_id, tag_name, None).await?;
            crm_repo::assign_tag_to_contact(pool, run.profile_id, tag.id, c.id).await?;
            Ok(json!({ "tag_id": tag.id, "tag_name": tag.name }))
        }
        "remove_tag" => {
            let c = contact.ok_or_else(|| AppError::Validation("remove_tag requires a contact".into()))?;
            let tag_name = step
                .config_json
                .get("tag_name")
                .and_then(|v| v.as_str())
                .ok_or_else(|| AppError::Validation("tag_name is required".into()))?;
            if run.is_dry_run {
                return Ok(json!({ "dry_run": true, "remove_tag": tag_name }));
            }
            let tags = crm_repo::list_tags(pool, run.profile_id).await?;
            if let Some(tag) = tags.into_iter().find(|t| t.name.eq_ignore_ascii_case(tag_name)) {
                crm_repo::remove_tag_from_contact(pool, run.profile_id, tag.id, c.id).await?;
            }
            Ok(json!({ "removed_tag": tag_name }))
        }
        "add_to_list" => {
            let c = contact.ok_or_else(|| AppError::Validation("add_to_list requires a contact".into()))?;
            let list_id = step
                .config_json
                .get("list_id")
                .and_then(|v| v.as_str())
                .and_then(|s| Uuid::parse_str(s).ok())
                .ok_or_else(|| AppError::Validation("Valid list_id is required".into()))?;
            if run.is_dry_run {
                return Ok(json!({ "dry_run": true, "add_to_list": list_id }));
            }
            crm_repo::add_contact_to_list(pool, run.profile_id, list_id, c.id).await?;
            Ok(json!({ "list_id": list_id }))
        }
        "remove_from_list" => {
            let c = contact.ok_or_else(|| AppError::Validation("remove_from_list requires a contact".into()))?;
            let list_id = step
                .config_json
                .get("list_id")
                .and_then(|v| v.as_str())
                .and_then(|s| Uuid::parse_str(s).ok())
                .ok_or_else(|| AppError::Validation("Valid list_id is required".into()))?;
            if run.is_dry_run {
                return Ok(json!({ "dry_run": true, "remove_from_list": list_id }));
            }
            crm_repo::remove_contact_from_list(pool, run.profile_id, list_id, c.id).await?;
            Ok(json!({ "removed_from_list": list_id }))
        }
        "update_contact" => {
            let c = contact.ok_or_else(|| AppError::Validation("update_contact requires a contact".into()))?;
            let notes = step.config_json.get("notes").and_then(|v| v.as_str());
            let company = step.config_json.get("company").and_then(|v| v.as_str());
            let custom = step.config_json.get("custom_fields_json").cloned();
            if run.is_dry_run {
                return Ok(json!({ "dry_run": true, "update_contact": c.id }));
            }
            crm_repo::update_contact(
                pool,
                run.profile_id,
                c.id,
                None,
                None,
                None,
                company,
                None,
                notes,
                custom,
                None,
                None,
            )
            .await?;
            Ok(json!({ "updated_contact": c.id }))
        }
        "trigger_webhook" => {
            let url = step
                .config_json
                .get("url")
                .and_then(|v| v.as_str())
                .ok_or_else(|| AppError::Validation("Webhook url is required".into()))?;
            if run.is_dry_run {
                return Ok(json!({ "dry_run": true, "webhook_url": url }));
            }
            let client = reqwest::Client::new();
            let resp = client
                .post(url)
                .json(&json!({
                    "profile_id": run.profile_id,
                    "workflow_id": run.workflow_id,
                    "run_id": run.id,
                    "contact": contact,
                    "context": run.context_json,
                }))
                .send()
                .await
                .map_err(|e| AppError::Provider {
                    code: "webhook_network".into(),
                    message: e.to_string(),
                    permanent: false,
                })?;
            Ok(json!({ "status": resp.status().as_u16() }))
        }
        other => Err(AppError::Validation(format!(
            "Unsupported action_type '{other}'"
        ))),
    }
}
