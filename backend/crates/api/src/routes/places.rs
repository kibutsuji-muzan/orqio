use crate::{error::ApiError, extractors::AuthUser, state::AppState};
use axum::{
    extract::{Path, Query, State},
    Json,
};
use orqio_core::{models::IntegrationDto, AppError};
use orqio_db::{
    crm_repo, integration_repo,
    places_repo::{self, DiscoveredPlaceDto, PlaceCategoryCountDto, PlaceUpsertInput},
    queue_repo,
};
use orqio_providers::{GoogleMapsPlacesProvider, PlacesProvider, PlacesSearchRequest};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Deserialize, ToSchema)]
pub struct MapsConnectRequest {
    pub places_api_key: Option<String>,
    pub maps_js_api_key: Option<String>,
    pub display_label: Option<String>,
    pub default_location: Option<String>,
    pub default_radius_meters: Option<f64>,
    #[serde(default = "default_true")]
    pub is_enabled: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SearchPlacesApiRequest {
    pub query: String,
    pub category: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub radius_meters: Option<f64>,
    pub max_results: Option<u32>,
    #[serde(default = "default_true")]
    pub enrich_emails: bool,
}

#[derive(Debug, Deserialize)]
pub struct ListPlacesQuery {
    pub category: Option<String>,
    pub search: Option<String>,
    pub imported: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PlacesListResponse {
    pub items: Vec<DiscoveredPlaceDto>,
    pub categories: Vec<PlaceCategoryCountDto>,
    pub total: i64,
    pub simulation_mode: bool,
    pub maps_js_api_key: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SearchPlacesResponse {
    pub items: Vec<DiscoveredPlaceDto>,
    pub categories: Vec<PlaceCategoryCountDto>,
    pub newly_found: usize,
    pub total: i64,
    pub simulation_used: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ImportPlacesContactsRequest {
    pub place_ids: Vec<Uuid>,
    pub list_id: Option<Uuid>,
    pub list_name: Option<String>,
    #[serde(default = "default_true")]
    pub tag_by_category: bool,
    #[serde(default = "default_true")]
    pub email_opt_in: bool,
    #[serde(default)]
    pub whatsapp_opt_in: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ImportPlacesContactsResponse {
    pub imported: i64,
    pub skipped: i64,
    pub contact_ids: Vec<Uuid>,
    pub list_id: Option<Uuid>,
    pub errors: Vec<String>,
}

#[utoipa::path(
    get,
    path = "/profiles/{id}/integrations/maps",
    params(("id" = Uuid, Path, description = "Profile ID")),
    responses((status = 200, body = [IntegrationDto])),
    security(("bearer_auth" = [])),
    tag = "Maps & Places"
)]
pub async fn get_maps_integration(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<IntegrationDto>>, ApiError> {
    auth.require_profile_access(&state, id, "viewer").await?;
    let all = integration_repo::list_integrations(&state.pool, id).await?;
    Ok(Json(
        all.into_iter().filter(|i| i.channel == "maps").collect(),
    ))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/integrations/maps/connect",
    params(("id" = Uuid, Path, description = "Profile ID")),
    request_body = MapsConnectRequest,
    responses((status = 200, body = IntegrationDto)),
    security(("bearer_auth" = [])),
    tag = "Maps & Places"
)]
pub async fn connect_maps_integration(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<MapsConnectRequest>,
) -> Result<Json<IntegrationDto>, ApiError> {
    auth.require_profile_access(&state, id, "admin").await?;

    let existing = integration_repo::get_integration(&state.pool, id, "maps", "google_maps").await?;
    let existing_has_key = if let Some(ref ex) = existing {
        let creds = integration_repo::load_encrypted_credentials(
            &state.pool,
            &state.config.encryption_master_key,
            id,
            ex.id,
        )
        .await?;
        creds
            .get("places_api_key")
            .map(|(v, _)| !v.trim().is_empty())
            .unwrap_or(false)
    } else {
        false
    };

    let provided_key = req
        .places_api_key
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    if provided_key.is_none() && !existing_has_key && !state.config.simulation_mode {
        return Err(ApiError(AppError::Validation(
            "Google Places API key is required when SIMULATION_MODE is disabled".into(),
        )));
    }

    let has_key_after = provided_key.is_some() || existing_has_key;
    let existing_cfg = existing
        .as_ref()
        .map(|i| i.config_json.clone())
        .unwrap_or_else(|| json!({}));

    let mut cfg = existing_cfg.as_object().cloned().unwrap_or_default();
    cfg.insert("has_places_api_key".into(), json!(has_key_after));
    cfg.insert(
        "simulation_fallback".into(),
        json!(state.config.simulation_mode && !has_key_after),
    );
    if let Some(js_key) = req.maps_js_api_key.as_deref().map(str::trim) {
        if js_key.is_empty() {
            cfg.remove("maps_js_api_key");
        } else {
            cfg.insert("maps_js_api_key".into(), json!(js_key));
        }
    }
    if let Some(loc) = req.default_location.as_deref().map(str::trim) {
        cfg.insert("default_location".into(), json!(loc));
    }
    if let Some(radius) = req.default_radius_meters {
        cfg.insert("default_radius_meters".into(), json!(radius.clamp(500.0, 50_000.0)));
    }

    let status = if req.is_enabled {
        "connected"
    } else {
        "disconnected"
    };
    let label = req
        .display_label
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Google Maps & Places");
    let account_identifier = if has_key_after {
        "Google Places API (New)".to_string()
    } else {
        "Simulated Places Directory".to_string()
    };

    let integ = integration_repo::upsert_integration(
        &state.pool,
        id,
        "maps",
        "google_maps",
        req.is_enabled,
        status,
        Some(label),
        Some(&account_identifier),
        Value::Object(cfg),
    )
    .await?;

    if let Some(key) = provided_key {
        integration_repo::store_encrypted_credential(
            &state.pool,
            &state.config.encryption_master_key,
            id,
            integ.id,
            "places_api_key",
            key,
            None,
        )
        .await?;
    }

    let _ = queue_repo::write_audit_log(
        &state.pool,
        Some(auth.user_id),
        Some(id),
        "integration.maps.connected",
        "integration",
        Some(&integ.id.to_string()),
        json!({ "has_places_api_key": has_key_after, "is_enabled": req.is_enabled }),
        auth.ip_address.as_deref(),
    )
    .await;

    Ok(Json(integ))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/integrations/maps/disconnect",
    params(("id" = Uuid, Path, description = "Profile ID")),
    responses((status = 200, body = serde_json::Value)),
    security(("bearer_auth" = [])),
    tag = "Maps & Places"
)]
pub async fn disconnect_maps_integration(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    auth.require_profile_access(&state, id, "admin").await?;
    integration_repo::disconnect_integration(&state.pool, id, "maps", "google_maps").await?;
    let _ = queue_repo::write_audit_log(
        &state.pool,
        Some(auth.user_id),
        Some(id),
        "integration.maps.disconnected",
        "integration",
        None,
        json!({}),
        auth.ip_address.as_deref(),
    )
    .await;
    Ok(Json(json!({ "disconnected": true })))
}

async fn resolve_places_provider(
    state: &AppState,
    profile_id: Uuid,
) -> Result<(GoogleMapsPlacesProvider, Option<Uuid>, bool), ApiError> {
    let (integ, resolved_key, _maps_js_key) = integration_repo::resolve_google_places_credentials(
        &state.pool,
        &state.config.encryption_master_key,
        profile_id,
    )
    .await?;

    if let Some(ref i) = integ {
        if !i.is_enabled && !state.config.simulation_mode {
            return Err(ApiError(AppError::Config(
                "Google Maps integration is disabled for this profile".into(),
            )));
        }
    }

    if let Some(key) = resolved_key {
        let provider = GoogleMapsPlacesProvider::new(key, state.config.simulation_mode);
        return Ok((provider, integ.map(|i| i.id), false));
    }

    if state.config.simulation_mode {
        let provider = GoogleMapsPlacesProvider::new(String::new(), true);
        return Ok((provider, integ.map(|i| i.id), true));
    }

    Err(ApiError(AppError::Config(
        "Google Places API key is not configured. Add it in Global Settings or Profile Maps Settings.".into(),
    )))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/integrations/maps/test",
    params(("id" = Uuid, Path, description = "Profile ID")),
    responses((status = 200, body = serde_json::Value)),
    security(("bearer_auth" = [])),
    tag = "Maps & Places"
)]
pub async fn test_maps_integration(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    let (provider, integ_id, sim_used) = resolve_places_provider(&state, id).await?;

    match provider.test_connection().await {
        Ok(msg) => {
            if let Some(iid) = integ_id {
                let _ = integration_repo::set_integration_health(
                    &state.pool,
                    id,
                    iid,
                    "connected",
                    true,
                    true,
                    None,
                )
                .await;
            }
            Ok(Json(json!({ "ok": true, "message": msg, "simulation_used": sim_used })))
        }
        Err(e) => {
            if let Some(iid) = integ_id {
                let _ = integration_repo::set_integration_health(
                    &state.pool,
                    id,
                    iid,
                    "error",
                    true,
                    false,
                    Some(&e.to_string()),
                )
                .await;
            }
            Err(ApiError(e))
        }
    }
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/places/search",
    params(("id" = Uuid, Path, description = "Profile ID")),
    request_body = SearchPlacesApiRequest,
    responses((status = 200, body = SearchPlacesResponse)),
    security(("bearer_auth" = [])),
    tag = "Maps & Places"
)]
pub async fn search_places(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<SearchPlacesApiRequest>,
) -> Result<Json<SearchPlacesResponse>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    if req.query.trim().is_empty() {
        return Err(ApiError(AppError::Validation(
            "Search query cannot be empty".into(),
        )));
    }

    let (provider, integ_id, sim_used) = resolve_places_provider(&state, id).await?;
    let search_req = PlacesSearchRequest {
        query: req.query.trim().to_string(),
        category: req.category.clone(),
        latitude: req.latitude,
        longitude: req.longitude,
        radius_meters: req.radius_meters,
        max_results: req.max_results,
        enrich_emails: req.enrich_emails,
    };

    let found = match provider.search_places(&search_req).await {
        Ok(items) => {
            if let Some(iid) = integ_id {
                let _ = integration_repo::set_integration_health(
                    &state.pool,
                    id,
                    iid,
                    "connected",
                    false,
                    true,
                    None,
                )
                .await;
            }
            items
        }
        Err(e) => {
            if let Some(iid) = integ_id {
                let _ = integration_repo::set_integration_health(
                    &state.pool,
                    id,
                    iid,
                    "error",
                    false,
                    false,
                    Some(&e.to_string()),
                )
                .await;
            }
            return Err(ApiError(e));
        }
    };

    let inputs: Vec<PlaceUpsertInput> = found
        .into_iter()
        .map(|p| PlaceUpsertInput {
            google_place_id: p.google_place_id,
            name: p.name,
            category: p.category,
            primary_type: p.primary_type,
            types: p.types,
            formatted_address: p.formatted_address,
            phone: p.phone,
            email: p.email,
            website: p.website,
            google_maps_uri: p.google_maps_uri,
            latitude: p.latitude,
            longitude: p.longitude,
            rating: p.rating,
            user_rating_count: p.user_rating_count,
            business_status: p.business_status,
            raw_json: p.raw_json,
        })
        .collect();
    let saved = places_repo::upsert_discovered_places(&state.pool, id, req.query.trim(), &inputs)
        .await?;
    let (_, categories, total) =
        places_repo::list_discovered_places(&state.pool, id, None, None, None, 200, 0).await?;

    let _ = queue_repo::write_audit_log(
        &state.pool,
        Some(auth.user_id),
        Some(id),
        "places.searched",
        "discovered_place",
        None,
        json!({
            "query": req.query.trim(),
            "category": req.category,
            "newly_found": saved.len(),
            "simulation_used": sim_used,
        }),
        auth.ip_address.as_deref(),
    )
    .await;

    Ok(Json(SearchPlacesResponse {
        newly_found: saved.len(),
        items: saved,
        categories,
        total,
        simulation_used: sim_used,
    }))
}

