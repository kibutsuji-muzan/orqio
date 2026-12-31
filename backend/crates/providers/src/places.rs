use async_trait::async_trait;
use once_cell::sync::Lazy;
use orqio_core::{AppError, AppResult};
use regex::Regex;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::net::IpAddr;
use std::time::Duration;
use url::Url;

static EMAIL_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\b[a-z0-9._%+-]+@[a-z0-9.-]+\.[a-z]{2,12}\b").expect("valid email regex")
});

#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct PlacesSearchRequest {
    pub query: String,
    pub category: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub radius_meters: Option<f64>,
    pub max_results: Option<u32>,
    #[serde(default = "default_true")]
    pub enrich_emails: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct DiscoveredPlaceData {
    pub google_place_id: String,
    pub name: String,
    pub category: String,
    pub primary_type: Option<String>,
    pub types: Vec<String>,
    pub formatted_address: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub website: Option<String>,
    pub google_maps_uri: Option<String>,
    pub latitude: f64,
    pub longitude: f64,
    pub rating: Option<f64>,
    pub user_rating_count: Option<i32>,
    pub business_status: Option<String>,
    pub raw_json: Value,
}

#[async_trait]
pub trait PlacesProvider: Send + Sync {
    async fn search_places(&self, req: &PlacesSearchRequest) -> AppResult<Vec<DiscoveredPlaceData>>;
    async fn test_connection(&self) -> AppResult<String>;
}

pub struct GoogleMapsPlacesProvider {
    pub api_key: String,
    pub simulation_mode: bool,
    pub http: Client,
}

impl GoogleMapsPlacesProvider {
    pub fn new(api_key: String, simulation_mode: bool) -> Self {
        let http = Client::builder()
            .timeout(Duration::from_secs(10))
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("Orqio-Automation-OS/1.0")
            .build()
            .unwrap_or_else(|_| Client::new());
        Self {
            api_key,
            simulation_mode,
            http,
        }
    }
}

pub fn categorize_place_types(primary_type: Option<&str>, types: &[String]) -> String {
    let mut candidates = Vec::new();
    if let Some(p) = primary_type {
        candidates.push(p.to_lowercase());
    }
    for t in types {
        candidates.push(t.to_lowercase());
    }

    let has_any = |keys: &[&str]| -> bool {
        candidates
            .iter()
            .any(|c| keys.iter().any(|k| c == k || c.contains(k)))
    };

    if has_any(&[
        "restaurant",
        "cafe",
        "coffee_shop",
        "bakery",
        "bar",
        "meal_takeaway",
        "fast_food",
        "bistro",
    ]) {
        return "Restaurants & Cafes".into();
    }
    if has_any(&[
        "dentist",
        "dental_clinic",
        "doctor",
        "hospital",
        "clinic",
        "pharmacy",
        "medical_lab",
        "physiotherapist",
    ]) {
        return "Healthcare & Dental".into();
    }
    if has_any(&["real_estate_agency", "moving_company", "property"]) {
        return "Real Estate & Property".into();
    }
    if has_any(&["gym", "fitness_center", "spa", "beauty_salon", "hair_care", "yoga"]) {
        return "Fitness & Wellness".into();
    }
    if has_any(&["hotel", "lodging", "resort_hotel", "motel", "guest_house"]) {
        return "Hotels & Hospitality".into();
    }
    if has_any(&[
        "lawyer",
        "accounting",
        "consultant",
        "insurance_agency",
        "marketing_agency",
        "software_company",
        "travel_agency",
        "bank",
    ]) {
        return "Professional Services".into();
    }
    if has_any(&[
        "car_dealer",
        "car_repair",
        "car_wash",
        "auto_parts_store",
        "gas_station",
    ]) {
        return "Automotive".into();
    }
    if has_any(&[
        "store",
        "shop",
        "shopping_mall",
        "supermarket",
        "clothing_store",
        "electronics_store",
        "furniture_store",
    ]) {
        return "Retail & Shopping".into();
    }
    "Other Businesses".into()
}

