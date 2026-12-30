use crate::{begin_profile_tx, map_db_err};
use chrono::{DateTime, Utc};
use orqio_core::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaceUpsertInput {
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

#[derive(Debug, Clone, FromRow, Serialize, Deserialize, ToSchema)]
pub struct DiscoveredPlaceDto {
    pub id: Uuid,
    pub profile_id: Uuid,
    pub google_place_id: String,
    pub name: String,
    pub category: String,
    pub primary_type: Option<String>,
    pub types_json: Value,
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
    pub source_query: String,
    pub imported_contact_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize, ToSchema)]
pub struct PlaceCategoryCountDto {
    pub category: String,
    pub count: i64,
}

const SELECT_PLACE_COLS: &str = r#"
    id, profile_id, google_place_id, name, category, primary_type, types_json,
    formatted_address, phone, email, website, google_maps_uri, latitude, longitude,
    rating, user_rating_count, business_status, source_query, imported_contact_id,
    created_at, updated_at
"#;

pub async fn upsert_discovered_places(
    pool: &PgPool,
    profile_id: Uuid,
    source_query: &str,
    places: &[PlaceUpsertInput],
) -> AppResult<Vec<DiscoveredPlaceDto>> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let mut out = Vec::with_capacity(places.len());

    for place in places {
        let types_val = json!(place.types);
        let row = sqlx::query_as::<_, DiscoveredPlaceDto>(&format!(
            r#"
            INSERT INTO discovered_places (
                profile_id, google_place_id, name, category, primary_type, types_json,
                formatted_address, phone, email, website, google_maps_uri,
                latitude, longitude, rating, user_rating_count, business_status,
                source_query, raw_json
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18)
            ON CONFLICT (profile_id, google_place_id) DO UPDATE
            SET name = EXCLUDED.name,
                category = EXCLUDED.category,
                primary_type = COALESCE(EXCLUDED.primary_type, discovered_places.primary_type),
                types_json = EXCLUDED.types_json,
                formatted_address = COALESCE(EXCLUDED.formatted_address, discovered_places.formatted_address),
                phone = COALESCE(EXCLUDED.phone, discovered_places.phone),
                email = COALESCE(EXCLUDED.email, discovered_places.email),
                website = COALESCE(EXCLUDED.website, discovered_places.website),
                google_maps_uri = COALESCE(EXCLUDED.google_maps_uri, discovered_places.google_maps_uri),
                latitude = EXCLUDED.latitude,
                longitude = EXCLUDED.longitude,
                rating = COALESCE(EXCLUDED.rating, discovered_places.rating),
                user_rating_count = COALESCE(EXCLUDED.user_rating_count, discovered_places.user_rating_count),
                business_status = COALESCE(EXCLUDED.business_status, discovered_places.business_status),
                source_query = EXCLUDED.source_query,
                raw_json = EXCLUDED.raw_json
            RETURNING {SELECT_PLACE_COLS}
            "#
        ))
        .bind(profile_id)
        .bind(&place.google_place_id)
        .bind(&place.name)
        .bind(&place.category)
        .bind(&place.primary_type)
        .bind(types_val)
        .bind(&place.formatted_address)
        .bind(&place.phone)
        .bind(&place.email)
        .bind(&place.website)
        .bind(&place.google_maps_uri)
        .bind(place.latitude)
        .bind(place.longitude)
        .bind(place.rating)
        .bind(place.user_rating_count)
        .bind(&place.business_status)
        .bind(source_query)
        .bind(&place.raw_json)
        .fetch_one(&mut *tx)
        .await
        .map_err(map_db_err)?;

        out.push(row);
    }

    tx.commit().await.map_err(map_db_err)?;
    Ok(out)
}

