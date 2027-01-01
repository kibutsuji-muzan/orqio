pub mod job_processor;
pub mod workflow_engine;

use chrono::{DateTime, Duration, Utc};
use orqio_core::AppConfig;
use orqio_db::{automation_repo, campaign_repo, crm_repo, profile_repo, queue_repo, template_repo};
use rand::Rng;
use serde_json::json;
use sqlx::PgPool;
use std::sync::{
    atomic::{AtomicI64, Ordering},
    Arc,
};
use tokio::sync::{watch, Semaphore};
use tracing::{error, info, warn};

pub async fn run_worker_loop(
    pool: PgPool,
    config: Arc<AppConfig>,
    mut shutdown_rx: watch::Receiver<bool>,
) {
    let worker_id = format!("worker-{}", uuid::Uuid::new_v4());
    let hostname = std::env::var("HOSTNAME").unwrap_or_else(|_| "localhost".into());
    let semaphore = Arc::new(Semaphore::new(config.worker_concurrency.max(1)));
    let active_jobs = Arc::new(AtomicI64::new(0));
    let processed_delta = Arc::new(AtomicI64::new(0));
    let failed_delta = Arc::new(AtomicI64::new(0));

    info!(%worker_id, concurrency = config.worker_concurrency, "Starting Orqio background worker");

    // Recover any interrupted processing jobs older than 120 seconds on startup
    match queue_repo::recover_interrupted_jobs(&pool, 120).await {
        Ok(n) if n > 0 => info!(recovered = n, "Recovered interrupted jobs on startup"),
        Ok(_) => {}
        Err(e) => warn!(error = %e, "Failed to recover interrupted jobs on startup"),
    }

    let mut heartbeat_tick = tokio::time::interval(std::time::Duration::from_secs(10));
    let mut poll_tick = tokio::time::interval(std::time::Duration::from_millis(
        config.worker_poll_interval_ms.max(250),
    ));

    loop {
        tokio::select! {
            _ = shutdown_rx.changed() => {
                if *shutdown_rx.borrow() {
                    info!("Worker received shutdown signal; waiting for active jobs to drain");
                    break;
                }
            }
            _ = heartbeat_tick.tick() => {
                let active = active_jobs.load(Ordering::Relaxed) as i32;
                let proc_d = processed_delta.swap(0, Ordering::Relaxed);
                let fail_d = failed_delta.swap(0, Ordering::Relaxed);
                if let Err(e) = queue_repo::upsert_worker_heartbeat(&pool, &worker_id, &hostname, active, proc_d, fail_d).await {
                    warn!(error = %e, "Failed to update worker heartbeat");
                }
                let _ = queue_repo::recover_interrupted_jobs(&pool, 180).await;
            }
            _ = poll_tick.tick() => {
                // 1. Trigger due scheduled campaigns
                if let Ok(due_campaigns) = campaign_repo::fetch_due_scheduled_campaigns(&pool).await {
                    for camp in due_campaigns {
                        if let Err(e) = enqueue_campaign_jobs(&pool, &camp).await {
                            error!(campaign_id = %camp.id, error = %e, "Failed to start scheduled campaign");
                        }
                    }
                }

                // 2. Trigger due scheduled workflows
                if let Ok(due_wfs) = automation_repo::claim_due_scheduled_workflows(&pool).await {
                    for wf in due_wfs {
                        if let Ok((_, steps)) = automation_repo::get_workflow(&pool, wf.profile_id, wf.id).await {
                            let first_key = steps.first().map(|s| s.step_key.as_str());
                            let idem = format!("sched:{}:{}", wf.id, Utc::now().timestamp());
                            let _ = automation_repo::create_automation_run(
                                &pool,
                                wf.profile_id,
                                wf.id,
                                None,
                                Some("scheduled"),
                                Some(&idem),
                                first_key,
                                json!({ "trigger": "scheduled" }),
                                false,
                            ).await;
                        }
                    }
                }

                // 3. Advance due automation runs
                if let Ok(runs) = automation_repo::claim_due_automation_runs(&pool, &worker_id, 10).await {
                    for run in runs {
                        let pool_c = pool.clone();
                        let cfg_c = config.clone();
                        tokio::spawn(async move {
                            if let Err(e) = workflow_engine::advance_automation_run(&pool_c, &cfg_c, run).await {
                                error!(error = %e, "Automation run execution error");
                            }
                        });
                    }
                }

                // 4. Claim and process pending message jobs
                let available = semaphore.available_permits();
                if available > 0 {
                    match queue_repo::claim_pending_jobs(&pool, &worker_id, available as i64).await {
                        Ok(jobs) => {
                            for job in jobs {
                                let permit = match semaphore.clone().acquire_owned().await {
                                    Ok(p) => p,
                                    Err(_) => break,
                                };
                                let pool_c = pool.clone();
                                let cfg_c = config.clone();
                                let active_c = active_jobs.clone();
                                let proc_c = processed_delta.clone();
                                let fail_c = failed_delta.clone();
                                active_c.fetch_add(1, Ordering::Relaxed);
                                tokio::spawn(async move {
                                    let _permit = permit;
                                    match job_processor::process_message_job(&pool_c, &cfg_c, &job).await {
                                        Ok(_) => {
                                            proc_c.fetch_add(1, Ordering::Relaxed);
                                        }
                                        Err(e) => {
                                            fail_c.fetch_add(1, Ordering::Relaxed);
                                            warn!(job_id = %job.id, error = %e, "Message job processing failed");
                                        }
                                    }
                                    active_c.fetch_sub(1, Ordering::Relaxed);
                                });
                            }
                        }
                        Err(e) => warn!(error = %e, "Failed to claim pending jobs"),
                    }
                }
            }
        }
    }

    // Wait for in-flight jobs up to 15 seconds on graceful shutdown
    for _ in 0..30 {
        if active_jobs.load(Ordering::Relaxed) == 0 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }
    info!("Worker shutdown complete");
}

