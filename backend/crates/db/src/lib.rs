pub mod auth_repo;
pub mod automation_repo;
pub mod campaign_repo;
pub mod crm_repo;
pub mod integration_repo;
pub mod places_repo;
pub mod profile_repo;
pub mod queue_repo;
pub mod template_repo;

use orqio_core::{AppError, AppResult};
use sqlx::{postgres::PgPoolOptions, PgPool, Postgres, Transaction};
use std::time::Duration;
use uuid::Uuid;

pub async fn create_pool(database_url: &str) -> AppResult<PgPool> {
    PgPoolOptions::new()
        .max_connections(20)
        .acquire_timeout(Duration::from_secs(10))
        .connect(database_url)
        .await
        .map_err(|e| AppError::Database(format!("Failed to connect to PostgreSQL: {e}")))
}

pub async fn run_migrations(pool: &PgPool) -> AppResult<()> {
    sqlx::migrate!("../../migrations")
        .run(pool)
        .await
        .map_err(|e| AppError::Database(format!("Failed to run migrations: {e}")))
}

pub async fn begin_profile_tx<'a>(
    pool: &'a PgPool,
    profile_id: Uuid,
) -> AppResult<Transaction<'a, Postgres>> {
    let mut tx = pool
        .begin()
        .await
        .map_err(|e| AppError::Database(e.to_string()))?;
    sqlx::query("SELECT set_config('app.current_profile_id', $1, true), set_config('app.bypass_rls', 'false', true)")
        .bind(profile_id.to_string())
        .execute(&mut *tx)
        .await
        .map_err(|e| AppError::Database(e.to_string()))?;
    Ok(tx)
}

pub async fn begin_admin_tx<'a>(pool: &'a PgPool) -> AppResult<Transaction<'a, Postgres>> {
    let mut tx = pool
        .begin()
        .await
        .map_err(|e| AppError::Database(e.to_string()))?;
    sqlx::query("SELECT set_config('app.bypass_rls', 'true', true)")
        .execute(&mut *tx)
        .await
        .map_err(|e| AppError::Database(e.to_string()))?;
    Ok(tx)
}

pub fn map_db_err(err: sqlx::Error) -> AppError {
    match &err {
        sqlx::Error::RowNotFound => AppError::NotFound("Record not found".into()),
        sqlx::Error::Database(db_err) => {
            if db_err.code().as_deref() == Some("23505") {
                AppError::Conflict(format!("Duplicate record: {}", db_err.message()))
            } else if db_err.code().as_deref() == Some("23503") {
                AppError::Validation(format!("Invalid reference: {}", db_err.message()))
            } else {
                AppError::Database(db_err.message().to_string())
            }
        }
        _ => AppError::Database(err.to_string()),
    }
}
