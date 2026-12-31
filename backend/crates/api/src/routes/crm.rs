use crate::{error::ApiError, extractors::AuthUser, state::AppState};
use axum::{
    extract::{Path, Query, State},
    http::{header, StatusCode},
    response::IntoResponse,
    Json,
};
use orqio_core::models::{ContactDto, MessageDto};
use orqio_db::{
    crm_repo::{
        self, ConsentRecordDto, ContactListDto, ContactTagDto, CustomFieldDefDto,
        SuppressionEntryDto,
    },
    queue_repo,
};
use orqio_worker::workflow_engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct ListContactsQuery {
    pub search: Option<String>,
    pub list_id: Option<Uuid>,
    pub tag_id: Option<Uuid>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ContactsPageResponse {
    pub items: Vec<ContactDto>,
    pub total: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateContactRequest {
    pub full_name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub company: Option<String>,
    pub address: Option<String>,
    pub notes: Option<String>,
    #[serde(default = "default_source")]
    pub source: String,
    #[serde(default)]
    pub custom_fields_json: Value,
    #[serde(default = "default_true")]
    pub email_opt_in: bool,
    #[serde(default)]
    pub whatsapp_opt_in: bool,
}

fn default_source() -> String {
    "manual".into()
}
fn default_true() -> bool {
    true
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateContactRequest {
    pub full_name: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub company: Option<String>,
    pub address: Option<String>,
    pub notes: Option<String>,
    pub custom_fields_json: Option<Value>,
    pub email_opt_in: Option<bool>,
    pub whatsapp_opt_in: Option<bool>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ImportContactsCsvRequest {
    pub csv_content: String,
    #[serde(default = "default_true")]
    pub email_opt_in: bool,
    #[serde(default)]
    pub whatsapp_opt_in: bool,
    pub list_id: Option<Uuid>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ImportContactsResult {
    pub imported: i64,
    pub skipped: i64,
    pub errors: Vec<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct BulkContactsRequest {
    pub contact_ids: Vec<Uuid>,
    pub action: String, // delete | add_to_list | add_tag | opt_out_email | opt_out_whatsapp
    pub list_id: Option<Uuid>,
    pub tag_name: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateListRequest {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub is_dynamic: bool,
    #[serde(default)]
    pub filter_json: Value,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateTagRequest {
    pub name: String,
    pub color: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpsertCustomFieldRequest {
    pub field_key: String,
    pub label: String,
    #[serde(default = "default_text")]
    pub field_type: String,
    #[serde(default)]
    pub options_json: Value,
    #[serde(default)]
    pub is_required: bool,
}
fn default_text() -> String {
    "text".into()
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateSuppressionRequest {
    pub channel: String,
    pub identifier: String,
    #[serde(default = "default_reason")]
    pub reason: String,
}
fn default_reason() -> String {
    "unsubscribed".into()
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ContactTimelineResponse {
    pub contact: ContactDto,
    pub tags: Vec<ContactTagDto>,
    pub consent_history: Vec<ConsentRecordDto>,
    pub messages: Vec<MessageDto>,
}

#[utoipa::path(
    get,
    path = "/profiles/{id}/contacts",
    params(("id" = Uuid, Path, description = "Profile ID")),
    responses((status = 200, body = ContactsPageResponse)),
    security(("bearer_auth" = [])),
    tag = "Contacts"
)]
pub async fn list_contacts(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Query(q): Query<ListContactsQuery>,
) -> Result<Json<ContactsPageResponse>, ApiError> {
    auth.require_profile_access(&state, id, "viewer").await?;
    let limit = q.limit.unwrap_or(50).clamp(1, 500);
    let offset = q.offset.unwrap_or(0).max(0);
    let (items, total) = crm_repo::list_contacts(
        &state.pool,
        id,
        q.search.as_deref(),
        q.list_id,
        q.tag_id,
        limit,
        offset,
    )
    .await?;
    Ok(Json(ContactsPageResponse { items, total }))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/contacts",
    params(("id" = Uuid, Path, description = "Profile ID")),
    request_body = CreateContactRequest,
    responses((status = 200, body = ContactDto)),
    security(("bearer_auth" = [])),
    tag = "Contacts"
)]
pub async fn create_contact(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<CreateContactRequest>,
) -> Result<Json<ContactDto>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    if req.full_name.trim().is_empty() {
        return Err(ApiError(orqio_core::AppError::Validation(
            "full_name is required".into(),
        )));
    }
    let created = crm_repo::create_contact(
        &state.pool,
        id,
        &req.full_name,
        req.email.as_deref(),
        req.phone.as_deref(),
        req.company.as_deref(),
        req.address.as_deref(),
        req.notes.as_deref(),
        &req.source,
        req.custom_fields_json,
        req.email_opt_in,
        req.whatsapp_opt_in,
    )
    .await?;

    let _ = workflow_engine::trigger_workflows_for_event(
        &state.pool,
        id,
        "contact_created",
        Some(created.id),
        &created.id.to_string(),
        json!({ "source": created.source }),
    )
    .await;

    Ok(Json(created))
}

#[utoipa::path(
    get,
    path = "/profiles/{id}/contacts/{contact_id}",
    params(
        ("id" = Uuid, Path, description = "Profile ID"),
        ("contact_id" = Uuid, Path, description = "Contact ID")
    ),
    responses((status = 200, body = ContactTimelineResponse)),
    security(("bearer_auth" = [])),
    tag = "Contacts"
)]
pub async fn get_contact_timeline(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, contact_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<ContactTimelineResponse>, ApiError> {
    auth.require_profile_access(&state, id, "viewer").await?;
    let contact = crm_repo::get_contact(&state.pool, id, contact_id).await?;
    let tags = crm_repo::get_contact_tags(&state.pool, id, contact_id).await?;
    let consent_history = crm_repo::get_contact_consent_history(&state.pool, id, contact_id).await?;
    let messages = queue_repo::list_profile_messages(&state.pool, id, None, Some(contact_id), 100).await?;
    Ok(Json(ContactTimelineResponse {
        contact,
        tags,
        consent_history,
        messages,
    }))
}

#[utoipa::path(
    patch,
    path = "/profiles/{id}/contacts/{contact_id}",
    params(
        ("id" = Uuid, Path, description = "Profile ID"),
        ("contact_id" = Uuid, Path, description = "Contact ID")
    ),
    request_body = UpdateContactRequest,
    responses((status = 200, body = ContactDto)),
    security(("bearer_auth" = [])),
    tag = "Contacts"
)]
pub async fn update_contact(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, contact_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<UpdateContactRequest>,
) -> Result<Json<ContactDto>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    let updated = crm_repo::update_contact(
        &state.pool,
        id,
        contact_id,
        req.full_name.as_deref(),
        req.email.as_deref(),
        req.phone.as_deref(),
        req.company.as_deref(),
        req.address.as_deref(),
        req.notes.as_deref(),
        req.custom_fields_json,
        req.email_opt_in,
        req.whatsapp_opt_in,
    )
    .await?;
    Ok(Json(updated))
}

#[utoipa::path(
    delete,
    path = "/profiles/{id}/contacts/{contact_id}",
    params(
        ("id" = Uuid, Path, description = "Profile ID"),
        ("contact_id" = Uuid, Path, description = "Contact ID")
    ),
    responses((status = 200, body = serde_json::Value)),
    security(("bearer_auth" = [])),
    tag = "Contacts"
)]
pub async fn delete_contact(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, contact_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Value>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    crm_repo::delete_contact(&state.pool, id, contact_id).await?;
    Ok(Json(json!({ "deleted": true })))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/contacts/import",
    params(("id" = Uuid, Path, description = "Profile ID")),
    request_body = ImportContactsCsvRequest,
    responses((status = 200, body = ImportContactsResult)),
    security(("bearer_auth" = [])),
    tag = "Contacts"
)]
pub async fn import_contacts_csv(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<ImportContactsCsvRequest>,
) -> Result<Json<ImportContactsResult>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    let mut rdr = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_reader(req.csv_content.as_bytes());
    let headers = rdr
        .headers()
        .map_err(|e| ApiError(orqio_core::AppError::Validation(format!("Invalid CSV headers: {e}"))))?
        .clone();

    let mut imported = 0i64;
    let mut skipped = 0i64;
    let mut errors = Vec::new();

    for (idx, rec) in rdr.records().enumerate() {
        let record = match rec {
            Ok(r) => r,
            Err(e) => {
                skipped += 1;
                errors.push(format!("Row {}: {e}", idx + 2));
                continue;
            }
        };

        let get_col = |candidates: &[&str]| -> Option<String> {
            for (i, h) in headers.iter().enumerate() {
                if candidates.iter().any(|c| h.eq_ignore_ascii_case(c)) {
                    let val = record.get(i).unwrap_or("").trim();
                    if !val.is_empty() {
                        return Some(val.to_string());
                    }
                }
            }
            None
        };

        let full_name = get_col(&["full_name", "name", "contact_name"]).unwrap_or_else(|| "Unknown".into());
        let email = get_col(&["email", "email_address"]);
        let phone = get_col(&["phone", "phone_number", "mobile", "whatsapp"]);
        let company = get_col(&["company", "organization"]);
        let address = get_col(&["address"]);
        let notes = get_col(&["notes"]);

        match crm_repo::create_contact(
            &state.pool,
            id,
            &full_name,
            email.as_deref(),
            phone.as_deref(),
            company.as_deref(),
            address.as_deref(),
            notes.as_deref(),
            "csv_import",
            json!({}),
            req.email_opt_in,
            req.whatsapp_opt_in,
        )
        .await
        {
            Ok(c) => {
                imported += 1;
                if let Some(lid) = req.list_id {
                    let _ = crm_repo::add_contact_to_list(&state.pool, id, lid, c.id).await;
                }
            }
            Err(e) => {
                skipped += 1;
                if errors.len() < 20 {
                    errors.push(format!("Row {}: {e}", idx + 2));
                }
            }
        }
    }

    Ok(Json(ImportContactsResult {
        imported,
        skipped,
        errors,
    }))
}