fn category_to_google_included_type(category: &str) -> Option<&'static str> {
    match category.trim().to_lowercase().as_str() {
        "restaurants" | "restaurants & cafes" | "restaurant" | "cafe" => Some("restaurant"),
        "healthcare" | "healthcare & dental" | "dentist" | "clinic" => Some("dentist"),
        "real_estate" | "real estate & property" | "real_estate_agency" => {
            Some("real_estate_agency")
        }
        "fitness" | "fitness & wellness" | "gym" => Some("gym"),
        "hotels" | "hotels & hospitality" | "hotel" => Some("lodging"),
        "professional" | "professional services" | "lawyer" => Some("lawyer"),
        "automotive" | "car_repair" => Some("car_repair"),
        "retail" | "retail & shopping" | "store" => Some("store"),
        _ => None,
    }
}

fn is_private_or_reserved_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_private()
                || v4.is_loopback()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_broadcast()
                || v4.is_documentation()
        }
        IpAddr::V6(v6) => {
            if let Some(mapped) = v6.to_ipv4_mapped() {
                return is_private_or_reserved_ip(IpAddr::V4(mapped));
            }
            let seg0 = v6.segments()[0];
            v6.is_loopback()
                || v6.is_unspecified()
                || (seg0 & 0xfe00) == 0xfc00 // unique local (fc00::/7)
                || (seg0 & 0xffc0) == 0xfe80 // link-local (fe80::/10)
        }
    }
}

fn is_safe_public_url(raw: &str) -> Option<Url> {
    let parsed = Url::parse(raw).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    let host = parsed.host_str()?;
    let lower = host.to_lowercase();
    if lower == "localhost"
        || lower.ends_with(".local")
        || lower.ends_with(".internal")
        || lower == "127.0.0.1"
        || lower == "::1"
    {
        return None;
    }
    if let Ok(ip) = host.parse::<IpAddr>() {
        if is_private_or_reserved_ip(ip) {
            return None;
        }
    }
    Some(parsed)
}

pub fn extract_best_email_from_html(html: &str) -> Option<String> {
    let mut best: Option<String> = None;
    for m in EMAIL_RE.find_iter(html) {
        let candidate = m.as_str().to_lowercase();
        if candidate.ends_with(".png")
            || candidate.ends_with(".jpg")
            || candidate.ends_with(".jpeg")
            || candidate.ends_with(".webp")
            || candidate.ends_with(".svg")
            || candidate.ends_with(".gif")
            || candidate.contains("example.com")
            || candidate.contains("sentry.io")
            || candidate.contains("wixpress.com")
            || candidate.contains("schema.org")
        {
            continue;
        }
        if candidate.starts_with("info@")
            || candidate.starts_with("contact@")
            || candidate.starts_with("hello@")
            || candidate.starts_with("sales@")
            || candidate.starts_with("support@")
        {
            return Some(candidate);
        }
        if best.is_none() {
            best = Some(candidate);
        }
    }
    best
}

async fn enrich_email_from_website(http: &Client, website_uri: &str) -> Option<String> {
    let url = is_safe_public_url(website_uri)?;
    let host = url.host_str()?;
    let port = url.port_or_known_default().unwrap_or(80);
    // Reject hostnames that resolve to loopback/private/link-local/metadata IPs.
    let addrs = tokio::time::timeout(
        Duration::from_secs(2),
        tokio::net::lookup_host((host, port)),
    )
    .await
    .ok()?
    .ok()?;
    let mut saw_addr = false;
    for addr in addrs {
        saw_addr = true;
        if is_private_or_reserved_ip(addr.ip()) {
            return None;
        }
    }
    if !saw_addr {
        return None;
    }
    let resp = tokio::time::timeout(
        Duration::from_secs(3),
        http.get(url).send(),
    )
    .await
    .ok()?
    .ok()?;

    if !resp.status().is_success() {
        return None;
    }
    let body = tokio::time::timeout(Duration::from_secs(2), resp.text())
        .await
        .ok()?
        .ok()?;
    let slice = if body.len() > 200_000 {
        &body[..200_000]
    } else {
        &body
    };
    extract_best_email_from_html(slice)
}

