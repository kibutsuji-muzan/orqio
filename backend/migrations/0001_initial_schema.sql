-- Orqio Initial Schema
-- Multi-Profile Communication Automation OS

CREATE EXTENSION IF NOT EXISTS "pgcrypto";

-- Helper trigger for updated_at
CREATE OR REPLACE FUNCTION set_updated_at()
RETURNS TRIGGER AS $$
BEGIN
    NEW.updated_at = NOW();
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

-- Helper functions for Row-Level Security (RLS)
CREATE OR REPLACE FUNCTION orqio_current_profile_id()
RETURNS UUID AS $$
BEGIN
    RETURN NULLIF(current_setting('app.current_profile_id', true), '')::UUID;
EXCEPTION WHEN OTHERS THEN
    RETURN NULL;
END;
$$ LANGUAGE plpgsql STABLE;

CREATE OR REPLACE FUNCTION orqio_rls_bypass()
RETURNS BOOLEAN AS $$
BEGIN
    RETURN COALESCE(current_setting('app.bypass_rls', true), 'false') = 'true';
END;
$$ LANGUAGE plpgsql STABLE;

-- ============================================================================
-- 1. USERS, ROLES, PERMISSIONS & AUTHENTICATION
-- ============================================================================

CREATE TABLE roles (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name TEXT NOT NULL UNIQUE,
    description TEXT NOT NULL DEFAULT '',
    is_system BOOLEAN NOT NULL DEFAULT false,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE permissions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    code TEXT NOT NULL UNIQUE,
    description TEXT NOT NULL DEFAULT ''
);

CREATE TABLE role_permissions (
    role_id UUID NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
    permission_id UUID NOT NULL REFERENCES permissions(id) ON DELETE CASCADE,
    PRIMARY KEY (role_id, permission_id)
);

