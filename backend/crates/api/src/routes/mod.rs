pub mod auth;
pub mod automations;
pub mod campaigns;
pub mod crm;
pub mod integrations;
pub mod places;
pub mod profiles;
pub mod system;
pub mod templates;

use crate::state::AppState;
use utoipa::{
    openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme},
    Modify, OpenApi,
};
use utoipa_axum::{router::OpenApiRouter, routes};

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Orqio Communication Automation OS API",
        version = "1.0.0",
        description = "Self-hosted multi-profile email and WhatsApp communication automation OS"
    ),
    modifiers(&SecurityAddon)
)]
pub struct ApiDoc;

struct SecurityAddon;

impl Modify for SecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        if let Some(components) = openapi.components.as_mut() {
            components.add_security_scheme(
                "bearer_auth",
                SecurityScheme::Http(
                    HttpBuilder::new()
                        .scheme(HttpAuthScheme::Bearer)
                        .bearer_format("JWT")
                        .build(),
                ),
            );
        }
    }
}

pub fn api_router() -> OpenApiRouter<AppState> {
    OpenApiRouter::with_openapi(ApiDoc::openapi())
        // Auth
        .routes(routes!(auth::setup_status))
        .routes(routes!(auth::register))
        .routes(routes!(auth::login))
        .routes(routes!(auth::refresh))
        .routes(routes!(auth::logout))
        .routes(routes!(auth::me))
        .routes(routes!(auth::forgot_password))
        .routes(routes!(auth::reset_password))
        // Profiles
        .routes(routes!(profiles::list_profiles, profiles::create_profile))
        .routes(routes!(
            profiles::get_profile,
            profiles::update_profile,
            profiles::delete_profile
        ))
        .routes(routes!(profiles::switch_profile))
        .routes(routes!(
            profiles::get_profile_settings,
            profiles::update_profile_settings
        ))
        .routes(routes!(profiles::list_members, profiles::upsert_member))
        .routes(routes!(profiles::remove_member))
        .routes(routes!(profiles::export_profile_data))
        .routes(routes!(profiles::import_profile_data))
        // Email & WhatsApp Integrations
        .routes(routes!(integrations::get_email_integrations))
        .routes(routes!(integrations::connect_google_email))
        .routes(routes!(integrations::google_oauth_callback))
        .routes(routes!(integrations::configure_smtp))
        .routes(routes!(integrations::update_email_identity))
        .routes(routes!(integrations::disconnect_email))
        .routes(routes!(integrations::test_email_integration))
        .routes(routes!(integrations::send_email))
        .routes(routes!(integrations::get_whatsapp_integration))
        .routes(routes!(integrations::connect_whatsapp))
        .routes(routes!(integrations::disconnect_whatsapp))
        .routes(routes!(integrations::test_whatsapp))
        .routes(routes!(integrations::sync_whatsapp_templates))
        .routes(routes!(integrations::send_whatsapp))
        .routes(routes!(
            integrations::verify_whatsapp_webhook,
            integrations::receive_whatsapp_webhook
        ))
        // Google Maps & Places Discovery
        .routes(routes!(places::get_maps_integration))
        .routes(routes!(places::connect_maps_integration))
        .routes(routes!(places::disconnect_maps_integration))
        .routes(routes!(places::test_maps_integration))
        .routes(routes!(places::search_places))
        .routes(routes!(places::list_places, places::clear_places))
        .routes(routes!(places::import_places_to_contacts))
        .routes(routes!(places::delete_place))
        // Contacts / CRM
        .routes(routes!(crm::list_contacts, crm::create_contact))
        .routes(routes!(
            crm::get_contact_timeline,
            crm::update_contact,
            crm::delete_contact
        ))
        .routes(routes!(crm::import_contacts_csv))
        .routes(routes!(crm::export_contacts_csv))
        .routes(routes!(crm::bulk_contacts))
        .routes(routes!(crm::list_contact_lists, crm::create_contact_list))
        .routes(routes!(crm::add_member_to_list))
        .routes(routes!(crm::list_tags, crm::create_tag))
        .routes(routes!(crm::assign_tag))
        .routes(routes!(crm::list_custom_fields, crm::upsert_custom_field))
        .routes(routes!(crm::list_suppressions, crm::add_suppression))
        .routes(routes!(crm::remove_suppression))
        // Templates
        .routes(routes!(
            templates::list_templates,
            templates::create_email_template
        ))
        .routes(routes!(
            templates::update_email_template,
            templates::delete_email_template
        ))
        .routes(routes!(templates::duplicate_email_template))
        .routes(routes!(templates::preview_email_template))
        .routes(routes!(templates::test_send_template))
        .routes(routes!(templates::upsert_whatsapp_template))
        .routes(routes!(templates::delete_whatsapp_template))
        // Campaigns
        .routes(routes!(
            campaigns::list_campaigns,
            campaigns::create_campaign
        ))
        .routes(routes!(campaigns::preflight_campaign))
        .routes(routes!(campaigns::test_campaign))
        .routes(routes!(campaigns::start_campaign))
        .routes(routes!(campaigns::pause_campaign))
        .routes(routes!(campaigns::resume_campaign))
        .routes(routes!(campaigns::cancel_campaign))
        // Automations
        .routes(routes!(
            automations::list_automations,
            automations::create_automation
        ))
        .routes(routes!(
            automations::get_automation,
            automations::update_automation,
            automations::delete_automation
        ))
        .routes(routes!(automations::duplicate_automation))
        .routes(routes!(automations::execute_automation))
        .routes(routes!(automations::pause_automation))
        .routes(routes!(automations::resume_automation))
        .routes(routes!(automations::list_runs))
        .routes(routes!(automations::list_run_steps))
        .routes(routes!(automations::trigger_api_event))
        // System & Analytics
        .routes(routes!(system::health))
        .routes(routes!(system::global_metrics))
        .routes(routes!(system::profile_metrics))
        .routes(routes!(system::system_activity))
        .routes(routes!(system::global_jobs))
        .routes(routes!(system::profile_jobs))
        .routes(routes!(system::cancel_profile_job))
        .routes(routes!(system::profile_messages))
        .routes(routes!(system::get_settings, system::update_settings))
        .routes(routes!(system::list_backups, system::trigger_backup))
        .routes(routes!(system::list_users, system::create_user))
        .routes(routes!(system::update_user))
}
