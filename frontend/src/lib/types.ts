export interface UserSummary {
  id: string;
  email: string;
  full_name: string;
  global_role: "super_admin" | "admin" | "member" | string;
  is_active: boolean;
  last_login_at?: string | null;
  created_at: string;
}

export interface AuthResponse {
  access_token: string;
  refresh_token: string;
  csrf_token: string;
  user: UserSummary;
}

export interface SetupStatusResponse {
  has_users: boolean;
  registration_allowed: boolean;
  simulation_mode: boolean;
}

export interface Profile {
  id: string;
  name: string;
  slug: string;
  description: string;
  profile_type: string;
  logo_url?: string | null;
  timezone: string;
  status: "active" | "inactive" | "archived" | string;
  created_at: string;
  updated_at: string;
}

export interface ProfileSettings {
  profile_id: string;
  default_channel: "email" | "whatsapp" | string;
  default_email_provider: "gmail" | "smtp" | string;
  daily_email_limit: number;
  daily_whatsapp_limit: number;
  max_concurrent_jobs: number;
  email_cooldown_min_seconds: number;
  email_cooldown_max_seconds: number;
  email_batch_size: number;
  email_batch_pause_minutes: number;
  notification_preferences_json: Record<string, unknown>;
  automation_preferences_json: Record<string, unknown>;
}

export interface ProfileMember {
  id: string;
  profile_id: string;
  user_id: string;
  user_email: string;
  user_name: string;
  role_name: "owner" | "admin" | "operator" | "viewer" | string;
  permissions_json: unknown[];
  created_at: string;
}

export interface Integration {
  id: string;
  profile_id: string;
  channel: "email" | "whatsapp" | "maps" | string;
  provider: "gmail" | "smtp" | "meta_whatsapp" | "google_maps" | string;
  is_enabled: boolean;
  connection_status: "disconnected" | "connected" | "error" | "expired" | "pending" | string;
  display_label?: string | null;
  account_identifier?: string | null;
  config_json: Record<string, unknown>;
  last_tested_at?: string | null;
  last_success_at?: string | null;
  last_webhook_at?: string | null;
  last_error?: string | null;
}

export interface Contact {
  id: string;
  profile_id: string;
  full_name: string;
  email?: string | null;
  phone?: string | null;
  company?: string | null;
  address?: string | null;
  notes?: string | null;
  source: string;
  custom_fields_json: Record<string, unknown>;
  email_opt_in: boolean;
  whatsapp_opt_in: boolean;
  last_contacted_at?: string | null;
  created_at: string;
  updated_at: string;
}

export interface ContactList {
  id: string;
  profile_id: string;
  name: string;
  description: string;
  is_dynamic: boolean;
  filter_json: Record<string, unknown>;
  member_count: number;
  created_at: string;
}

export interface ContactTag {
  id: string;
  profile_id: string;
  name: string;
  color: string;
  created_at: string;
}

export interface CustomFieldDef {
  id: string;
  profile_id: string;
  field_key: string;
  label: string;
  field_type: string;
  options_json: unknown[];
  is_required: boolean;
}

export interface SuppressionEntry {
  id: string;
  profile_id: string;
  channel: string;
  identifier_normalized: string;
  reason: string;
  source: string;
  created_at: string;
}

export interface EmailTemplate {
  id: string;
  profile_id: string;
  name: string;
  subject: string;
  html_body: string;
  text_body: string;
  variables_json: string[];
  status: "draft" | "published" | string;
  created_at: string;
  updated_at: string;
}

export interface WhatsAppTemplate {
  id: string;
  profile_id: string;
  name: string;
  language: string;
  category: string;
  status: string;
  components_json: unknown[];
  meta_template_id?: string | null;
  last_synced_at?: string | null;
  created_at: string;
}

export interface Campaign {
  id: string;
  profile_id: string;
  name: string;
  channel: "email" | "whatsapp" | string;
  status: string;
  list_id?: string | null;
  tag_id?: string | null;
  email_template_id?: string | null;
  whatsapp_template_id?: string | null;
  subject_override?: string | null;
  html_body_override?: string | null;
  text_body_override?: string | null;
  variables_json: Record<string, unknown>;
  scheduled_at?: string | null;
  started_at?: string | null;
  completed_at?: string | null;
  total_recipients: number;
  sent_count: number;
  delivered_count: number;
  read_count: number;
  failed_count: number;
  skipped_count: number;
  created_at: string;
}

export interface CampaignPreflight {
  campaign_id: string;
  total_matched: number;
  eligible_count: number;
  skipped_count: number;
  provider_connected: boolean;
  template_valid: boolean;
  issues: string[];
}

export interface AutomationWorkflow {
  id: string;
  profile_id: string;
  name: string;
  description: string;
  trigger_type: string;
  trigger_config_json: Record<string, unknown>;
  status: "active" | "inactive" | "paused" | string;
  last_executed_at?: string | null;
  next_scheduled_at?: string | null;
  created_at: string;
  updated_at: string;
}

export interface AutomationStep {
  id?: string;
  workflow_id?: string;
  profile_id?: string;
  step_order: number;
  step_key: string;
  name: string;
  step_type: "condition" | "action" | "wait" | "branch" | "stop" | string;
  config_json: Record<string, unknown>;
  next_step_key?: string | null;
  branch_true_key?: string | null;
  branch_false_key?: string | null;
}