#[async_trait]
impl PlacesProvider for GoogleMapsPlacesProvider {
    async fn search_places(&self, req: &PlacesSearchRequest) -> AppResult<Vec<DiscoveredPlaceData>> {
        if req.query.trim().is_empty() {
            return Err(AppError::Validation("Search query is required".into()));
        }

        if self.simulation_mode && self.api_key.trim().is_empty() {
            return Ok(build_simulated_places(req));
        }

        if self.api_key.trim().is_empty() {
            return Err(AppError::Config(
                "Google Maps Places API key is not configured for this profile".into(),
            ));
        }

        let max_results = req.max_results.unwrap_or(15).clamp(1, 20);
        let mut body = json!({
            "textQuery": req.query.trim(),
            "maxResultCount": max_results,
        });

        if let Some(cat) = req.category.as_deref().filter(|s| !s.is_empty() && *s != "all") {
            if let Some(g_type) = category_to_google_included_type(cat) {
                body["includedType"] = json!(g_type);
            }
        }

        if let (Some(lat), Some(lng)) = (req.latitude, req.longitude) {
            body["locationBias"] = json!({
                "circle": {
                    "center": { "latitude": lat, "longitude": lng },
                    "radius": req.radius_meters.unwrap_or(10000.0).clamp(500.0, 50000.0)
                }
            });
        }

        let field_mask = [
            "places.id",
            "places.displayName",
            "places.formattedAddress",
            "places.nationalPhoneNumber",
            "places.internationalPhoneNumber",
            "places.websiteUri",
            "places.location",
            "places.types",
            "places.primaryType",
            "places.primaryTypeDisplayName",
            "places.rating",
            "places.userRatingCount",
            "places.googleMapsUri",
            "places.businessStatus",
        ]
        .join(",");

        let resp = self
            .http
            .post("https://places.googleapis.com/v1/places:searchText")
            .header("X-Goog-Api-Key", self.api_key.trim())
            .header("X-Goog-FieldMask", field_mask)
            .json(&body)
            .send()
            .await
            .map_err(|e| AppError::Provider {
                code: "google_places_network".into(),
                message: format!("Google Places API request failed: {e}"),
                permanent: false,
            })?;

        if !resp.status().is_success() {
            let status = resp.status();
            let txt = resp.text().await.unwrap_or_default();
            return Err(AppError::Provider {
                code: format!("google_places_{}", status.as_u16()),
                message: format!("Google Places API error: {txt}"),
                permanent: status.is_client_error() && status.as_u16() != 429,
            });
        }

        let payload: Value = resp.json().await.map_err(|e| AppError::Provider {
            code: "google_places_parse".into(),
            message: format!("Invalid Google Places response: {e}"),
            permanent: false,
        })?;

        let raw_places = payload
            .get("places")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();

        let mut out = Vec::with_capacity(raw_places.len());
        for p in raw_places {
            let place_id = p
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string();
            if place_id.is_empty() {
                continue;
            }
            let name = p
                .pointer("/displayName/text")
                .and_then(|v| v.as_str())
                .unwrap_or("Unnamed Business")
                .to_string();
            let primary_type = p
                .get("primaryType")
                .and_then(|v| v.as_str())
                .map(ToString::to_string);
            let types: Vec<String> = p
                .get("types")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str().map(ToString::to_string))
                        .collect()
                })
                .unwrap_or_default();
            let category = categorize_place_types(primary_type.as_deref(), &types);
            let formatted_address = p
                .get("formattedAddress")
                .and_then(|v| v.as_str())
                .map(ToString::to_string);
            let phone = p
                .get("internationalPhoneNumber")
                .or_else(|| p.get("nationalPhoneNumber"))
                .and_then(|v| v.as_str())
                .map(ToString::to_string);
            let website = p
                .get("websiteUri")
                .and_then(|v| v.as_str())
                .map(ToString::to_string);
            let google_maps_uri = p
                .get("googleMapsUri")
                .and_then(|v| v.as_str())
                .map(ToString::to_string);
            let latitude = p
                .pointer("/location/latitude")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            let longitude = p
                .pointer("/location/longitude")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            let rating = p.get("rating").and_then(|v| v.as_f64());
            let user_rating_count = p
                .get("userRatingCount")
                .and_then(|v| v.as_i64())
                .map(|n| n as i32);
            let business_status = p
                .get("businessStatus")
                .and_then(|v| v.as_str())
                .map(ToString::to_string);

            let email = if req.enrich_emails {
                if let Some(ref w) = website {
                    enrich_email_from_website(&self.http, w).await
                } else {
                    None
                }
            } else {
                None
            };

            out.push(DiscoveredPlaceData {
                google_place_id: place_id,
                name,
                category,
                primary_type,
                types,
                formatted_address,
                phone,
                email,
                website,
                google_maps_uri,
                latitude,
                longitude,
                rating,
                user_rating_count,
                business_status,
                raw_json: p,
            });
        }

        Ok(out)
    }

    async fn test_connection(&self) -> AppResult<String> {
        if self.simulation_mode && self.api_key.trim().is_empty() {
            return Ok("Simulated Google Maps Places provider active (no live API key needed in simulation mode)".into());
        }
        if self.api_key.trim().is_empty() {
            return Err(AppError::Validation(
                "Google Maps Places API key is required".into(),
            ));
        }

        let resp = self
            .http
            .post("https://places.googleapis.com/v1/places:searchText")
            .header("X-Goog-Api-Key", self.api_key.trim())
            .header("X-Goog-FieldMask", "places.id,places.displayName")
            .json(&json!({
                "textQuery": "Googleplex Mountain View",
                "maxResultCount": 1
            }))
            .send()
            .await
            .map_err(|e| AppError::Provider {
                code: "google_places_test_network".into(),
                message: e.to_string(),
                permanent: false,
            })?;

        if !resp.status().is_success() {
            let status = resp.status();
            let txt = resp.text().await.unwrap_or_default();
            return Err(AppError::Provider {
                code: format!("google_places_test_{}", status.as_u16()),
                message: format!("Google Places API rejected key: {txt}"),
                permanent: status.is_client_error(),
            });
        }

        Ok("Google Places API (New) connection verified".into())
    }
}