#[utoipa::path(
    get,
    path = "/profiles/{id}/contacts/export",
    params(("id" = Uuid, Path, description = "Profile ID")),
    responses((status = 200, body = String)),
    security(("bearer_auth" = [])),
    tag = "Contacts"
)]
pub async fn export_contacts_csv(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, ApiError> {
    auth.require_profile_access(&state, id, "viewer").await?;
    let (contacts, _) = crm_repo::list_contacts(&state.pool, id, None, None, None, 10000, 0).await?;
    let csv_safe = |s: &str| -> String {
        if matches!(s.as_bytes().first(), Some(b'=' | b'+' | b'-' | b'@' | b'\t' | b'\r')) {
            format!("'{s}")
        } else {
            s.to_string()
        }
    };
    let mut wtr = csv::Writer::from_writer(vec![]);
    let _ = wtr.write_record(["id", "full_name", "email", "phone", "company", "address", "email_opt_in", "whatsapp_opt_in"]);
    for c in contacts {
        let _ = wtr.write_record([
            c.id.to_string(),
            csv_safe(&c.full_name),
            csv_safe(&c.email.unwrap_or_default()),
            csv_safe(&c.phone.unwrap_or_default()),
            csv_safe(&c.company.unwrap_or_default()),
            csv_safe(&c.address.unwrap_or_default()),
            c.email_opt_in.to_string(),
            c.whatsapp_opt_in.to_string(),
        ]);
    }
    let csv_bytes = wtr.into_inner().unwrap_or_default();
    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
            (header::CONTENT_DISPOSITION, "attachment; filename=\"contacts.csv\""),
        ],
        csv_bytes,
    ))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/contacts/bulk",
    params(("id" = Uuid, Path, description = "Profile ID")),
    request_body = BulkContactsRequest,
    responses((status = 200, body = serde_json::Value)),
    security(("bearer_auth" = [])),
    tag = "Contacts"
)]
pub async fn bulk_contacts(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<BulkContactsRequest>,
) -> Result<Json<Value>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    let mut affected = 0usize;
    for cid in req.contact_ids {
        match req.action.as_str() {
            "delete" => {
                if crm_repo::delete_contact(&state.pool, id, cid).await.is_ok() {
                    affected += 1;
                }
            }
            "add_to_list" => {
                if let Some(lid) = req.list_id {
                    if crm_repo::add_contact_to_list(&state.pool, id, lid, cid).await.is_ok() {
                        affected += 1;
                    }
                }
            }
            "add_tag" => {
                if let Some(tname) = &req.tag_name {
                    if let Ok(tag) = crm_repo::create_or_get_tag(&state.pool, id, tname, None).await {
                        if crm_repo::assign_tag_to_contact(&state.pool, id, tag.id, cid).await.is_ok() {
                            affected += 1;
                        }
                    }
                }
            }
            "opt_out_email" => {
                if crm_repo::update_contact(&state.pool, id, cid, None, None, None, None, None, None, None, Some(false), None).await.is_ok() {
                    affected += 1;
                }
            }
            "opt_out_whatsapp" => {
                if crm_repo::update_contact(&state.pool, id, cid, None, None, None, None, None, None, None, None, Some(false)).await.is_ok() {
                    affected += 1;
                }
            }
            _ => {}
        }
    }
    Ok(Json(json!({ "affected": affected })))
}