pub async fn list_discovered_places(
    pool: &PgPool,
    profile_id: Uuid,
    category: Option<&str>,
    search: Option<&str>,
    imported_filter: Option<&str>,
    limit: i64,
    offset: i64,
) -> AppResult<(Vec<DiscoveredPlaceDto>, Vec<PlaceCategoryCountDto>, i64)> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let cat_filter = category
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("all"));
    let search_like = search
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", s.to_lowercase()));
    let imp_filter = imported_filter.map(str::trim).filter(|s| !s.is_empty());

    let rows = sqlx::query_as::<_, DiscoveredPlaceDto>(&format!(
        r#"
        SELECT {SELECT_PLACE_COLS}
        FROM discovered_places
        WHERE profile_id = $1
          AND ($2::text IS NULL OR category = $2)
          AND ($3::text IS NULL OR (
              LOWER(name) LIKE $3
              OR LOWER(COALESCE(formatted_address, '')) LIKE $3
              OR LOWER(COALESCE(phone, '')) LIKE $3
              OR LOWER(COALESCE(email, '')) LIKE $3
              OR LOWER(COALESCE(website, '')) LIKE $3
              OR LOWER(category) LIKE $3
          ))
          AND (
              $4::text IS NULL
              OR ($4 = 'imported' AND imported_contact_id IS NOT NULL)
              OR ($4 = 'unimported' AND imported_contact_id IS NULL)
              OR $4 = 'all'
          )
        ORDER BY updated_at DESC, name ASC
        LIMIT $5 OFFSET $6
        "#
    ))
    .bind(profile_id)
    .bind(cat_filter)
    .bind(&search_like)
    .bind(imp_filter)
    .bind(limit.clamp(1, 200))
    .bind(offset.max(0))
    .fetch_all(&mut *tx)
    .await
    .map_err(map_db_err)?;

    let total: (i64,) = sqlx::query_as(
        r#"
        SELECT COUNT(*)
        FROM discovered_places
        WHERE profile_id = $1
          AND ($2::text IS NULL OR category = $2)
          AND ($3::text IS NULL OR (
              LOWER(name) LIKE $3
              OR LOWER(COALESCE(formatted_address, '')) LIKE $3
              OR LOWER(COALESCE(phone, '')) LIKE $3
              OR LOWER(COALESCE(email, '')) LIKE $3
              OR LOWER(COALESCE(website, '')) LIKE $3
              OR LOWER(category) LIKE $3
          ))
          AND (
              $4::text IS NULL
              OR ($4 = 'imported' AND imported_contact_id IS NOT NULL)
              OR ($4 = 'unimported' AND imported_contact_id IS NULL)
              OR $4 = 'all'
          )
        "#,
    )
    .bind(profile_id)
    .bind(cat_filter)
    .bind(&search_like)
    .bind(imp_filter)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_db_err)?;

    let categories = sqlx::query_as::<_, PlaceCategoryCountDto>(
        r#"
        SELECT category, COUNT(*)::bigint AS count
        FROM discovered_places
        WHERE profile_id = $1
          AND ($2::text IS NULL OR (
              LOWER(name) LIKE $2
              OR LOWER(COALESCE(formatted_address, '')) LIKE $2
              OR LOWER(COALESCE(phone, '')) LIKE $2
              OR LOWER(COALESCE(email, '')) LIKE $2
              OR LOWER(COALESCE(website, '')) LIKE $2
              OR LOWER(category) LIKE $2
          ))
        GROUP BY category
        ORDER BY count DESC, category ASC
        "#,
    )
    .bind(profile_id)
    .bind(&search_like)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_db_err)?;

    tx.commit().await.map_err(map_db_err)?;
    Ok((rows, categories, total.0))
}

pub async fn get_places_by_ids(
    pool: &PgPool,
    profile_id: Uuid,
    place_ids: &[Uuid],
) -> AppResult<Vec<DiscoveredPlaceDto>> {
    if place_ids.is_empty() {
        return Ok(vec![]);
    }
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let rows = sqlx::query_as::<_, DiscoveredPlaceDto>(&format!(
        r#"
        SELECT {SELECT_PLACE_COLS}
        FROM discovered_places
        WHERE profile_id = $1 AND id = ANY($2)
        "#
    ))
    .bind(profile_id)
    .bind(place_ids)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(rows)
}

pub async fn mark_place_imported(
    pool: &PgPool,
    profile_id: Uuid,
    place_id: Uuid,
    contact_id: Uuid,
) -> AppResult<()> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    sqlx::query(
        r#"
        UPDATE discovered_places
        SET imported_contact_id = $3
        WHERE profile_id = $1 AND id = $2
        "#,
    )
    .bind(profile_id)
    .bind(place_id)
    .bind(contact_id)
    .execute(&mut *tx)
    .await
    .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(())
}

pub async fn delete_discovered_place(
    pool: &PgPool,
    profile_id: Uuid,
    place_id: Uuid,
) -> AppResult<()> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let res = sqlx::query("DELETE FROM discovered_places WHERE profile_id = $1 AND id = $2")
        .bind(profile_id)
        .bind(place_id)
        .execute(&mut *tx)
        .await
        .map_err(map_db_err)?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("Discovered place not found".into()));
    }
    tx.commit().await.map_err(map_db_err)?;
    Ok(())
}

pub async fn clear_discovered_places(pool: &PgPool, profile_id: Uuid) -> AppResult<i64> {
    let mut tx = begin_profile_tx(pool, profile_id).await?;
    let res = sqlx::query("DELETE FROM discovered_places WHERE profile_id = $1")
        .bind(profile_id)
        .execute(&mut *tx)
        .await
        .map_err(map_db_err)?;
    tx.commit().await.map_err(map_db_err)?;
    Ok(res.rows_affected() as i64)
}