/// Computes per-recipient staggered send timestamps with jittered cooldown,
/// batch pauses every `batch_size` emails, and +24h rollovers past `daily_limit`.
pub fn compute_email_schedule_times(
    count: usize,
    base_time: DateTime<Utc>,
    min_cooldown_seconds: i32,
    max_cooldown_seconds: i32,
    batch_size: i32,
    batch_pause_minutes: i32,
    daily_limit: i32,
    already_sent_today: i64,
    rng: &mut impl Rng,
) -> Vec<DateTime<Utc>> {
    let min_s = min_cooldown_seconds.clamp(0, 86_400) as i64;
    let max_s = max_cooldown_seconds.clamp(min_s as i32, 86_400) as i64;
    let batch_n = batch_size.clamp(0, 10_000) as usize;
    let pause_s = batch_pause_minutes.clamp(0, 1_440) as i64 * 60;
    let limit = daily_limit.max(0) as i64;
    let sent_today = already_sent_today.max(0);

    let mut out = Vec::with_capacity(count);
    let mut cursor = base_time;
    // Always track relative to day 0 so when sent_today >= limit, the first queued email rolls to tomorrow.
    let mut current_day_bucket = 0i64;

    for i in 0..count {
        let rolled_day = if limit > 0 {
            let bucket = (sent_today + i as i64) / limit;
            if bucket > current_day_bucket {
                let next_day_start = base_time + Duration::days(bucket);
                cursor = cursor.max(next_day_start);
                current_day_bucket = bucket;
                true
            } else {
                false
            }
        } else {
            false
        };

        if i > 0 && !rolled_day {
            let cooldown = if max_s > min_s {
                rng.gen_range(min_s..=max_s)
            } else {
                min_s
            };
            cursor += Duration::seconds(cooldown);
            if batch_n > 0 && i % batch_n == 0 && pause_s > 0 {
                cursor += Duration::seconds(pause_s);
            }
        }

        out.push(cursor);
    }

    out
}