#[utoipa::path(
    get,
    path = "/profiles/{id}/lists",
    params(("id" = Uuid, Path, description = "Profile ID")),
    responses((status = 200, body = [ContactListDto])),
    security(("bearer_auth" = [])),
    tag = "Contacts"
)]
pub async fn list_contact_lists(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<ContactListDto>>, ApiError> {
    auth.require_profile_access(&state, id, "viewer").await?;
    Ok(Json(crm_repo::list_contact_lists(&state.pool, id).await?))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/lists",
    params(("id" = Uuid, Path, description = "Profile ID")),
    request_body = CreateListRequest,
    responses((status = 200, body = ContactListDto)),
    security(("bearer_auth" = [])),
    tag = "Contacts"
)]
pub async fn create_contact_list(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<CreateListRequest>,
) -> Result<Json<ContactListDto>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    let list = crm_repo::create_contact_list(
        &state.pool,
        id,
        &req.name,
        &req.description,
        req.is_dynamic,
        req.filter_json,
    )
    .await?;
    Ok(Json(list))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/lists/{list_id}/members/{contact_id}",
    params(
        ("id" = Uuid, Path, description = "Profile ID"),
        ("list_id" = Uuid, Path, description = "List ID"),
        ("contact_id" = Uuid, Path, description = "Contact ID")
    ),
    responses((status = 200, body = serde_json::Value)),
    security(("bearer_auth" = [])),
    tag = "Contacts"
)]
pub async fn add_member_to_list(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, list_id, contact_id)): Path<(Uuid, Uuid, Uuid)>,
) -> Result<Json<Value>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    crm_repo::add_contact_to_list(&state.pool, id, list_id, contact_id).await?;
    let _ = workflow_engine::trigger_workflows_for_event(
        &state.pool,
        id,
        "contact_added_to_list",
        Some(contact_id),
        &format!("{list_id}:{contact_id}"),
        json!({ "list_id": list_id }),
    )
    .await;
    Ok(Json(json!({ "added": true })))
}