fn build_simulated_places(req: &PlacesSearchRequest) -> Vec<DiscoveredPlaceData> {
    let base_lat = req.latitude.unwrap_or(37.7749);
    let base_lng = req.longitude.unwrap_or(-122.4194);
    let q_slug: String = req
        .query
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(10)
        .collect::<String>()
        .to_lowercase();
    let tag = if q_slug.is_empty() {
        "local".to_string()
    } else {
        q_slug
    };

    let seeds = vec![
        (
            "sim_place_1",
            format!("Blue Bottle Roasters ({})", req.query),
            "Restaurants & Cafes",
            "coffee_shop",
            vec!["coffee_shop", "cafe", "food"],
            "66 Mint St, San Francisco, CA 94103, USA",
            "+1 415-653-3394",
            "hello@bluebottleroast.example",
            "https://bluebottleroast.example",
            0.008,
            0.006,
            4.7,
            412,
        ),
        (
            "sim_place_2",
            format!("Pacific Dental Studio ({})", req.query),
            "Healthcare & Dental",
            "dentist",
            vec!["dentist", "dental_clinic", "health"],
            "450 Sutter St Suite 1800, San Francisco, CA 94108, USA",
            "+1 415-555-0192",
            "care@pacificdentalstudio.example",
            "https://pacificdentalstudio.example",
            -0.005,
            0.011,
            4.9,
            188,
        ),
        (
            "sim_place_3",
            format!("Harborview Realty Group ({})", req.query),
            "Real Estate & Property",
            "real_estate_agency",
            vec!["real_estate_agency", "point_of_interest"],
            "201 Spear St Suite 1100, San Francisco, CA 94105, USA",
            "+1 415-555-0148",
            "listings@harborviewrealty.example",
            "https://harborviewrealty.example",
            0.012,
            -0.009,
            4.6,
            94,
        ),
        (
            "sim_place_4",
            format!("Embarcadero Athletics Club ({})", req.query),
            "Fitness & Wellness",
            "gym",
            vec!["gym", "fitness_center", "health"],
            "150 Spear St, San Francisco, CA 94105, USA",
            "+1 415-555-0177",
            "membership@embarcaderoclub.example",
            "https://embarcaderoclub.example",
            -0.010,
            -0.007,
            4.8,
            305,
        ),
        (
            "sim_place_5",
            format!("North Beach Artisan Bistro ({})", req.query),
            "Restaurants & Cafes",
            "restaurant",
            vec!["restaurant", "food", "establishment"],
            "1524 Grant Ave, San Francisco, CA 94133, USA",
            "+1 415-555-0164",
            "reservations@northbeachbistro.example",
            "https://northbeachbistro.example",
            0.016,
            0.004,
            4.5,
            629,
        ),
        (
            "sim_place_6",
            format!("Apex Legal & Advisory ({})", req.query),
            "Professional Services",
            "lawyer",
            vec!["lawyer", "accounting", "point_of_interest"],
            "555 California St Suite 2400, San Francisco, CA 94104, USA",
            "+1 415-555-0123",
            "intake@apexadvisory.example",
            "https://apexadvisory.example",
            0.004,
            -0.014,
            4.9,
            73,
        ),
    ];

    let cat_filter = req
        .category
        .as_deref()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty() && s != "all");

    seeds
        .into_iter()
        .filter(|s| {
            if let Some(ref cf) = cat_filter {
                s.2.to_lowercase().contains(cf) || s.3.to_lowercase().contains(cf)
            } else {
                true
            }
        })
        .take(req.max_results.unwrap_or(15) as usize)
        .map(|s| {
            let lat = base_lat + s.9;
            let lng = base_lng + s.10;
            DiscoveredPlaceData {
                google_place_id: format!("{}_{}", s.0, tag),
                name: s.1,
                category: s.2.into(),
                primary_type: Some(s.3.into()),
                types: s.4.into_iter().map(ToString::to_string).collect(),
                formatted_address: Some(s.5.into()),
                phone: Some(s.6.into()),
                email: if req.enrich_emails {
                    Some(s.7.into())
                } else {
                    None
                },
                website: Some(s.8.into()),
                google_maps_uri: Some(format!("https://maps.google.com/?q={lat},{lng}")),
                latitude: lat,
                longitude: lng,
                rating: Some(s.11),
                user_rating_count: Some(s.12),
                business_status: Some("OPERATIONAL".into()),
                raw_json: json!({ "simulated": true, "query": req.query }),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_categorize_place_types() {
        assert_eq!(
            categorize_place_types(Some("coffee_shop"), &["cafe".into()]),
            "Restaurants & Cafes"
        );
        assert_eq!(
            categorize_place_types(Some("dental_clinic"), &[]),
            "Healthcare & Dental"
        );
        assert_eq!(
            categorize_place_types(Some("real_estate_agency"), &[]),
            "Real Estate & Property"
        );
    }

    #[test]
    fn test_extract_email_from_html() {
        let html = r#"
            <html><body>
              <img src="logo@2x.png" />
              <a href="mailto:hello@artisanbakery.com">Email Us</a>
            </body></html>
        "#;
        assert_eq!(
            extract_best_email_from_html(html),
            Some("hello@artisanbakery.com".into())
        );
    }

    #[test]
    fn test_is_private_or_reserved_ip() {
        for blocked in [
            "127.0.0.1",
            "10.0.0.1",
            "169.254.169.254",
            "192.168.1.5",
            "::1",
            "::ffff:127.0.0.1",
            "::ffff:169.254.169.254",
            "fc00::1",
            "fe80::1",
        ] {
            assert!(
                is_private_or_reserved_ip(blocked.parse().unwrap()),
                "expected blocked: {blocked}"
            );
        }
        assert!(!is_private_or_reserved_ip("93.184.216.34".parse().unwrap()));
    }
}