pub async fn enqueue_campaign_jobs(
    pool: &PgPool,
    campaign: &orqio_core::models::CampaignDto,
) -> orqio_core::AppResult<()> {
    let recipients = campaign_repo::resolve_campaign_recipients(
        pool,
        campaign.profile_id,
        &campaign.channel,
        campaign.list_id,
        campaign.tag_id,
    )
    .await?;

    let mut total = 0i32;
    let mut skipped = 0i32;

    let eligible_count = recipients.iter().filter(|r| r.eligible).count();
    let email_schedule = if campaign.channel == "email" && eligible_count > 0 {
        let settings = profile_repo::get_profile_settings(pool, campaign.profile_id).await?;
        let sent_today =
            queue_repo::count_profile_messages_today(pool, campaign.profile_id, "email").await?;
        let base_time = campaign.scheduled_at.unwrap_or_else(Utc::now).max(Utc::now());
        let mut rng = rand::thread_rng();
        compute_email_schedule_times(
            eligible_count,
            base_time,
            settings.email_cooldown_min_seconds,
            settings.email_cooldown_max_seconds,
            settings.email_batch_size,
            settings.email_batch_pause_minutes,
            settings.daily_email_limit,
            sent_today,
            &mut rng,
        )
    } else {
        Vec::new()
    };
    let mut email_idx = 0usize;

    // Load template if specified
    let email_tpl = if let Some(tid) = campaign.email_template_id {
        Some(template_repo::get_email_template(pool, campaign.profile_id, tid).await?)
    } else {
        None
    };
    let wa_tpl = if let Some(tid) = campaign.whatsapp_template_id {
        Some(template_repo::get_whatsapp_template(pool, campaign.profile_id, tid).await?)
    } else {
        None
    };

    campaign_repo::update_campaign_status(pool, campaign.profile_id, campaign.id, "running").await?;

    for rec in recipients {
        total += 1;
        if !rec.eligible {
            skipped += 1;
            let _ = campaign_repo::upsert_campaign_recipient(
                pool,
                campaign.profile_id,
                campaign.id,
                rec.id,
                "skipped",
                rec.skip_reason.as_deref(),
            )
            .await;
            continue;
        }

        let vars = orqio_core::normalize::build_contact_variables(
            &rec.full_name,
            rec.email.as_deref(),
            rec.phone.as_deref(),
            rec.company.as_deref(),
            rec.address.as_deref(),
            &rec.custom_fields_json,
            Some(&campaign.variables_json),
        );

        let payload = if campaign.channel == "email" {
            let subj_raw = campaign
                .subject_override
                .as_deref()
                .or_else(|| email_tpl.as_ref().map(|t| t.subject.as_str()))
                .unwrap_or("Message");
            let html_raw = campaign
                .html_body_override
                .as_deref()
                .or_else(|| email_tpl.as_ref().map(|t| t.html_body.as_str()))
                .unwrap_or("");
            let text_raw = campaign
                .text_body_override
                .as_deref()
                .or_else(|| email_tpl.as_ref().map(|t| t.text_body.as_str()))
                .unwrap_or("");

            let subject = orqio_core::normalize::render_template_strict(subj_raw, &vars, true)?;
            let html_body = orqio_core::normalize::render_template_strict(html_raw, &vars, true)?;
            let text_body = orqio_core::normalize::render_template_strict(text_raw, &vars, true)?;

            json!({
                "to": rec.email,
                "subject": subject,
                "html_body": html_body,
                "text_body": text_body,
            })
        } else {
            let tpl_name = wa_tpl
                .as_ref()
                .map(|t| t.name.clone())
                .unwrap_or_else(|| "hello_world".into());
            let lang = wa_tpl
                .as_ref()
                .map(|t| t.language.clone())
                .unwrap_or_else(|| "en_US".into());
            let body_params: Vec<String> = campaign
                .variables_json
                .get("body_parameters")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str())
                        .map(|s| {
                            orqio_core::normalize::render_template_strict(s, &vars, true)
                                .unwrap_or_else(|_| s.to_string())
                        })
                        .collect()
                })
                .unwrap_or_default();

            json!({
                "to_phone": rec.phone,
                "message": {
                    "type": "template",
                    "template_name": tpl_name,
                    "language_code": lang,
                    "body_parameters": body_params
                },
                "customer_service_window_open": false
            })
        };

        let scheduled_at = if campaign.channel == "email" {
            let ts = email_schedule.get(email_idx).copied();
            email_idx += 1;
            ts
        } else {
            None
        };

        let idem = format!("campaign:{}:contact:{}", campaign.id, rec.id);
        queue_repo::enqueue_message_job(
            pool,
            campaign.profile_id,
            &campaign.channel,
            Some(rec.id),
            Some(campaign.id),
            None,
            payload,
            &idem,
            scheduled_at,
            5,
        )
        .await?;

        let _ = campaign_repo::upsert_campaign_recipient(
            pool,
            campaign.profile_id,
            campaign.id,
            rec.id,
            "queued",
            None,
        )
        .await;
    }

    campaign_repo::set_campaign_totals(pool, campaign.profile_id, campaign.id, total, skipped)
        .await?;
    campaign_repo::refresh_campaign_counters(pool, campaign.profile_id, campaign.id).await?;
    let _ = crm_repo::list_tags(pool, campaign.profile_id).await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::{rngs::StdRng, SeedableRng};

    #[test]
    fn test_email_pacing_cooldown_and_batch_pauses() {
        let base = Utc::now();
        let mut rng = StdRng::seed_from_u64(42);
        let times = compute_email_schedule_times(6, base, 30, 60, 2, 10, 100, 0, &mut rng);
        assert_eq!(times.len(), 6);
        assert_eq!(times[0], base);

        let gap_1 = (times[1] - times[0]).num_seconds();
        assert!((30..=60).contains(&gap_1), "gap_1={gap_1}");

        // Index 2 starts batch #2 -> cooldown [30,60] + 600s pause
        let gap_2 = (times[2] - times[1]).num_seconds();
        assert!((630..=660).contains(&gap_2), "gap_2={gap_2}");

        let gap_3 = (times[3] - times[2]).num_seconds();
        assert!((30..=60).contains(&gap_3), "gap_3={gap_3}");

        // Index 4 starts batch #3 -> cooldown [30,60] + 600s pause
        let gap_4 = (times[4] - times[3]).num_seconds();
        assert!((630..=660).contains(&gap_4), "gap_4={gap_4}");
    }

    #[test]
    fn test_email_pacing_disabled_batch_and_daily_rollover() {
        let base = Utc::now();
        let mut rng = StdRng::seed_from_u64(7);
        let times = compute_email_schedule_times(4, base, 15, 15, 0, 30, 3, 1, &mut rng);
        assert_eq!((times[1] - times[0]).num_seconds(), 15);
        // already_sent_today=1, daily_limit=3 -> indices 0,1 stay day 0; index 2 rolls to day +1
        assert!((times[2] - base).num_seconds() >= 86_400);
        assert_eq!((times[3] - times[2]).num_seconds(), 15);
    }

    #[test]
    fn test_email_pacing_already_at_daily_limit_rolls_first_email() {
        let base = Utc::now();
        let mut rng = StdRng::seed_from_u64(9);
        let times = compute_email_schedule_times(3, base, 30, 30, 25, 30, 50, 50, &mut rng);
        assert_eq!((times[0] - base).num_seconds(), 86_400);
        assert_eq!((times[1] - times[0]).num_seconds(), 30);
        assert_eq!((times[2] - times[1]).num_seconds(), 30);
    }
}