CREATE TABLE users (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    email TEXT NOT NULL UNIQUE,
    full_name TEXT NOT NULL,
    password_hash TEXT NOT NULL,
    global_role TEXT NOT NULL DEFAULT 'member' CHECK (global_role IN ('super_admin', 'admin', 'member')),
    is_active BOOLEAN NOT NULL DEFAULT true,
    last_login_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TRIGGER trg_users_updated_at BEFORE UPDATE ON users FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE refresh_tokens (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash TEXT NOT NULL UNIQUE,
    family_id UUID NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL,
    revoked_at TIMESTAMPTZ,
    replaced_by_token_id UUID REFERENCES refresh_tokens(id) ON DELETE SET NULL,
    user_agent TEXT,
    ip_address TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_refresh_tokens_user ON refresh_tokens(user_id);
CREATE INDEX idx_refresh_tokens_family ON refresh_tokens(family_id);

CREATE TABLE password_reset_tokens (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash TEXT NOT NULL UNIQUE,
    expires_at TIMESTAMPTZ NOT NULL,
    used_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE oauth_states (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    state_token TEXT NOT NULL UNIQUE,
    profile_id UUID NOT NULL,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    provider TEXT NOT NULL,
    redirect_after TEXT,
    expires_at TIMESTAMPTZ NOT NULL,
    consumed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- ============================================================================
-- 2. PROFILES & MULTI-TENANT ISOLATION
-- ============================================================================

CREATE TABLE profiles (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name TEXT NOT NULL,
    slug TEXT NOT NULL UNIQUE,
    description TEXT NOT NULL DEFAULT '',
    profile_type TEXT NOT NULL DEFAULT 'business' CHECK (profile_type IN ('business', 'brand', 'client', 'department', 'project', 'account')),
    logo_url TEXT,
    timezone TEXT NOT NULL DEFAULT 'UTC',
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'inactive', 'archived')),
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TRIGGER trg_profiles_updated_at BEFORE UPDATE ON profiles FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE profile_memberships (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    profile_id UUID NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role_id UUID REFERENCES roles(id) ON DELETE SET NULL,
    role_name TEXT NOT NULL DEFAULT 'operator' CHECK (role_name IN ('owner', 'admin', 'operator', 'viewer')),
    permissions_json JSONB NOT NULL DEFAULT '[]'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (profile_id, user_id)
);

CREATE TRIGGER trg_profile_memberships_updated_at BEFORE UPDATE ON profile_memberships FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE profile_settings (
    profile_id UUID PRIMARY KEY REFERENCES profiles(id) ON DELETE CASCADE,
    default_channel TEXT NOT NULL DEFAULT 'email' CHECK (default_channel IN ('email', 'whatsapp')),
    default_email_provider TEXT NOT NULL DEFAULT 'gmail' CHECK (default_email_provider IN ('gmail', 'smtp')),
    daily_email_limit INTEGER NOT NULL DEFAULT 500,
    daily_whatsapp_limit INTEGER NOT NULL DEFAULT 500,
    max_concurrent_jobs INTEGER NOT NULL DEFAULT 4,
    notification_preferences_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    automation_preferences_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TRIGGER trg_profile_settings_updated_at BEFORE UPDATE ON profile_settings FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ============================================================================
-- 3. INTEGRATIONS & ENCRYPTED CREDENTIALS
-- ============================================================================

CREATE TABLE integrations (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    profile_id UUID NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    channel TEXT NOT NULL CHECK (channel IN ('email', 'whatsapp')),
    provider TEXT NOT NULL CHECK (provider IN ('gmail', 'smtp', 'meta_whatsapp')),
    is_enabled BOOLEAN NOT NULL DEFAULT false,
    connection_status TEXT NOT NULL DEFAULT 'disconnected' CHECK (connection_status IN ('disconnected', 'connected', 'error', 'expired', 'pending')),
    display_label TEXT,
    account_identifier TEXT,
    config_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    last_tested_at TIMESTAMPTZ,
    last_success_at TIMESTAMPTZ,
    last_webhook_at TIMESTAMPTZ,
    last_error TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (profile_id, channel, provider)
);

CREATE INDEX idx_integrations_profile ON integrations(profile_id);
CREATE TRIGGER trg_integrations_updated_at BEFORE UPDATE ON integrations FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE encrypted_credentials (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    profile_id UUID NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    integration_id UUID NOT NULL REFERENCES integrations(id) ON DELETE CASCADE,
    credential_key TEXT NOT NULL,
    ciphertext BYTEA NOT NULL,
    nonce BYTEA NOT NULL,
    key_version INTEGER NOT NULL DEFAULT 1,
    expires_at TIMESTAMPTZ,
    rotated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (integration_id, credential_key)
);

CREATE INDEX idx_encrypted_credentials_profile ON encrypted_credentials(profile_id);
CREATE TRIGGER trg_encrypted_credentials_updated_at BEFORE UPDATE ON encrypted_credentials FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ============================================================================
-- 4. CONTACTS / MINI CRM
-- ============================================================================

CREATE TABLE contacts (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    profile_id UUID NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    full_name TEXT NOT NULL,
    email TEXT,
    email_normalized TEXT,
    phone TEXT,
    phone_normalized TEXT,
    company TEXT,
    address TEXT,
    notes TEXT,
    source TEXT NOT NULL DEFAULT 'manual',
    custom_fields_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    email_opt_in BOOLEAN NOT NULL DEFAULT true,
    whatsapp_opt_in BOOLEAN NOT NULL DEFAULT false,
    last_contacted_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_contacts_profile ON contacts(profile_id);
CREATE INDEX idx_contacts_profile_created ON contacts(profile_id, created_at DESC);
CREATE UNIQUE INDEX uniq_contacts_profile_email ON contacts(profile_id, email_normalized) WHERE email_normalized IS NOT NULL AND email_normalized <> '';
CREATE UNIQUE INDEX uniq_contacts_profile_phone ON contacts(profile_id, phone_normalized) WHERE phone_normalized IS NOT NULL AND phone_normalized <> '';
CREATE TRIGGER trg_contacts_updated_at BEFORE UPDATE ON contacts FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE contact_custom_fields (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    profile_id UUID NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    field_key TEXT NOT NULL,
    label TEXT NOT NULL,
    field_type TEXT NOT NULL DEFAULT 'text' CHECK (field_type IN ('text', 'number', 'boolean', 'date', 'select')),
    options_json JSONB NOT NULL DEFAULT '[]'::jsonb,
    is_required BOOLEAN NOT NULL DEFAULT false,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (profile_id, field_key)
);

CREATE TABLE contact_lists (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    profile_id UUID NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    is_dynamic BOOLEAN NOT NULL DEFAULT false,
    filter_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (profile_id, name)
);

CREATE TRIGGER trg_contact_lists_updated_at BEFORE UPDATE ON contact_lists FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE contact_list_members (
    list_id UUID NOT NULL REFERENCES contact_lists(id) ON DELETE CASCADE,
    contact_id UUID NOT NULL REFERENCES contacts(id) ON DELETE CASCADE,
    profile_id UUID NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    added_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (list_id, contact_id)
);

CREATE INDEX idx_contact_list_members_profile ON contact_list_members(profile_id, contact_id);

CREATE TABLE contact_tags (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    profile_id UUID NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    color TEXT NOT NULL DEFAULT '#3b82f6',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (profile_id, name)
);

CREATE TABLE contact_tag_assignments (
    tag_id UUID NOT NULL REFERENCES contact_tags(id) ON DELETE CASCADE,
    contact_id UUID NOT NULL REFERENCES contacts(id) ON DELETE CASCADE,
    profile_id UUID NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    assigned_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (tag_id, contact_id)
);

CREATE TABLE consent_records (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    profile_id UUID NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    contact_id UUID NOT NULL REFERENCES contacts(id) ON DELETE CASCADE,
    channel TEXT NOT NULL CHECK (channel IN ('email', 'whatsapp')),
    status TEXT NOT NULL CHECK (status IN ('opted_in', 'opted_out', 'pending')),
    source TEXT NOT NULL DEFAULT 'manual',
    metadata_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    recorded_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_consent_records_contact ON consent_records(profile_id, contact_id, recorded_at DESC);

CREATE TABLE suppression_entries (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    profile_id UUID NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    channel TEXT NOT NULL CHECK (channel IN ('email', 'whatsapp')),
    identifier_normalized TEXT NOT NULL,
    reason TEXT NOT NULL DEFAULT 'unsubscribed',
    source TEXT NOT NULL DEFAULT 'manual',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (profile_id, channel, identifier_normalized)
);

-- ============================================================================
-- 5. TEMPLATES (EMAIL & WHATSAPP)
-- ============================================================================

CREATE TABLE email_templates (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    profile_id UUID NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    subject TEXT NOT NULL,
    html_body TEXT NOT NULL DEFAULT '',
    text_body TEXT NOT NULL DEFAULT '',
    variables_json JSONB NOT NULL DEFAULT '[]'::jsonb,
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'published')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (profile_id, name)
);

CREATE TRIGGER trg_email_templates_updated_at BEFORE UPDATE ON email_templates FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE whatsapp_templates (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    profile_id UUID NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    language TEXT NOT NULL DEFAULT 'en_US',
    category TEXT NOT NULL DEFAULT 'UTILITY',
    status TEXT NOT NULL DEFAULT 'APPROVED',
    components_json JSONB NOT NULL DEFAULT '[]'::jsonb,
    meta_template_id TEXT,
    last_synced_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (profile_id, name, language)
);

CREATE TRIGGER trg_whatsapp_templates_updated_at BEFORE UPDATE ON whatsapp_templates FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ============================================================================
-- 6. CAMPAIGNS
-- ============================================================================

CREATE TABLE campaigns (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    profile_id UUID NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    channel TEXT NOT NULL CHECK (channel IN ('email', 'whatsapp')),
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'scheduled', 'running', 'paused', 'completed', 'cancelled', 'failed')),
    list_id UUID REFERENCES contact_lists(id) ON DELETE SET NULL,
    tag_id UUID REFERENCES contact_tags(id) ON DELETE SET NULL,
    email_template_id UUID REFERENCES email_templates(id) ON DELETE SET NULL,
    whatsapp_template_id UUID REFERENCES whatsapp_templates(id) ON DELETE SET NULL,
    subject_override TEXT,
    html_body_override TEXT,
    text_body_override TEXT,
    variables_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    scheduled_at TIMESTAMPTZ,
    started_at TIMESTAMPTZ,
    completed_at TIMESTAMPTZ,
    total_recipients INTEGER NOT NULL DEFAULT 0,
    sent_count INTEGER NOT NULL DEFAULT 0,
    delivered_count INTEGER NOT NULL DEFAULT 0,
    read_count INTEGER NOT NULL DEFAULT 0,
    failed_count INTEGER NOT NULL DEFAULT 0,
    skipped_count INTEGER NOT NULL DEFAULT 0,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_campaigns_profile ON campaigns(profile_id, created_at DESC);
CREATE INDEX idx_campaigns_scheduled ON campaigns(status, scheduled_at) WHERE status = 'scheduled';
CREATE TRIGGER trg_campaigns_updated_at BEFORE UPDATE ON campaigns FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE campaign_recipients (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    campaign_id UUID NOT NULL REFERENCES campaigns(id) ON DELETE CASCADE,
    profile_id UUID NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    contact_id UUID NOT NULL REFERENCES contacts(id) ON DELETE CASCADE,
    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'queued', 'sent', 'accepted', 'delivered', 'read', 'failed', 'skipped')),
    skip_reason TEXT,
    error_message TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (campaign_id, contact_id)
);

CREATE INDEX idx_campaign_recipients_campaign ON campaign_recipients(campaign_id, status);
CREATE TRIGGER trg_campaign_recipients_updated_at BEFORE UPDATE ON campaign_recipients FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ============================================================================
-- 7. AUTOMATION WORKFLOW ENGINE
-- ============================================================================

CREATE TABLE automation_workflows (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    profile_id UUID NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    trigger_type TEXT NOT NULL CHECK (trigger_type IN (
        'manual', 'scheduled_once', 'scheduled_recurring',
        'contact_created', 'contact_added_to_list', 'contact_tagged',
        'incoming_whatsapp', 'incoming_webhook', 'api_event'
    )),
    trigger_config_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    status TEXT NOT NULL DEFAULT 'inactive' CHECK (status IN ('active', 'inactive', 'paused')),
    last_executed_at TIMESTAMPTZ,
    next_scheduled_at TIMESTAMPTZ,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_workflows_profile ON automation_workflows(profile_id);
CREATE INDEX idx_workflows_schedule ON automation_workflows(status, next_scheduled_at) WHERE status = 'active' AND next_scheduled_at IS NOT NULL;
CREATE TRIGGER trg_workflows_updated_at BEFORE UPDATE ON automation_workflows FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE automation_steps (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    workflow_id UUID NOT NULL REFERENCES automation_workflows(id) ON DELETE CASCADE,
    profile_id UUID NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    step_order INTEGER NOT NULL,
    step_key TEXT NOT NULL,
    name TEXT NOT NULL DEFAULT '',
    step_type TEXT NOT NULL CHECK (step_type IN ('condition', 'action', 'wait', 'branch', 'stop')),
    config_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    next_step_key TEXT,
    branch_true_key TEXT,
    branch_false_key TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (workflow_id, step_key)
);

CREATE INDEX idx_automation_steps_workflow ON automation_steps(workflow_id, step_order);

CREATE TABLE automation_runs (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    workflow_id UUID NOT NULL REFERENCES automation_workflows(id) ON DELETE CASCADE,
    profile_id UUID NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    contact_id UUID REFERENCES contacts(id) ON DELETE SET NULL,
    trigger_event_id TEXT,
    idempotency_key TEXT UNIQUE,
    status TEXT NOT NULL DEFAULT 'running' CHECK (status IN ('running', 'waiting', 'paused', 'completed', 'failed', 'cancelled')),
    current_step_key TEXT,
    context_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    is_dry_run BOOLEAN NOT NULL DEFAULT false,
    next_resume_at TIMESTAMPTZ,
    locked_at TIMESTAMPTZ,
    locked_by TEXT,
    error_message TEXT,
    started_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    completed_at TIMESTAMPTZ,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_automation_runs_profile ON automation_runs(profile_id, started_at DESC);
CREATE INDEX idx_automation_runs_resume ON automation_runs(status, next_resume_at) WHERE status IN ('running', 'waiting');
CREATE TRIGGER trg_automation_runs_updated_at BEFORE UPDATE ON automation_runs FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE automation_execution_steps (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    run_id UUID NOT NULL REFERENCES automation_runs(id) ON DELETE CASCADE,
    profile_id UUID NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    step_key TEXT NOT NULL,
    step_type TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('completed', 'failed', 'skipped', 'waiting')),
    input_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    output_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    error_message TEXT,
    executed_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_automation_exec_steps_run ON automation_execution_steps(run_id, executed_at ASC);

-- ============================================================================
-- 8. PERSISTENT MESSAGE QUEUE, MESSAGES & WEBHOOKS
-- ============================================================================

CREATE TABLE message_jobs (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    profile_id UUID NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    channel TEXT NOT NULL CHECK (channel IN ('email', 'whatsapp')),
    contact_id UUID REFERENCES contacts(id) ON DELETE SET NULL,
    campaign_id UUID REFERENCES campaigns(id) ON DELETE SET NULL,
    automation_run_id UUID REFERENCES automation_runs(id) ON DELETE SET NULL,
    payload_json JSONB NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'processing', 'completed', 'failed', 'dead_letter', 'cancelled')),
    idempotency_key TEXT NOT NULL UNIQUE,
    attempts INTEGER NOT NULL DEFAULT 0,
    max_attempts INTEGER NOT NULL DEFAULT 5,
    scheduled_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    next_retry_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    locked_at TIMESTAMPTZ,
    locked_by TEXT,
    completed_at TIMESTAMPTZ,
    last_error TEXT,
    is_permanent_error BOOLEAN NOT NULL DEFAULT false,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_message_jobs_poll ON message_jobs(status, next_retry_at, scheduled_at) WHERE status IN ('pending', 'failed');
CREATE INDEX idx_message_jobs_profile ON message_jobs(profile_id, status, created_at DESC);
CREATE TRIGGER trg_message_jobs_updated_at BEFORE UPDATE ON message_jobs FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE messages (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    profile_id UUID NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    contact_id UUID REFERENCES contacts(id) ON DELETE SET NULL,
    campaign_id UUID REFERENCES campaigns(id) ON DELETE SET NULL,
    automation_run_id UUID REFERENCES automation_runs(id) ON DELETE SET NULL,
    job_id UUID REFERENCES message_jobs(id) ON DELETE SET NULL,
    channel TEXT NOT NULL CHECK (channel IN ('email', 'whatsapp')),
    direction TEXT NOT NULL DEFAULT 'outbound' CHECK (direction IN ('outbound', 'inbound')),
    provider TEXT NOT NULL,
    provider_message_id TEXT,
    to_address TEXT NOT NULL,
    from_address TEXT,
    subject TEXT,
    body_preview TEXT,
    metadata_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    status TEXT NOT NULL DEFAULT 'queued' CHECK (status IN ('queued', 'sent', 'accepted', 'delivered', 'read', 'failed')),
    error_code TEXT,
    error_message TEXT,
    sent_at TIMESTAMPTZ,
    delivered_at TIMESTAMPTZ,
    read_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_messages_profile ON messages(profile_id, created_at DESC);
CREATE INDEX idx_messages_provider_id ON messages(provider_message_id) WHERE provider_message_id IS NOT NULL;
CREATE INDEX idx_messages_contact ON messages(profile_id, contact_id, created_at DESC);
CREATE TRIGGER trg_messages_updated_at BEFORE UPDATE ON messages FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE message_events (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    message_id UUID NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
    profile_id UUID NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    event_type TEXT NOT NULL,
    provider_status TEXT,
    raw_payload_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    occurred_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_message_events_msg ON message_events(message_id, occurred_at ASC);

CREATE TABLE webhook_events (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    profile_id UUID REFERENCES profiles(id) ON DELETE SET NULL,
    provider TEXT NOT NULL,
    external_event_id TEXT NOT NULL,
    event_type TEXT NOT NULL DEFAULT 'unknown',
    signature_valid BOOLEAN NOT NULL DEFAULT false,
    payload_json JSONB NOT NULL,
    status TEXT NOT NULL DEFAULT 'received' CHECK (status IN ('received', 'processed', 'duplicate', 'failed')),
    error_message TEXT,
    received_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    processed_at TIMESTAMPTZ,
    UNIQUE (provider, external_event_id)
);

CREATE INDEX idx_webhook_events_profile ON webhook_events(profile_id, received_at DESC);

-- ============================================================================
-- 9. AUDIT LOGS, SYSTEM SETTINGS & WORKER HEARTBEATS
-- ============================================================================

CREATE TABLE audit_logs (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    actor_user_id UUID REFERENCES users(id) ON DELETE SET NULL,
    profile_id UUID REFERENCES profiles(id) ON DELETE SET NULL,
    action TEXT NOT NULL,
    resource_type TEXT NOT NULL,
    resource_id TEXT,
    metadata_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    ip_address TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_audit_logs_created ON audit_logs(created_at DESC);
CREATE INDEX idx_audit_logs_profile ON audit_logs(profile_id, created_at DESC);

CREATE TABLE system_settings (
    id INTEGER PRIMARY KEY DEFAULT 1 CHECK (id = 1),
    app_name TEXT NOT NULL DEFAULT 'Orqio',
    branding_json JSONB NOT NULL DEFAULT '{"primary_color":"#0f172a","accent_color":"#10b981"}'::jsonb,
    public_url TEXT NOT NULL DEFAULT 'http://localhost:3000',
    default_timezone TEXT NOT NULL DEFAULT 'UTC',
    default_locale TEXT NOT NULL DEFAULT 'en-US',
    default_email_provider TEXT NOT NULL DEFAULT 'gmail',
    rate_limits_json JSONB NOT NULL DEFAULT '{"global_rps":50,"default_profile_daily_email":500,"default_profile_daily_whatsapp":500}'::jsonb,
    auth_settings_json JSONB NOT NULL DEFAULT '{"allow_registration":false,"session_ttl_minutes":15}'::jsonb,
    data_retention_days INTEGER NOT NULL DEFAULT 90,
    backup_settings_json JSONB NOT NULL DEFAULT '{"enabled":true,"schedule":"0 2 * * *","retention_days":14}'::jsonb,
    maintenance_mode BOOLEAN NOT NULL DEFAULT false,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

INSERT INTO system_settings (id) VALUES (1) ON CONFLICT DO NOTHING;

CREATE TABLE worker_heartbeats (
    worker_id TEXT PRIMARY KEY,
    hostname TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'healthy',
    active_jobs INTEGER NOT NULL DEFAULT 0,
    processed_total BIGINT NOT NULL DEFAULT 0,
    failed_total BIGINT NOT NULL DEFAULT 0,
    last_seen_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    started_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- ============================================================================
-- 10. SEED SYSTEM ROLES & PERMISSIONS
-- ============================================================================

INSERT INTO roles (name, description, is_system) VALUES
    ('owner', 'Full control over profile including member management and deletion', true),
    ('admin', 'Manage integrations, contacts, templates, campaigns, and automations', true),
    ('operator', 'Manage contacts, templates, campaigns, and run automations', true),
    ('viewer', 'Read-only access to profile analytics and history', true)
ON CONFLICT (name) DO NOTHING;

INSERT INTO permissions (code, description) VALUES
    ('profile.read', 'View profile details'),
    ('profile.write', 'Edit profile settings'),
    ('integrations.manage', 'Connect and configure email and WhatsApp providers'),
    ('contacts.read', 'View contacts, lists, and tags'),
    ('contacts.write', 'Create, update, import, and delete contacts'),
    ('templates.read', 'View email and WhatsApp templates'),
    ('templates.write', 'Create, edit, publish, and delete templates'),
    ('campaigns.read', 'View campaigns and stats'),
    ('campaigns.write', 'Create, schedule, start, pause, and cancel campaigns'),
    ('automations.read', 'View workflows and run history'),
    ('automations.write', 'Create, edit, execute, pause, and delete workflows'),
    ('messages.send', 'Send individual messages'),
    ('members.manage', 'Manage profile members and permissions')
ON CONFLICT (code) DO NOTHING;

-- ============================================================================
-- 11. ROW-LEVEL SECURITY (RLS) POLICIES ON PROFILE-OWNED TABLES
-- ============================================================================

DO $$
DECLARE
    tbl TEXT;
    tables TEXT[] := ARRAY[
        'profile_settings', 'integrations', 'encrypted_credentials',
        'contacts', 'contact_custom_fields', 'contact_lists', 'contact_list_members',
        'contact_tags', 'contact_tag_assignments', 'consent_records', 'suppression_entries',
        'email_templates', 'whatsapp_templates', 'campaigns', 'campaign_recipients',
        'automation_workflows', 'automation_steps', 'automation_runs', 'automation_execution_steps',
        'message_jobs', 'messages', 'message_events'
    ];
BEGIN
    FOREACH tbl IN ARRAY tables LOOP
        EXECUTE format('ALTER TABLE %I ENABLE ROW LEVEL SECURITY', tbl);
        EXECUTE format(
            'CREATE POLICY %I ON %I USING (orqio_rls_bypass() OR profile_id = orqio_current_profile_id()) WITH CHECK (orqio_rls_bypass() OR profile_id = orqio_current_profile_id())',
            'p_rls_' || tbl, tbl
        );
    END LOOP;
END $$;
