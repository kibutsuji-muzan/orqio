use crate::map_db_err;
use chrono::{DateTime, Utc};
use orqio_core::{models::UserSummary, AppError, AppResult};
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

#[derive(Debug, Clone, FromRow)]
pub struct UserRow {
    pub id: Uuid,
    pub email: String,
    pub full_name: String,
    pub password_hash: String,
    pub global_role: String,
    pub is_active: bool,
    pub last_login_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

impl From<UserRow> for UserSummary {
    fn from(r: UserRow) -> Self {
        Self {
            id: r.id,
            email: r.email,
            full_name: r.full_name,
            global_role: r.global_role,
            is_active: r.is_active,
            last_login_at: r.last_login_at,
            created_at: r.created_at,
        }
    }
}

#[derive(Debug, Clone, FromRow)]
pub struct RefreshTokenRow {
    pub id: Uuid,
    pub user_id: Uuid,
    pub token_hash: String,
    pub family_id: Uuid,
    pub expires_at: DateTime<Utc>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub replaced_by_token_id: Option<Uuid>,
}

pub async fn count_users(pool: &PgPool) -> AppResult<i64> {
    let count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users")
        .fetch_one(pool)
        .await
        .map_err(map_db_err)?;
    Ok(count.0)
}

pub async fn create_user(
    pool: &PgPool,
    email: &str,
    full_name: &str,
    password_hash: &str,
    global_role: &str,
) -> AppResult<UserRow> {
    let normalized = email.trim().to_lowercase();
    sqlx::query_as::<_, UserRow>(
        r#"
        INSERT INTO users (email, full_name, password_hash, global_role)
        VALUES ($1, $2, $3, $4)
        RETURNING id, email, full_name, password_hash, global_role, is_active, last_login_at, created_at
        "#,
    )
    .bind(normalized)
    .bind(full_name.trim())
    .bind(password_hash)
    .bind(global_role)
    .fetch_one(pool)
    .await
    .map_err(map_db_err)
}

pub async fn find_user_by_email(pool: &PgPool, email: &str) -> AppResult<Option<UserRow>> {
    sqlx::query_as::<_, UserRow>(
        "SELECT id, email, full_name, password_hash, global_role, is_active, last_login_at, created_at FROM users WHERE email = $1",
    )
    .bind(email.trim().to_lowercase())
    .fetch_optional(pool)
    .await
    .map_err(map_db_err)
}

pub async fn find_user_by_id(pool: &PgPool, user_id: Uuid) -> AppResult<UserRow> {
    sqlx::query_as::<_, UserRow>(
        "SELECT id, email, full_name, password_hash, global_role, is_active, last_login_at, created_at FROM users WHERE id = $1",
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await
    .map_err(map_db_err)?
    .ok_or_else(|| AppError::NotFound("User not found".into()))
}

pub async fn list_users(pool: &PgPool) -> AppResult<Vec<UserRow>> {
    sqlx::query_as::<_, UserRow>(
        "SELECT id, email, full_name, password_hash, global_role, is_active, last_login_at, created_at FROM users ORDER BY created_at DESC",
    )
    .fetch_all(pool)
    .await
    .map_err(map_db_err)
}

pub async fn update_user_status_role(
    pool: &PgPool,
    user_id: Uuid,
    full_name: Option<&str>,
    global_role: Option<&str>,
    is_active: Option<bool>,
) -> AppResult<UserRow> {
    sqlx::query_as::<_, UserRow>(
        r#"
        UPDATE users
        SET full_name = COALESCE($2, full_name),
            global_role = COALESCE($3, global_role),
            is_active = COALESCE($4, is_active)
        WHERE id = $1
        RETURNING id, email, full_name, password_hash, global_role, is_active, last_login_at, created_at
        "#,
    )
    .bind(user_id)
    .bind(full_name)
    .bind(global_role)
    .bind(is_active)
    .fetch_optional(pool)
    .await
    .map_err(map_db_err)?
    .ok_or_else(|| AppError::NotFound("User not found".into()))
}

pub async fn update_last_login(pool: &PgPool, user_id: Uuid) -> AppResult<()> {
    sqlx::query("UPDATE users SET last_login_at = NOW() WHERE id = $1")
        .bind(user_id)
        .execute(pool)
        .await
        .map_err(map_db_err)?;
    Ok(())
}

pub async fn store_refresh_token(
    pool: &PgPool,
    id: Uuid,
    user_id: Uuid,
    token_hash: &str,
    family_id: Uuid,
    expires_at: DateTime<Utc>,
    user_agent: Option<&str>,
    ip_address: Option<&str>,
) -> AppResult<()> {
    sqlx::query(
        r#"
        INSERT INTO refresh_tokens (id, user_id, token_hash, family_id, expires_at, user_agent, ip_address)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
    )
    .bind(id)
    .bind(user_id)
    .bind(token_hash)
    .bind(family_id)
    .bind(expires_at)
    .bind(user_agent)
    .bind(ip_address)
    .execute(pool)
    .await
    .map_err(map_db_err)?;
    Ok(())
}

pub async fn find_refresh_token_by_hash(
    pool: &PgPool,
    token_hash: &str,
) -> AppResult<Option<RefreshTokenRow>> {
    sqlx::query_as::<_, RefreshTokenRow>(
        r#"
        SELECT id, user_id, token_hash, family_id, expires_at, revoked_at, replaced_by_token_id
        FROM refresh_tokens
        WHERE token_hash = $1
        "#,
    )
    .bind(token_hash)
    .fetch_optional(pool)
    .await
    .map_err(map_db_err)
}

pub async fn rotate_refresh_token(
    pool: &PgPool,
    old_id: Uuid,
    new_id: Uuid,
    user_id: Uuid,
    new_token_hash: &str,
    family_id: Uuid,
    expires_at: DateTime<Utc>,
) -> AppResult<()> {
    let mut tx = pool.begin().await.map_err(map_db_err)?;
    sqlx::query(
        r#"
        INSERT INTO refresh_tokens (id, user_id, token_hash, family_id, expires_at)
        VALUES ($1, $2, $3, $4, $5)
        "#,
    )
    .bind(new_id)
    .bind(user_id)
    .bind(new_token_hash)
    .bind(family_id)
    .bind(expires_at)
    .execute(&mut *tx)
    .await
    .map_err(map_db_err)?;

    sqlx::query("UPDATE refresh_tokens SET revoked_at = NOW(), replaced_by_token_id = $2 WHERE id = $1")
        .bind(old_id)
        .bind(new_id)
        .execute(&mut *tx)
        .await
        .map_err(map_db_err)?;

    tx.commit().await.map_err(map_db_err)?;
    Ok(())
}

pub async fn revoke_refresh_family(pool: &PgPool, family_id: Uuid) -> AppResult<()> {
    sqlx::query("UPDATE refresh_tokens SET revoked_at = COALESCE(revoked_at, NOW()) WHERE family_id = $1")
        .bind(family_id)
        .execute(pool)
        .await
        .map_err(map_db_err)?;
    Ok(())
}

pub async fn create_password_reset_token(
    pool: &PgPool,
    user_id: Uuid,
    token_hash: &str,
    expires_at: DateTime<Utc>,
) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO password_reset_tokens (user_id, token_hash, expires_at) VALUES ($1, $2, $3)",
    )
    .bind(user_id)
    .bind(token_hash)
    .bind(expires_at)
    .execute(pool)
    .await
    .map_err(map_db_err)?;
    Ok(())
}