#[utoipa::path(
    get,
    path = "/profiles/{id}/tags",
    params(("id" = Uuid, Path, description = "Profile ID")),
    responses((status = 200, body = [ContactTagDto])),
    security(("bearer_auth" = [])),
    tag = "Contacts"
)]
pub async fn list_tags(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<ContactTagDto>>, ApiError> {
    auth.require_profile_access(&state, id, "viewer").await?;
    Ok(Json(crm_repo::list_tags(&state.pool, id).await?))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/tags",
    params(("id" = Uuid, Path, description = "Profile ID")),
    request_body = CreateTagRequest,
    responses((status = 200, body = ContactTagDto)),
    security(("bearer_auth" = [])),
    tag = "Contacts"
)]
pub async fn create_tag(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<CreateTagRequest>,
) -> Result<Json<ContactTagDto>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    Ok(Json(crm_repo::create_or_get_tag(&state.pool, id, &req.name, req.color.as_deref()).await?))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/contacts/{contact_id}/tags/{tag_id}",
    params(
        ("id" = Uuid, Path, description = "Profile ID"),
        ("contact_id" = Uuid, Path, description = "Contact ID"),
        ("tag_id" = Uuid, Path, description = "Tag ID")
    ),
    responses((status = 200, body = serde_json::Value)),
    security(("bearer_auth" = [])),
    tag = "Contacts"
)]
pub async fn assign_tag(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, contact_id, tag_id)): Path<(Uuid, Uuid, Uuid)>,
) -> Result<Json<Value>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    crm_repo::assign_tag_to_contact(&state.pool, id, tag_id, contact_id).await?;
    let _ = workflow_engine::trigger_workflows_for_event(
        &state.pool,
        id,
        "contact_tagged",
        Some(contact_id),
        &format!("{tag_id}:{contact_id}"),
        json!({ "tag_id": tag_id }),
    )
    .await;
    Ok(Json(json!({ "assigned": true })))
}

