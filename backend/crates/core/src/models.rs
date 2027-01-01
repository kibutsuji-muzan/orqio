use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct UserSummary {
    pub id: Uuid,
    pub email: String,
    pub full_name: String,
    pub global_role: String,
    pub is_active: bool,
    pub last_login_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ProfileDto {
    pub id: Uuid,
    pub name: String,
    pub slug: String,
    pub description: String,
    pub profile_type: String,
    pub logo_url: Option<String>,
    pub timezone: String,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

fn default_email_cooldown_min() -> i32 {
    30
}
fn default_email_cooldown_max() -> i32 {
    90
}
fn default_email_batch_size() -> i32 {
    25
}
fn default_email_batch_pause() -> i32 {
    30
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ProfileSettingsDto {
    pub profile_id: Uuid,
    pub default_channel: String,
    pub default_email_provider: String,
    pub daily_email_limit: i32,
    pub daily_whatsapp_limit: i32,
    pub max_concurrent_jobs: i32,
    #[serde(default = "default_email_cooldown_min")]
    pub email_cooldown_min_seconds: i32,
    #[serde(default = "default_email_cooldown_max")]
    pub email_cooldown_max_seconds: i32,
    #[serde(default = "default_email_batch_size")]
    pub email_batch_size: i32,
    #[serde(default = "default_email_batch_pause")]
    pub email_batch_pause_minutes: i32,
    pub notification_preferences_json: Value,
    pub automation_preferences_json: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct IntegrationDto {
    pub id: Uuid,
    pub profile_id: Uuid,
    pub channel: String,
    pub provider: String,
    pub is_enabled: bool,
    pub connection_status: String,
    pub display_label: Option<String>,
    pub account_identifier: Option<String>,
    pub config_json: Value,
    pub last_tested_at: Option<DateTime<Utc>>,
    pub last_success_at: Option<DateTime<Utc>>,
    pub last_webhook_at: Option<DateTime<Utc>>,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ContactDto {
    pub id: Uuid,
    pub profile_id: Uuid,
    pub full_name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub company: Option<String>,
    pub address: Option<String>,
    pub notes: Option<String>,
    pub source: String,
    pub custom_fields_json: Value,
    pub email_opt_in: bool,
    pub whatsapp_opt_in: bool,
    pub last_contacted_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct EmailTemplateDto {
    pub id: Uuid,
    pub profile_id: Uuid,
    pub name: String,
    pub subject: String,
    pub html_body: String,
    pub text_body: String,
    pub variables_json: Value,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct WhatsAppTemplateDto {
    pub id: Uuid,
    pub profile_id: Uuid,
    pub name: String,
    pub language: String,
    pub category: String,
    pub status: String,
    pub components_json: Value,
    pub meta_template_id: Option<String>,
    pub last_synced_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CampaignDto {
    pub id: Uuid,
    pub profile_id: Uuid,
    pub name: String,
    pub channel: String,
    pub status: String,
    pub list_id: Option<Uuid>,
    pub tag_id: Option<Uuid>,
    pub email_template_id: Option<Uuid>,
    pub whatsapp_template_id: Option<Uuid>,
    pub subject_override: Option<String>,
    pub html_body_override: Option<String>,
    pub text_body_override: Option<String>,
    pub variables_json: Value,
    pub scheduled_at: Option<DateTime<Utc>>,
    pub started_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    pub total_recipients: i32,
    pub sent_count: i32,
    pub delivered_count: i32,
    pub read_count: i32,
    pub failed_count: i32,
    pub skipped_count: i32,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AutomationWorkflowDto {
    pub id: Uuid,
    pub profile_id: Uuid,
    pub name: String,
    pub description: String,
    pub trigger_type: String,
    pub trigger_config_json: Value,
    pub status: String,
    pub last_executed_at: Option<DateTime<Utc>>,
    pub next_scheduled_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AutomationStepDto {
    pub id: Uuid,
    pub workflow_id: Uuid,
    pub profile_id: Uuid,
    pub step_order: i32,
    pub step_key: String,
    pub name: String,
    pub step_type: String,
    pub config_json: Value,
    pub next_step_key: Option<String>,
    pub branch_true_key: Option<String>,
    pub branch_false_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct MessageDto {
    pub id: Uuid,
    pub profile_id: Uuid,
    pub contact_id: Option<Uuid>,
    pub campaign_id: Option<Uuid>,
    pub automation_run_id: Option<Uuid>,
    pub channel: String,
    pub direction: String,
    pub provider: String,
    pub provider_message_id: Option<String>,
    pub to_address: String,
    pub from_address: Option<String>,
    pub subject: Option<String>,
    pub body_preview: Option<String>,
    pub status: String,
    pub error_code: Option<String>,
    pub error_message: Option<String>,
    pub sent_at: Option<DateTime<Utc>>,
    pub delivered_at: Option<DateTime<Utc>>,
    pub read_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct MessageJobDto {
    pub id: Uuid,
    pub profile_id: Uuid,
    pub channel: String,
    pub contact_id: Option<Uuid>,
    pub campaign_id: Option<Uuid>,
    pub automation_run_id: Option<Uuid>,
    pub status: String,
    pub idempotency_key: String,
    pub attempts: i32,
    pub max_attempts: i32,
    pub scheduled_at: DateTime<Utc>,
    pub next_retry_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
    pub last_error: Option<String>,
    pub is_permanent_error: bool,
    pub created_at: DateTime<Utc>,
}