pub async fn consume_password_reset_token(
    pool: &PgPool,
    token_hash: &str,
    new_password_hash: &str,
) -> AppResult<()> {
    let mut tx = pool.begin().await.map_err(map_db_err)?;
    let row: Option<(Uuid, Uuid)> = sqlx::query_as(
        r#"
        UPDATE password_reset_tokens
        SET used_at = NOW()
        WHERE token_hash = $1 AND used_at IS NULL AND expires_at > NOW()
        RETURNING id, user_id
        "#,
    )
    .bind(token_hash)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_db_err)?;

    let (_, user_id) = row.ok_or_else(|| {
        AppError::Validation("Password reset token is invalid or has expired".into())
    })?;

    sqlx::query("UPDATE users SET password_hash = $2 WHERE id = $1")
        .bind(user_id)
        .bind(new_password_hash)
        .execute(&mut *tx)
        .await
        .map_err(map_db_err)?;

    sqlx::query("UPDATE refresh_tokens SET revoked_at = COALESCE(revoked_at, NOW()) WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(map_db_err)?;

    tx.commit().await.map_err(map_db_err)?;
    Ok(())
}

pub async fn create_oauth_state(
    pool: &PgPool,
    state_token: &str,
    profile_id: Uuid,
    user_id: Uuid,
    provider: &str,
    redirect_after: Option<&str>,
    expires_at: DateTime<Utc>,
) -> AppResult<()> {
    sqlx::query(
        r#"
        INSERT INTO oauth_states (state_token, profile_id, user_id, provider, redirect_after, expires_at)
        VALUES ($1, $2, $3, $4, $5, $6)
        "#,
    )
    .bind(state_token)
    .bind(profile_id)
    .bind(user_id)
    .bind(provider)
    .bind(redirect_after)
    .bind(expires_at)
    .execute(pool)
    .await
    .map_err(map_db_err)?;
    Ok(())
}

#[derive(Debug, Clone, FromRow)]
pub struct OAuthStateRow {
    pub profile_id: Uuid,
    pub user_id: Uuid,
    pub provider: String,
    pub redirect_after: Option<String>,
}

pub async fn consume_oauth_state(pool: &PgPool, state_token: &str) -> AppResult<OAuthStateRow> {
    sqlx::query_as::<_, OAuthStateRow>(
        r#"
        UPDATE oauth_states
        SET consumed_at = NOW()
        WHERE state_token = $1 AND consumed_at IS NULL AND expires_at > NOW()
        RETURNING profile_id, user_id, provider, redirect_after
        "#,
    )
    .bind(state_token)
    .fetch_optional(pool)
    .await
    .map_err(map_db_err)?
    .ok_or_else(|| AppError::Validation("Invalid or expired OAuth state token".into()))
}
