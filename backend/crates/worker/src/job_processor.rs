use chrono::{DateTime, Duration, Utc};
use orqio_core::{AppConfig, AppError, AppResult};
use orqio_db::{
    campaign_repo, crm_repo, integration_repo, profile_repo,
    queue_repo::{self, JobRow},
};
use orqio_providers::{
    EmailAttachment, EmailMessageRequest, EmailProvider, GmailCredentials, GmailProvider,
    MetaWhatsAppConfig, MetaWhatsAppProvider, SmtpConfig, SmtpProvider, WhatsAppMessageRequest,
    WhatsAppMessageType, WhatsAppProvider,
};
use rand::Rng;
use sqlx::PgPool;

fn compute_backoff_with_jitter(attempts: i32) -> DateTime<Utc> {
    let base_secs = (2i64.saturating_pow((attempts as u32).min(10))) * 5;
    let capped = base_secs.min(3600);
    let jitter = rand::thread_rng().gen_range(0..=5);
    Utc::now() + Duration::seconds(capped + jitter)
}

pub async fn process_message_job(pool: &PgPool, config: &AppConfig, job: &JobRow) -> AppResult<()> {
    let res = execute_job_inner(pool, config, job).await;
    match res {
        Ok(()) => {
            queue_repo::complete_job(pool, job.profile_id, job.id).await?;
            if let Some(cid) = job.campaign_id {
                let _ = campaign_repo::refresh_campaign_counters(pool, job.profile_id, cid).await;
            }
            Ok(())
        }
        Err(err) => {
            let (permanent, code) = match &err {
                AppError::Provider { permanent, code, .. } => (*permanent, code.clone()),
                AppError::Validation(_) | AppError::NotFound(_) | AppError::Forbidden(_) => {
                    (true, "validation_error".into())
                }
                _ => (false, "worker_error".into()),
            };
            let msg = err.to_string();
            let next_retry = compute_backoff_with_jitter(job.attempts);
            queue_repo::fail_job(
                pool,
                job.profile_id,
                job.id,
                job.attempts,
                job.max_attempts,
                &msg,
                permanent,
                next_retry,
            )
            .await?;

            if permanent || job.attempts >= job.max_attempts {
                let to_addr = job
                    .payload_json
                    .get("to")
                    .or_else(|| job.payload_json.get("to_phone"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("unknown");
                let _ = queue_repo::record_message(
                    pool,
                    job.profile_id,
                    job.contact_id,
                    job.campaign_id,
                    job.automation_run_id,
                    Some(job.id),
                    &job.channel,
                    "outbound",
                    &job.channel,
                    None,
                    to_addr,
                    None,
                    job.payload_json.get("subject").and_then(|v| v.as_str()),
                    None,
                    "failed",
                    Some(&code),
                    Some(&msg),
                )
                .await;
                if let Some(cid) = job.campaign_id {
                    if let Some(contact_id) = job.contact_id {
                        let _ = campaign_repo::upsert_campaign_recipient(
                            pool,
                            job.profile_id,
                            cid,
                            contact_id,
                            "failed",
                            Some(&msg),
                        )
                        .await;
                    }
                    let _ = campaign_repo::refresh_campaign_counters(pool, job.profile_id, cid).await;
                }
            }
            Err(err)
        }
    }
}

async fn execute_job_inner(pool: &PgPool, config: &AppConfig, job: &JobRow) -> AppResult<()> {
    // Verify profile is active
    let profile = profile_repo::get_profile(pool, job.profile_id).await?;
    if profile.status != "active" {
        return Err(AppError::Validation(format!(
            "Profile '{}' is {} and cannot send messages",
            profile.name, profile.status
        )));
    }

    // Re-check contact consent and suppression before sending
    if let Some(contact_id) = job.contact_id {
        let contact = crm_repo::get_contact(pool, job.profile_id, contact_id).await?;
        if job.channel == "email" {
            if !contact.email_opt_in {
                return Err(AppError::Validation(
                    "Contact has opted out of email communication".into(),
                ));
            }
            if let Some(email) = &contact.email {
                if crm_repo::is_recipient_suppressed(pool, job.profile_id, "email", email).await? {
                    return Err(AppError::Validation("Recipient email is suppressed".into()));
                }
            }
        } else {
            if !contact.whatsapp_opt_in {
                return Err(AppError::Validation(
                    "Contact has opted out of WhatsApp communication".into(),
                ));
            }
            if let Some(phone) = &contact.phone {
                if crm_repo::is_recipient_suppressed(pool, job.profile_id, "whatsapp", phone)
                    .await?
                {
                    return Err(AppError::Validation(
                        "Recipient phone is suppressed".into(),
                    ));
                }
            }
        }
    }

    if job.channel == "email" {
        send_email_job(pool, config, job).await
    } else if job.channel == "whatsapp" {
        send_whatsapp_job(pool, config, job).await
    } else {
        Err(AppError::Validation(format!(
            "Unsupported channel '{}'",
            job.channel
        )))
    }
}

async fn send_email_job(pool: &PgPool, config: &AppConfig, job: &JobRow) -> AppResult<()> {
    let settings = profile_repo::get_profile_settings(pool, job.profile_id).await?;
    let sent_today = queue_repo::count_profile_messages_today(pool, job.profile_id, "email").await?;
    if sent_today >= settings.daily_email_limit as i64 {
        return Err(AppError::RateLimited(format!(
            "Profile daily email limit ({}) reached",
            settings.daily_email_limit
        )));
    }
    let preferred = job
        .payload_json
        .get("provider")
        .and_then(|v| v.as_str())
        .unwrap_or(&settings.default_email_provider);

    let integration = match integration_repo::require_active_integration(
        pool,
        job.profile_id,
        "email",
        Some(preferred),
    )
    .await
    {
        Ok(i) => i,
        Err(_) => {
            integration_repo::require_active_integration(pool, job.profile_id, "email", None)
                .await?
        }
    };

    let creds = integration_repo::load_encrypted_credentials(
        pool,
        &config.encryption_master_key,
        job.profile_id,
        integration.id,
    )
    .await?;

    let to = job
        .payload_json
        .get("to")
        .and_then(|v| v.as_str())
        .ok_or_else(|| AppError::Validation("Missing recipient 'to' email".into()))?
        .to_string();

    if crm_repo::is_recipient_suppressed(pool, job.profile_id, "email", &to).await? {
        return Err(AppError::Validation("Recipient email is suppressed".into()));
    }

    let from_email = integration
        .config_json
        .get("sender_email")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .or(integration.account_identifier.as_deref())
        .ok_or_else(|| AppError::Validation("Sender email is not configured".into()))?
        .to_string();

    let from_name = integration
        .config_json
        .get("sender_name")
        .and_then(|v| v.as_str())
        .map(ToString::to_string);
    let reply_to = integration
        .config_json
        .get("reply_to_email")
        .and_then(|v| v.as_str())
        .map(ToString::to_string);
    let signature = integration
        .config_json
        .get("signature")
        .and_then(|v| v.as_str())
        .map(ToString::to_string);

    let subject = job
        .payload_json
        .get("subject")
        .and_then(|v| v.as_str())
        .unwrap_or("(No subject)")
        .to_string();
    let html_body = job
        .payload_json
        .get("html_body")
        .and_then(|v| v.as_str())
        .map(ToString::to_string);
    let text_body = job
        .payload_json
        .get("text_body")
        .and_then(|v| v.as_str())
        .map(ToString::to_string);
    let attachments: Vec<EmailAttachment> = job
        .payload_json
        .get("attachments")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();

    let req = EmailMessageRequest {
        to: to.clone(),
        from_name,
        from_email: from_email.clone(),
        reply_to,
        subject: subject.clone(),
        html_body: html_body.clone(),
        text_body: text_body.clone(),
        signature,
        attachments,
    };

    let result = if integration.provider == "gmail" {
        let access_token = creds
            .get("access_token")
            .map(|(v, _)| v.clone())
            .unwrap_or_default();
        let expires_at = creds.get("access_token").and_then(|(_, e)| *e);
        let refresh_token = creds.get("refresh_token").map(|(v, _)| v.clone());
        let oauth = integration_repo::resolve_google_oauth_credentials(
            pool,
            &config.encryption_master_key,
            &config.api_public_url,
            job.profile_id,
        )
        .await?;
        let gmail_creds = GmailCredentials {
            access_token,
            refresh_token,
            expires_at,
            client_id: oauth.client_id,
            client_secret: oauth.client_secret,
            account_email: integration.account_identifier.clone(),
        };
        let provider = GmailProvider::new(gmail_creds, config.simulation_mode);
        let res = provider.send_email(&req).await?;
        if let Some(new_tok) = &res.refreshed_access_token {
            let _ = integration_repo::store_encrypted_credential(
                pool,
                &config.encryption_master_key,
                job.profile_id,
                integration.id,
                "access_token",
                new_tok,
                res.refreshed_expires_at,
            )
            .await;
        }
        res
    } else {
        let host = integration
            .config_json
            .get("host")
            .and_then(|v| v.as_str())
            .ok_or_else(|| AppError::Validation("SMTP host missing".into()))?
            .to_string();
        let port = integration
            .config_json
            .get("port")
            .and_then(|v| v.as_u64())
            .unwrap_or(587) as u16;
        let username = integration
            .config_json
            .get("username")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let use_tls = integration
            .config_json
            .get("use_tls")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        let password = creds
            .get("smtp_password")
            .map(|(v, _)| v.clone())
            .unwrap_or_default();

        let provider = SmtpProvider::new(
            SmtpConfig {
                host,
                port,
                username,
                password,
                use_tls,
            },
            config.simulation_mode,
        );
        provider.send_email(&req).await?
    };

    let _ = integration_repo::set_integration_health(
        pool,
        job.profile_id,
        integration.id,
        "connected",
        false,
        true,
        None,
    )
    .await;

    let preview = text_body
        .as_deref()
        .or(html_body.as_deref())
        .map(|s| s.chars().take(200).collect::<String>());

    queue_repo::record_message(
        pool,
        job.profile_id,
        job.contact_id,
        job.campaign_id,
        job.automation_run_id,
        Some(job.id),
        "email",
        "outbound",
        &result.provider,
        Some(&result.provider_message_id),
        &to,
        Some(&from_email),
        Some(&subject),
        preview.as_deref(),
        &result.status,
        None,
        None,
    )
    .await?;

    if let Some(cid) = job.contact_id {
        let _ = crm_repo::touch_contact_last_contacted(pool, job.profile_id, cid).await;
    }
    if let (Some(camp_id), Some(cid)) = (job.campaign_id, job.contact_id) {
        let _ = campaign_repo::upsert_campaign_recipient(
            pool,
            job.profile_id,
            camp_id,
            cid,
            "sent",
            None,
        )
        .await;
    }

    Ok(())
}

async fn send_whatsapp_job(pool: &PgPool, config: &AppConfig, job: &JobRow) -> AppResult<()> {
    let settings = profile_repo::get_profile_settings(pool, job.profile_id).await?;
    let sent_today = queue_repo::count_profile_messages_today(pool, job.profile_id, "whatsapp").await?;
    if sent_today >= settings.daily_whatsapp_limit as i64 {
        return Err(AppError::RateLimited(format!(
            "Profile daily WhatsApp limit ({}) reached",
            settings.daily_whatsapp_limit
        )));
    }
    let integration = integration_repo::require_active_integration(
        pool,
        job.profile_id,
        "whatsapp",
        Some("meta_whatsapp"),
    )
    .await?;

    let creds = integration_repo::load_encrypted_credentials(
        pool,
        &config.encryption_master_key,
        job.profile_id,
        integration.id,
    )
    .await?;

    let to_phone = job
        .payload_json
        .get("to_phone")
        .and_then(|v| v.as_str())
        .ok_or_else(|| AppError::Validation("Missing recipient 'to_phone'".into()))?
        .to_string();

    if crm_repo::is_recipient_suppressed(pool, job.profile_id, "whatsapp", &to_phone).await? {
        return Err(AppError::Validation("Recipient phone is suppressed".into()));
    }

    let message: WhatsAppMessageType = serde_json::from_value(
        job.payload_json
            .get("message")
            .cloned()
            .ok_or_else(|| AppError::Validation("Missing WhatsApp 'message' payload".into()))?,
    )
    .map_err(|e| AppError::Validation(format!("Invalid WhatsApp message payload: {e}")))?;

    let window_open = job
        .payload_json
        .get("customer_service_window_open")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    let wa_cfg = MetaWhatsAppConfig {
        app_id: integration
            .config_json
            .get("app_id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        app_secret: creds
            .get("app_secret")
            .map(|(v, _)| v.clone())
            .unwrap_or_default(),
        waba_id: integration
            .config_json
            .get("waba_id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        phone_number_id: integration
            .config_json
            .get("phone_number_id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        access_token: creds
            .get("access_token")
            .map(|(v, _)| v.clone())
            .unwrap_or_default(),
        graph_api_version: integration
            .config_json
            .get("graph_api_version")
            .and_then(|v| v.as_str())
            .unwrap_or("v21.0")
            .to_string(),
        webhook_verify_token: integration
            .config_json
            .get("webhook_verify_token")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
    };

    let provider = MetaWhatsAppProvider::new(wa_cfg, config.simulation_mode);
    let res = provider
        .send_message(&WhatsAppMessageRequest {
            to_phone: to_phone.clone(),
            message: message.clone(),
            customer_service_window_open: window_open,
        })
        .await?;

    let _ = integration_repo::set_integration_health(
        pool,
        job.profile_id,
        integration.id,
        "connected",
        false,
        true,
        None,
    )
    .await;

    let preview = match &message {
        WhatsAppMessageType::Template { template_name, .. } => format!("Template: {template_name}"),
        WhatsAppMessageType::Text { body, .. } => body.chars().take(200).collect(),
        WhatsAppMessageType::Media { media_kind, media_url, .. } => {
            format!("{media_kind}: {media_url}")
        }
    };

    queue_repo::record_message(
        pool,
        job.profile_id,
        job.contact_id,
        job.campaign_id,
        job.automation_run_id,
        Some(job.id),
        "whatsapp",
        "outbound",
        "meta_whatsapp",
        Some(&res.provider_message_id),
        &to_phone,
        integration.account_identifier.as_deref(),
        None,
        Some(&preview),
        &res.status,
        None,
        None,
    )
    .await?;

    if let Some(cid) = job.contact_id {
        let _ = crm_repo::touch_contact_last_contacted(pool, job.profile_id, cid).await;
    }
    if let (Some(camp_id), Some(cid)) = (job.campaign_id, job.contact_id) {
        let _ = campaign_repo::upsert_campaign_recipient(
            pool,
            job.profile_id,
            camp_id,
            cid,
            "accepted",
            None,
        )
        .await;
    }

    Ok(())
}