export interface AutomationRun {
  id: string;
  workflow_id: string;
  profile_id: string;
  contact_id?: string | null;
  trigger_event_id?: string | null;
  status: string;
  current_step_key?: string | null;
  context_json: Record<string, unknown>;
  is_dry_run: boolean;
  next_resume_at?: string | null;
  error_message?: string | null;
  started_at: string;
  completed_at?: string | null;
}

export interface AutomationExecStep {
  id: string;
  run_id: string;
  step_key: string;
  step_type: string;
  status: string;
  input_json: Record<string, unknown>;
  output_json: Record<string, unknown>;
  error_message?: string | null;
  executed_at: string;
}

export interface MessageRecord {
  id: string;
  profile_id: string;
  contact_id?: string | null;
  campaign_id?: string | null;
  automation_run_id?: string | null;
  channel: "email" | "whatsapp" | string;
  direction: "outbound" | "inbound" | string;
  provider: string;
  provider_message_id?: string | null;
  to_address: string;
  from_address?: string | null;
  subject?: string | null;
  body_preview?: string | null;
  status: string;
  error_code?: string | null;
  error_message?: string | null;
  sent_at?: string | null;
  delivered_at?: string | null;
  read_at?: string | null;
  created_at: string;
}

export interface MessageJob {
  id: string;
  profile_id: string;
  channel: string;
  contact_id?: string | null;
  campaign_id?: string | null;
  automation_run_id?: string | null;
  status: string;
  idempotency_key: string;
  attempts: number;
  max_attempts: number;
  scheduled_at: string;
  next_retry_at: string;
  completed_at?: string | null;
  last_error?: string | null;
  is_permanent_error: boolean;
  created_at: string;
}

export interface TimeSeriesPoint {
  day: string;
  email_sent: number;
  whatsapp_sent: number;
  failed: number;
  delivered: number;
}

export interface GlobalMetrics {
  total_profiles: number;
  active_profiles: number;
  connected_gmail_accounts: number;
  connected_whatsapp_accounts: number;
  total_contacts: number;
  total_emails_sent: number;
  total_whatsapp_sent: number;
  successful_messages: number;
  failed_messages: number;
  pending_jobs: number;
  active_workflows: number;
  time_series: TimeSeriesPoint[];
}

export interface ProfileMetrics {
  profile_id: string;
  total_contacts: number;
  emails_sent: number;
  whatsapp_sent: number;
  successful_messages: number;
  delivered_messages: number;
  read_messages: number;
  failed_messages: number;
  pending_jobs: number;
  active_workflows: number;
  workflow_runs: number;
  campaigns_total: number;
  time_series: TimeSeriesPoint[];
}

export interface AuditLog {
  id: string;
  actor_user_id?: string | null;
  profile_id?: string | null;
  action: string;
  resource_type: string;
  resource_id?: string | null;
  metadata_json: Record<string, unknown>;
  ip_address?: string | null;
  created_at: string;
}

export interface SystemSettings {
  app_name: string;
  branding_json: Record<string, unknown>;
  public_url: string;
  default_timezone: string;
  default_locale: string;
  default_email_provider: string;
  rate_limits_json: Record<string, unknown>;
  auth_settings_json: Record<string, unknown>;
  provider_config_json?: Record<string, unknown>;
  configured_secrets?: string[];
  default_google_oauth_redirect_uri?: string;
  data_retention_days: number;
  backup_settings_json: Record<string, unknown>;
  maintenance_mode: boolean;
  updated_at: string;
}

export interface WorkerHeartbeat {
  worker_id: string;
  hostname: string;
  status: string;
  active_jobs: number;
  processed_total: number;
  failed_total: number;
  last_seen_at: string;
  started_at: string;
}

export interface SystemHealth {
  status: string;
  database_ok: boolean;
  simulation_mode: boolean;
  uptime_seconds: number;
  workers: WorkerHeartbeat[];
}

export interface BackupFile {
  filename: string;
  size_bytes: number;
  created_at: string;
}

export interface DiscoveredPlace {
  id: string;
  profile_id: string;
  google_place_id: string;
  name: string;
  category: string;
  primary_type?: string | null;
  types_json: string[];
  formatted_address?: string | null;
  phone?: string | null;
  email?: string | null;
  website?: string | null;
  google_maps_uri?: string | null;
  latitude: number;
  longitude: number;
  rating?: number | null;
  user_rating_count?: number | null;
  business_status?: string | null;
  source_query: string;
  imported_contact_id?: string | null;
  created_at: string;
  updated_at: string;
}

export interface PlaceCategoryCount {
  category: string;
  count: number;
}

export interface PlacesListResponse {
  items: DiscoveredPlace[];
  categories: PlaceCategoryCount[];
  total: number;
  simulation_mode: boolean;
  maps_js_api_key?: string | null;
}

export interface SearchPlacesResponse {
  items: DiscoveredPlace[];
  categories: PlaceCategoryCount[];
  newly_found: number;
  total: number;
  simulation_used: boolean;
}

export interface ImportPlacesContactsResponse {
  imported: number;
  skipped: number;
  contact_ids: string[];
  list_id?: string | null;
  errors: string[];
}