#[utoipa::path(
    get,
    path = "/profiles/{id}/custom-fields",
    params(("id" = Uuid, Path, description = "Profile ID")),
    responses((status = 200, body = [CustomFieldDefDto])),
    security(("bearer_auth" = [])),
    tag = "Contacts"
)]
pub async fn list_custom_fields(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<CustomFieldDefDto>>, ApiError> {
    auth.require_profile_access(&state, id, "viewer").await?;
    Ok(Json(crm_repo::list_custom_fields(&state.pool, id).await?))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/custom-fields",
    params(("id" = Uuid, Path, description = "Profile ID")),
    request_body = UpsertCustomFieldRequest,
    responses((status = 200, body = CustomFieldDefDto)),
    security(("bearer_auth" = [])),
    tag = "Contacts"
)]
pub async fn upsert_custom_field(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpsertCustomFieldRequest>,
) -> Result<Json<CustomFieldDefDto>, ApiError> {
    auth.require_profile_access(&state, id, "admin").await?;
    Ok(Json(
        crm_repo::upsert_custom_field(
            &state.pool,
            id,
            &req.field_key,
            &req.label,
            &req.field_type,
            req.options_json,
            req.is_required,
        )
        .await?,
    ))
}

#[utoipa::path(
    get,
    path = "/profiles/{id}/suppressions",
    params(("id" = Uuid, Path, description = "Profile ID")),
    responses((status = 200, body = [SuppressionEntryDto])),
    security(("bearer_auth" = [])),
    tag = "Contacts"
)]
pub async fn list_suppressions(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<SuppressionEntryDto>>, ApiError> {
    auth.require_profile_access(&state, id, "viewer").await?;
    Ok(Json(crm_repo::list_suppressions(&state.pool, id).await?))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/suppressions",
    params(("id" = Uuid, Path, description = "Profile ID")),
    request_body = CreateSuppressionRequest,
    responses((status = 200, body = SuppressionEntryDto)),
    security(("bearer_auth" = [])),
    tag = "Contacts"
)]
pub async fn add_suppression(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<CreateSuppressionRequest>,
) -> Result<Json<SuppressionEntryDto>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    Ok(Json(
        crm_repo::add_suppression_entry(
            &state.pool,
            id,
            &req.channel,
            &req.identifier,
            &req.reason,
            "manual",
        )
        .await?,
    ))
}

#[utoipa::path(
    delete,
    path = "/profiles/{id}/suppressions/{entry_id}",
    params(
        ("id" = Uuid, Path, description = "Profile ID"),
        ("entry_id" = Uuid, Path, description = "Suppression Entry ID")
    ),
    responses((status = 200, body = serde_json::Value)),
    security(("bearer_auth" = [])),
    tag = "Contacts"
)]
pub async fn remove_suppression(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, entry_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Value>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    crm_repo::remove_suppression_entry(&state.pool, id, entry_id).await?;
    Ok(Json(json!({ "deleted": true })))
}
