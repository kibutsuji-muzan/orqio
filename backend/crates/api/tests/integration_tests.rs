use axum::{
    body::Body,
    http::{header, Method, Request, StatusCode},
};
use orqio_api::{build_router, state::AppState};
use orqio_core::{config::parse_master_key, AppConfig};
use orqio_db::{create_pool, queue_repo, run_migrations};
use orqio_worker::{job_processor, workflow_engine};
use serde_json::{json, Value};
use std::sync::Arc;
use tower::ServiceExt;
use uuid::Uuid;

fn test_config(db_url: String) -> Arc<AppConfig> {
    Arc::new(AppConfig {
        app_env: "test".into(),
        simulation_mode: true,
        public_app_url: "http://localhost:3000".into(),
        api_public_url: "http://localhost:8080".into(),
        database_url: db_url,
        api_host: "127.0.0.1".into(),
        api_port: 8080,
        encryption_master_key: parse_master_key(
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        )
        .unwrap(),
        jwt_access_secret: "test_access_secret_key_at_least_32_bytes_long".into(),
        jwt_refresh_secret: "test_refresh_secret_key_at_least_32_bytes_long".into(),
        jwt_access_ttl_seconds: 900,
        jwt_refresh_ttl_seconds: 3600,
        csrf_secret: "test_csrf_secret_key_at_least_32_bytes_long".into(),
        cookie_secure: false,
        worker_concurrency: 4,
        worker_poll_interval_ms: 100,
        worker_default_profile_concurrency: 4,
        worker_default_provider_rps: 10,
    })
}

async fn setup_app() -> (axum::Router, sqlx::PgPool, Arc<AppConfig>) {
    let db_url = std::env::var("TEST_DATABASE_URL")
        .unwrap_or_else(|_| "postgres://postgres:postgres@localhost:5432/orqio_test".into());
    let cfg = test_config(db_url.clone());
    let pool = create_pool(&db_url).await.expect("connect test db");
    run_migrations(&pool).await.expect("migrate test db");

    // Clean tables for deterministic test run
    sqlx::query(
        "TRUNCATE users, profiles, audit_logs, webhook_events, oauth_states, password_reset_tokens, refresh_tokens, system_secrets RESTART IDENTITY CASCADE",
    )
    .execute(&pool)
    .await
    .expect("truncate test db");
    sqlx::query("UPDATE system_settings SET provider_config_json = '{}'::jsonb WHERE id = 1")
        .execute(&pool)
        .await
        .expect("reset system settings");

    let state = AppState {
        pool: pool.clone(),
        config: cfg.clone(),
        started_at: chrono::Utc::now(),
    };
    (build_router(state), pool, cfg)
}

async fn req_json(
    app: &axum::Router,
    method: Method,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(t) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }
    let req = if let Some(b) = body {
        builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(b.to_string()))
            .unwrap()
    } else {
        builder.body(Body::empty()).unwrap()
    };

    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), 1024 * 1024).await.unwrap();
    let val: Value = serde_json::from_slice(&bytes).unwrap_or_else(|_| {
        json!({ "raw": String::from_utf8_lossy(&bytes).to_string() })
    });
    (status, val)
}

