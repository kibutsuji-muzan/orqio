# Orqio Database Schema

Migrations live in `backend/migrations/` and run automatically on `orqio-api` and `orqio-worker` startup.

## Core Entities

- **Auth & RBAC**: `users`, `roles`, `permissions`, `role_permissions`, `refresh_tokens`, `password_reset_tokens`, `oauth_states`
- **Multi-Profile Workspace**: `profiles`, `profile_memberships`, `profile_settings`
- **Provider Integrations**: `integrations`, `encrypted_credentials` (AES-256-GCM ciphertext + 96-bit nonce)
- **Mini CRM**: `contacts` (with partial unique indexes on `(profile_id, email_normalized)` and `(profile_id, phone_normalized)`), `contact_custom_fields`, `contact_lists`, `contact_list_members`, `contact_tags`, `contact_tag_assignments`, `consent_records`, `suppression_entries`, `discovered_places` (categorized Google Places results with `UNIQUE (profile_id, google_place_id)`)
- **Templates**: `email_templates`, `whatsapp_templates`
- **Campaigns**: `campaigns`, `campaign_recipients`
- **Automation Engine**: `automation_workflows`, `automation_steps`, `automation_runs` (persistent `current_step_key`, `context_json`, `next_resume_at`), `automation_execution_steps`
- **Queue & Telemetry**: `message_jobs` (`idempotency_key` unique, `FOR UPDATE SKIP LOCKED` polling index), `messages`, `message_events`, `webhook_events` (unique `(provider, external_event_id)`), `audit_logs`, `system_settings` (with `provider_config_json`), `system_secrets` (AES-256-GCM encrypted global provider API keys & OAuth secrets), `worker_heartbeats`

## Row-Level Security (RLS)

All 23 profile-owned tables enable PostgreSQL RLS with `p_rls_<table>` checking `orqio_rls_bypass() OR profile_id = orqio_current_profile_id()`. Repositories open transactions with `begin_profile_tx(&pool, profile_id)` to bind `app.current_profile_id`.