#[utoipa::path(
    get,
    path = "/profiles/{id}/places",
    params(
        ("id" = Uuid, Path, description = "Profile ID"),
        ("category" = Option<String>, Query, description = "Filter by category"),
        ("search" = Option<String>, Query, description = "Search term"),
        ("imported" = Option<String>, Query, description = "all | imported | unimported"),
        ("limit" = Option<i64>, Query, description = "Limit"),
        ("offset" = Option<i64>, Query, description = "Offset")
    ),
    responses((status = 200, body = PlacesListResponse)),
    security(("bearer_auth" = [])),
    tag = "Maps & Places"
)]
pub async fn list_places(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Query(q): Query<ListPlacesQuery>,
) -> Result<Json<PlacesListResponse>, ApiError> {
    auth.require_profile_access(&state, id, "viewer").await?;
    let (items, categories, total) = places_repo::list_discovered_places(
        &state.pool,
        id,
        q.category.as_deref(),
        q.search.as_deref(),
        q.imported.as_deref(),
        q.limit.unwrap_or(100),
        q.offset.unwrap_or(0),
    )
    .await?;

    let (_, _, maps_js_api_key) = integration_repo::resolve_google_places_credentials(
        &state.pool,
        &state.config.encryption_master_key,
        id,
    )
    .await?;

    Ok(Json(PlacesListResponse {
        items,
        categories,
        total,
        simulation_mode: state.config.simulation_mode,
        maps_js_api_key,
    }))
}