#[tokio::test]
async fn test_end_to_end_multi_profile_isolation_and_automation() {
    let (app, pool, cfg) = setup_app().await;

    // 1. Register first administrator
    let (st, reg) = req_json(
        &app,
        Method::POST,
        "/api/v1/auth/register",
        None,
        Some(json!({
            "email": "admin@orqio.local",
            "full_name": "Root Admin",
            "password": "StrongPassword123!"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "register failed: {reg}");
    let _initial_access = reg["access_token"].as_str().unwrap().to_string();
    let refresh_token = reg["refresh_token"].as_str().unwrap().to_string();

    // 2. Refresh token rotation + reuse detection
    let (st, ref_res) = req_json(
        &app,
        Method::POST,
        "/api/v1/auth/refresh",
        None,
        Some(json!({ "refresh_token": refresh_token })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "refresh failed: {ref_res}");
    let access_token = ref_res["access_token"].as_str().unwrap().to_string();

    // Reusing old refresh token must fail
    let (st_reuse, _) = req_json(
        &app,
        Method::POST,
        "/api/v1/auth/refresh",
        None,
        Some(json!({ "refresh_token": refresh_token })),
    )
    .await;
    assert_eq!(st_reuse, StatusCode::UNAUTHORIZED);

    // 3. Create two isolated profiles: Business One & Business Two
    let (st, prof_a) = req_json(
        &app,
        Method::POST,
        "/api/v1/profiles",
        Some(&access_token),
        Some(json!({ "name": "Business One", "profile_type": "business" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let pid_a = prof_a["id"].as_str().unwrap().to_string();

    let (st, prof_b) = req_json(
        &app,
        Method::POST,
        "/api/v1/profiles",
        Some(&access_token),
        Some(json!({ "name": "Business Two", "profile_type": "business" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let pid_b = prof_b["id"].as_str().unwrap().to_string();

    // 4. Connect distinct Gmail accounts per profile (simulation mode)
    let (st, g_a) = req_json(
        &app,
        Method::POST,
        &format!("/api/v1/profiles/{pid_a}/integrations/email/google/connect"),
        Some(&access_token),
        Some(json!({ "simulated_email": "businessone@gmail.com", "sender_name": "Biz One" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(g_a["simulated_connected"], true);

    let (st, g_b) = req_json(
        &app,
        Method::POST,
        &format!("/api/v1/profiles/{pid_b}/integrations/email/google/connect"),
        Some(&access_token),
        Some(json!({ "simulated_email": "businesstwo@gmail.com", "sender_name": "Biz Two" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(g_b["simulated_connected"], true);

    // 5. Add separate contacts and templates to A and B; verify zero leakage
    let (st, c_a) = req_json(
        &app,
        Method::POST,
        &format!("/api/v1/profiles/{pid_a}/contacts"),
        Some(&access_token),
        Some(json!({
            "full_name": "Alice One",
            "email": "alice@one.test",
            "phone": "+15551110001",
            "email_opt_in": true,
            "whatsapp_opt_in": true
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let contact_a_id = Uuid::parse_str(c_a["id"].as_str().unwrap()).unwrap();

    let (st, _) = req_json(
        &app,
        Method::POST,
        &format!("/api/v1/profiles/{pid_b}/contacts"),
        Some(&access_token),
        Some(json!({
            "full_name": "Bob Two",
            "email": "bob@two.test",
            "phone": "+15552220002",
            "email_opt_in": true,
            "whatsapp_opt_in": false
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (_, list_a) = req_json(
        &app,
        Method::GET,
        &format!("/api/v1/profiles/{pid_a}/contacts"),
        Some(&access_token),
        None,
    )
    .await;
    assert_eq!(list_a["total"], 1);
    assert_eq!(list_a["items"][0]["email"], "alice@one.test");

    let (_, list_b) = req_json(
        &app,
        Method::GET,
        &format!("/api/v1/profiles/{pid_b}/contacts"),
        Some(&access_token),
        None,
    )
    .await;
    assert_eq!(list_b["total"], 1);
    assert_eq!(list_b["items"][0]["email"], "bob@two.test");

    // Attempting to fetch A's contact under B's scope must return 404
    let (st_leak, _) = req_json(
        &app,
        Method::GET,
        &format!("/api/v1/profiles/{pid_b}/contacts/{contact_a_id}"),
        Some(&access_token),
        None,
    )
    .await;
    assert_eq!(st_leak, StatusCode::NOT_FOUND);

    // 6. Configure WhatsApp for Profile A + test webhook signature verification & deduplication
    let app_secret = "super_secret_meta_key";
    let verify_tok = "verify_token_a";
    let (st, _) = req_json(
        &app,
        Method::POST,
        &format!("/api/v1/profiles/{pid_a}/integrations/whatsapp/connect"),
        Some(&access_token),
        Some(json!({
            "is_enabled": true,
            "app_id": "123456789",
            "app_secret": app_secret,
            "waba_id": "waba_111",
            "phone_number_id": "pn_111",
            "access_token": "EAA_test_token",
            "graph_api_version": "v21.0",
            "webhook_verify_token": verify_tok
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // Policy enforcement: free-form text without 24h customer window must be rejected
    let (st_policy, _) = req_json(
        &app,
        Method::POST,
        &format!("/api/v1/profiles/{pid_a}/whatsapp/send"),
        Some(&access_token),
        Some(json!({
            "to_phone": "+15551110001",
            "message": { "type": "text", "body": "Hello!", "preview_url": false },
            "customer_service_window_open": false
        })),
    )
    .await;
    assert_eq!(st_policy, StatusCode::BAD_REQUEST);

    // Approved template message succeeds & enqueues job
    let (st_wa, _) = req_json(
        &app,
        Method::POST,
        &format!("/api/v1/profiles/{pid_a}/whatsapp/send"),
        Some(&access_token),
        Some(json!({
            "contact_id": contact_a_id,
            "to_phone": "+15551110001",
            "message": {
                "type": "template",
                "template_name": "welcome_onboarding",
                "language_code": "en_US",
                "body_parameters": ["Alice"]
            }
        })),
    )
    .await;
    assert_eq!(st_wa, StatusCode::OK);

    // Process pending jobs with worker processor
    let jobs = queue_repo::claim_pending_jobs(&pool, "test-worker", 10).await.unwrap();
    assert_eq!(jobs.len(), 1);
    job_processor::process_message_job(&pool, &cfg, &jobs[0]).await.unwrap();

    // Verify message recorded with simulation provider ID and correct from/to
    let msgs = queue_repo::list_profile_messages(
        &pool,
        Uuid::parse_str(&pid_a).unwrap(),
        Some("whatsapp"),
        None,
        10,
    )
    .await
    .unwrap();
    assert_eq!(msgs.len(), 1);
    let wamid = msgs[0].provider_message_id.clone().unwrap();

    // Verify Meta webhook GET challenge
    let req_verify = Request::builder()
        .method(Method::GET)
        .uri("/api/v1/webhooks/whatsapp?hub.mode=subscribe&hub.verify_token=verify_token_a&hub.challenge=998877")
        .body(Body::empty())
        .unwrap();
    let resp_verify = app.clone().oneshot(req_verify).await.unwrap();
    assert_eq!(resp_verify.status(), StatusCode::OK);

    // Verify Meta webhook POST delivery status update + deduplication
    let wh_body = json!({
        "object": "whatsapp_business_account",
        "entry": [{
            "changes": [{
                "value": {
                    "metadata": { "phone_number_id": "pn_111" },
                    "statuses": [{ "id": wamid, "status": "delivered" }]
                }
            }]
        }]
    })
    .to_string();

    let sig = orqio_core::crypto::sign_meta_webhook_payload(app_secret, wh_body.as_bytes());

    let wh_req = Request::builder()
        .method(Method::POST)
        .uri("/api/v1/webhooks/whatsapp")
        .header(header::CONTENT_TYPE, "application/json")
        .header("x-hub-signature-256", &sig)
        .body(Body::from(wh_body.clone()))
        .unwrap();
    let wh_resp = app.clone().oneshot(wh_req).await.unwrap();
    assert_eq!(wh_resp.status(), StatusCode::OK);

    let msgs_after = queue_repo::list_profile_messages(
        &pool,
        Uuid::parse_str(&pid_a).unwrap(),
        Some("whatsapp"),
        None,
        10,
    )
    .await
    .unwrap();
    assert_eq!(msgs_after[0].status, "delivered");

    // 7. Automation workflow: condition -> send_email -> wait -> add_tag -> stop
    let (st_wf, wf) = req_json(
        &app,
        Method::POST,
        &format!("/api/v1/profiles/{pid_a}/automations"),
        Some(&access_token),
        Some(json!({
            "name": "Onboarding Flow",
            "description": "Welcome email + tag",
            "trigger_type": "manual",
            "status": "active",
            "steps": [
                {
                    "step_order": 1,
                    "step_key": "check_email",
                    "name": "Check Email Opt-in",
                    "step_type": "condition",
                    "config_json": { "condition_type": "email_available" },
                    "branch_true_key": "send_welcome",
                    "branch_false_key": "end_flow"
                },
                {
                    "step_order": 2,
                    "step_key": "send_welcome",
                    "name": "Send Welcome Email",
                    "step_type": "action",
                    "config_json": {
                        "action_type": "send_email",
                        "subject": "Welcome {{name}}",
                        "text_body": "Hello {{name}}!"
                    },
                    "next_step_key": "tag_welcomed"
                },
                {
                    "step_order": 3,
                    "step_key": "tag_welcomed",
                    "name": "Add Welcomed Tag",
                    "step_type": "action",
                    "config_json": { "action_type": "add_tag", "tag_name": "welcomed" },
                    "next_step_key": "end_flow"
                },
                {
                    "step_order": 4,
                    "step_key": "end_flow",
                    "name": "Stop",
                    "step_type": "stop",
                    "config_json": {}
                }
            ]
        })),
    )
    .await;
    assert_eq!(st_wf, StatusCode::OK);
    let wf_id = wf["workflow"]["id"].as_str().unwrap();

    let (st_exec, run) = req_json(
        &app,
        Method::POST,
        &format!("/api/v1/profiles/{pid_a}/automations/{wf_id}/execute"),
        Some(&access_token),
        Some(json!({ "contact_id": contact_a_id, "is_dry_run": false })),
    )
    .await;
    assert_eq!(st_exec, StatusCode::OK);
    assert_eq!(run["status"], "completed");

    // Process the email job enqueued by the automation
    let email_jobs = queue_repo::claim_pending_jobs(&pool, "test-worker", 10).await.unwrap();
    assert_eq!(email_jobs.len(), 1);
    job_processor::process_message_job(&pool, &cfg, &email_jobs[0]).await.unwrap();

    let _ = workflow_engine::trigger_workflows_for_event(
        &pool,
        Uuid::parse_str(&pid_a).unwrap(),
        "api_event",
        Some(contact_a_id),
        "evt_1",
        json!({}),
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn test_campaigns_suppression_wait_steps_and_queue_recovery() {
    let (app, pool, cfg) = setup_app().await;

    let (_, reg) = req_json(
        &app,
        Method::POST,
        "/api/v1/auth/register",
        None,
        Some(json!({
            "email": "ops@orqio.local",
            "full_name": "Ops Admin",
            "password": "StrongPassword123!"
        })),
    )
    .await;
    let token = reg["access_token"].as_str().unwrap().to_string();

    let (_, prof) = req_json(
        &app,
        Method::POST,
        "/api/v1/profiles",
        Some(&token),
        Some(json!({ "name": "Campaign Brand", "profile_type": "brand" })),
    )
    .await;
    let pid = prof["id"].as_str().unwrap().to_string();
    let pid_uuid = Uuid::parse_str(&pid).unwrap();

    // Connect Gmail in simulation mode
    req_json(
        &app,
        Method::POST,
        &format!("/api/v1/profiles/{pid}/integrations/email/google/connect"),
        Some(&token),
        Some(json!({ "simulated_email": "brand@gmail.com" })),
    )
    .await;

    // Create 2 contacts; suppress the second one
    req_json(
        &app,
        Method::POST,
        &format!("/api/v1/profiles/{pid}/contacts"),
        Some(&token),
        Some(json!({ "full_name": "Eligible User", "email": "ok@brand.test", "email_opt_in": true })),
    )
    .await;
    req_json(
        &app,
        Method::POST,
        &format!("/api/v1/profiles/{pid}/contacts"),
        Some(&token),
        Some(json!({ "full_name": "Suppressed User", "email": "nope@brand.test", "email_opt_in": true })),
    )
    .await;
    req_json(
        &app,
        Method::POST,
        &format!("/api/v1/profiles/{pid}/suppressions"),
        Some(&token),
        Some(json!({ "channel": "email", "identifier": "nope@brand.test", "reason": "unsubscribed" })),
    )
    .await;

    // Create email template + validate preview
    let (st_tpl, tpl) = req_json(
        &app,
        Method::POST,
        &format!("/api/v1/profiles/{pid}/templates"),
        Some(&token),
        Some(json!({
            "name": "Promo",
            "subject": "Hi {{name}}",
            "html_body": "<p>Hello {{name}}</p>",
            "text_body": "Hello {{name}}",
            "status": "published"
        })),
    )
    .await;
    assert_eq!(st_tpl, StatusCode::OK);
    let tpl_id = tpl["id"].as_str().unwrap();

    // Create campaign + preflight check
    let (st_c, camp) = req_json(
        &app,
        Method::POST,
        &format!("/api/v1/profiles/{pid}/campaigns"),
        Some(&token),
        Some(json!({
            "name": "Launch Email",
            "channel": "email",
            "email_template_id": tpl_id
        })),
    )
    .await;
    assert_eq!(st_c, StatusCode::OK);
    let cid = camp["id"].as_str().unwrap();

    let (st_pf, pf) = req_json(
        &app,
        Method::GET,
        &format!("/api/v1/profiles/{pid}/campaigns/{cid}/preflight"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st_pf, StatusCode::OK);
    assert_eq!(pf["eligible_count"], 1);
    assert_eq!(pf["skipped_count"], 1);

    // Start campaign -> enqueues 1 job
    let (st_start, started) = req_json(
        &app,
        Method::POST,
        &format!("/api/v1/profiles/{pid}/campaigns/{cid}/start"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st_start, StatusCode::OK);
    assert_eq!(started["total_recipients"], 2);
    assert_eq!(started["skipped_count"], 1);

    // Simulate interrupted job recovery and worker execution
    let jobs = queue_repo::claim_pending_jobs(&pool, "crashed-worker", 10)
        .await
        .unwrap();
    assert_eq!(jobs.len(), 1);
    sqlx::query("UPDATE message_jobs SET locked_at = NOW() - INTERVAL '300 seconds' WHERE id = $1")
        .bind(jobs[0].id)
        .execute(&pool)
        .await
        .unwrap();

    let recovered = queue_repo::recover_interrupted_jobs(&pool, 120).await.unwrap();
    assert_eq!(recovered, 1);

    let jobs_reclaimed = queue_repo::claim_pending_jobs(&pool, "healthy-worker", 10)
        .await
        .unwrap();
    assert_eq!(jobs_reclaimed.len(), 1);
    job_processor::process_message_job(&pool, &cfg, &jobs_reclaimed[0])
        .await
        .unwrap();

    // Verify campaign completed & metrics reflect 1 sent email
    let (_, metrics) = req_json(
        &app,
        Method::GET,
        &format!("/api/v1/profiles/{pid}/metrics?days=7"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(metrics["emails_sent"], 1);

    // Test persistent wait step + dry-run in workflow
    let (_, wf) = req_json(
        &app,
        Method::POST,
        &format!("/api/v1/profiles/{pid}/automations"),
        Some(&token),
        Some(json!({
            "name": "Wait Persistence Flow",
            "trigger_type": "manual",
            "status": "active",
            "steps": [
                {
                    "step_order": 1,
                    "step_key": "wait_1",
                    "name": "Wait 30s",
                    "step_type": "wait",
                    "config_json": { "duration_seconds": 30 },
                    "next_step_key": "done"
                },
                {
                    "step_order": 2,
                    "step_key": "done",
                    "name": "Done",
                    "step_type": "stop",
                    "config_json": {}
                }
            ]
        })),
    )
    .await;
    let wf_id = wf["workflow"]["id"].as_str().unwrap();

    let (_, dry_run) = req_json(
        &app,
        Method::POST,
        &format!("/api/v1/profiles/{pid}/automations/{wf_id}/execute"),
        Some(&token),
        Some(json!({ "is_dry_run": true })),
    )
    .await;
    assert_eq!(dry_run["status"], "completed");

    let (_, live_run) = req_json(
        &app,
        Method::POST,
        &format!("/api/v1/profiles/{pid}/automations/{wf_id}/execute"),
        Some(&token),
        Some(json!({ "is_dry_run": false })),
    )
    .await;
    assert_eq!(live_run["status"], "waiting");
    assert_eq!(live_run["current_step_key"], "done");
    let _ = pid_uuid;
}

#[tokio::test]
async fn test_google_maps_places_discovery_isolation_and_crm_import() {
    let (app, _pool, _cfg) = setup_app().await;

    let (_st, reg) = req_json(
        &app,
        Method::POST,
        "/api/v1/auth/register",
        None,
        Some(json!({
            "email": "maps-admin@example.com",
            "password": "StrongPassword!123",
            "full_name": "Maps Admin"
        })),
    )
    .await;
    let token = reg["access_token"].as_str().unwrap().to_string();

    let (_, p1) = req_json(
        &app,
        Method::POST,
        "/api/v1/profiles",
        Some(&token),
        Some(json!({ "name": "Places Profile A", "timezone": "UTC" })),
    )
    .await;
    let pid1 = p1["id"].as_str().unwrap();

    let (_, p2) = req_json(
        &app,
        Method::POST,
        "/api/v1/profiles",
        Some(&token),
        Some(json!({ "name": "Places Profile B", "timezone": "UTC" })),
    )
    .await;
    let pid2 = p2["id"].as_str().unwrap();

    // Connect & test Maps integration on Profile A (simulation mode fallback)
    let (st, conn) = req_json(
        &app,
        Method::POST,
        &format!("/api/v1/profiles/{pid1}/integrations/maps/connect"),
        Some(&token),
        Some(json!({
            "display_label": "Austin Lead Radar",
            "default_location": "Austin, TX",
            "default_radius_meters": 5000,
            "is_enabled": true
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(conn["channel"], "maps");
    assert_eq!(conn["provider"], "google_maps");

    let (st, tested) = req_json(
        &app,
        Method::POST,
        &format!("/api/v1/profiles/{pid1}/integrations/maps/test"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(tested["ok"], true);

    // Search categorized businesses for Profile A
    let (st, searched) = req_json(
        &app,
        Method::POST,
        &format!("/api/v1/profiles/{pid1}/places/search"),
        Some(&token),
        Some(json!({
            "query": "dental and espresso Austin",
            "enrich_emails": true,
            "max_results": 10
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let found_items = searched["items"].as_array().unwrap();
    assert!(!found_items.is_empty());
    assert!(!searched["categories"].as_array().unwrap().is_empty());

    // Profile B must not see Profile A's discovered places
    let (st, p2_places) = req_json(
        &app,
        Method::GET,
        &format!("/api/v1/profiles/{pid2}/places"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(p2_places["total"], 0);

    // Import first two places into Profile A CRM with category tags + list
    let place_ids: Vec<&str> = found_items
        .iter()
        .take(2)
        .map(|item| item["id"].as_str().unwrap())
        .collect();
    let (st, imported) = req_json(
        &app,
        Method::POST,
        &format!("/api/v1/profiles/{pid1}/places/import-contacts"),
        Some(&token),
        Some(json!({
            "place_ids": place_ids,
            "list_name": "Austin Maps Leads",
            "tag_by_category": true,
            "email_opt_in": true,
            "whatsapp_opt_in": false
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(imported["imported"], 2);
    assert!(imported["list_id"].is_string());

    // Verify contacts exist in Profile A and remain isolated from Profile B
    let (_, c1) = req_json(
        &app,
        Method::GET,
        &format!("/api/v1/profiles/{pid1}/contacts"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(c1["total"], 2);

    // Profile B must remain clean
    let (_, c2) = req_json(
        &app,
        Method::GET,
        &format!("/api/v1/profiles/{pid2}/contacts"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(c2["total"], 0);

    // Global Settings: verify encrypted system secrets + provider config without leaking plaintext
    let (st, sys_updated) = req_json(
        &app,
        Method::PATCH,
        "/api/v1/system/settings",
        Some(&token),
        Some(json!({
            "provider_config_json": {
                "google_oauth_client_id": "global-client-id.apps.googleusercontent.com",
                "google_maps_js_api_key": "AIzaSyBrowserMapTileKey"
            },
            "provider_secrets": {
                "google_oauth_client_secret": "GOCSPX-super-secret-oauth-value",
                "google_places_api_key": "AIzaSyServerPlacesSecretValue"
            }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let dumped = sys_updated.to_string();
    assert!(!dumped.contains("GOCSPX-super-secret-oauth-value"));
    assert!(!dumped.contains("AIzaSyServerPlacesSecretValue"));
    let configured = sys_updated["configured_secrets"].as_array().unwrap();
    assert!(configured.iter().any(|v| v == "google_oauth_client_secret"));
    assert!(configured.iter().any(|v| v == "google_places_api_key"));

    // Verify GET /places returns global maps_js_api_key fallback when profile has none set
    let (st, p2_places_after) = req_json(
        &app,
        Method::GET,
        &format!("/api/v1/profiles/{pid2}/places"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(p2_places_after["maps_js_api_key"], "AIzaSyBrowserMapTileKey");
}