#[utoipa::path(
    post,
    path = "/profiles/{id}/places/import-contacts",
    params(("id" = Uuid, Path, description = "Profile ID")),
    request_body = ImportPlacesContactsRequest,
    responses((status = 200, body = ImportPlacesContactsResponse)),
    security(("bearer_auth" = [])),
    tag = "Maps & Places"
)]
pub async fn import_places_to_contacts(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<ImportPlacesContactsRequest>,
) -> Result<Json<ImportPlacesContactsResponse>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    if req.place_ids.is_empty() {
        return Err(ApiError(AppError::Validation(
            "Select at least one discovered place to import".into(),
        )));
    }

    let target_list_id = if let Some(lid) = req.list_id {
        Some(lid)
    } else if let Some(ref lname) = req.list_name {
        let trimmed = lname.trim();
        if !trimmed.is_empty() {
            let created = crm_repo::create_contact_list(
                &state.pool,
                id,
                trimmed,
                "Imported from Google Maps & Places discovery",
                false,
                json!({}),
            )
            .await?;
            Some(created.id)
        } else {
            None
        }
    } else {
        None
    };

    let places = places_repo::get_places_by_ids(&state.pool, id, &req.place_ids).await?;
    let mut imported = 0i64;
    let mut skipped = 0i64;
    let mut contact_ids = Vec::new();
    let mut errors = Vec::new();

    for place in places {
        if let Some(existing_cid) = place.imported_contact_id {
            if let Some(lid) = target_list_id {
                let _ = crm_repo::add_contact_to_list(&state.pool, id, lid, existing_cid).await;
            }
            skipped += 1;
            contact_ids.push(existing_cid);
            continue;
        }

        let mut note_parts = vec![format!("Category: {}", place.category)];
        if let Some(ref site) = place.website {
            note_parts.push(format!("Website: {site}"));
        }
        if let Some(rating) = place.rating {
            let count = place.user_rating_count.unwrap_or(0);
            note_parts.push(format!("Google Rating: {rating:.1} ({count} reviews)"));
        }
        if let Some(ref uri) = place.google_maps_uri {
            note_parts.push(format!("Maps: {uri}"));
        }
        let notes = note_parts.join(" | ");

        let custom_fields = json!({
            "google_place_id": place.google_place_id,
            "category": place.category,
            "website": place.website,
            "google_maps_uri": place.google_maps_uri,
            "rating": place.rating,
            "user_rating_count": place.user_rating_count,
            "latitude": place.latitude,
            "longitude": place.longitude,
        });

        match crm_repo::create_contact(
            &state.pool,
            id,
            &place.name,
            place.email.as_deref(),
            place.phone.as_deref(),
            Some(&place.name),
            place.formatted_address.as_deref(),
            Some(&notes),
            "google_maps",
            custom_fields,
            req.email_opt_in,
            req.whatsapp_opt_in,
        )
        .await
        {
            Ok(contact) => {
                if let Some(lid) = target_list_id {
                    let _ = crm_repo::add_contact_to_list(&state.pool, id, lid, contact.id).await;
                }
                if req.tag_by_category {
                    if let Ok(tag) =
                        crm_repo::create_or_get_tag(&state.pool, id, &place.category, Some("#10b981"))
                            .await
                    {
                        let _ =
                            crm_repo::assign_tag_to_contact(&state.pool, id, tag.id, contact.id)
                                .await;
                    }
                }
                let _ =
                    places_repo::mark_place_imported(&state.pool, id, place.id, contact.id).await;
                imported += 1;
                contact_ids.push(contact.id);
            }
            Err(e) => {
                skipped += 1;
                errors.push(format!("{}: {}", place.name, e));
            }
        }
    }

    let _ = queue_repo::write_audit_log(
        &state.pool,
        Some(auth.user_id),
        Some(id),
        "places.imported_contacts",
        "contact",
        None,
        json!({ "imported": imported, "skipped": skipped, "list_id": target_list_id }),
        auth.ip_address.as_deref(),
    )
    .await;

    Ok(Json(ImportPlacesContactsResponse {
        imported,
        skipped,
        contact_ids,
        list_id: target_list_id,
        errors,
    }))
}

#[utoipa::path(
    delete,
    path = "/profiles/{id}/places/{place_id}",
    params(
        ("id" = Uuid, Path, description = "Profile ID"),
        ("place_id" = Uuid, Path, description = "Discovered Place ID")
    ),
    responses((status = 200, body = serde_json::Value)),
    security(("bearer_auth" = [])),
    tag = "Maps & Places"
)]
pub async fn delete_place(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, place_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Value>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    places_repo::delete_discovered_place(&state.pool, id, place_id).await?;
    Ok(Json(json!({ "deleted": true })))
}

#[utoipa::path(
    delete,
    path = "/profiles/{id}/places",
    params(("id" = Uuid, Path, description = "Profile ID")),
    responses((status = 200, body = serde_json::Value)),
    security(("bearer_auth" = [])),
    tag = "Maps & Places"
)]
pub async fn clear_places(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    auth.require_profile_access(&state, id, "operator").await?;
    let removed = places_repo::clear_discovered_places(&state.pool, id).await?;
    Ok(Json(json!({ "removed": removed })))
}
