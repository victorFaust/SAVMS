//! Server-side sessions. The browser holds an opaque random token in an HTTP-only cookie;
//! only its SHA-256 digest is stored.

use axum_extra::extract::cookie::{Cookie, SameSite};
use chrono::{DateTime, Duration, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use crate::crypto::{new_token, token_hash};
use crate::db::new_id;

pub const COOKIE: &str = "savms_session";
pub const ABSOLUTE_TTL_HOURS: i64 = 12;
pub const IDLE_TTL_MINUTES: i64 = 120;

#[derive(sqlx::FromRow, Clone, Debug)]
pub struct SessionRow {
    pub id: Uuid,
    pub user_id: Uuid,
    pub tenant_id: Option<Uuid>,
    pub mfa_verified: bool,
    pub expires_at: DateTime<Utc>,
}

pub async fn create<'e, E>(
    db: E,
    user_id: Uuid,
    tenant_id: Option<Uuid>,
    mfa_verified: bool,
) -> sqlx::Result<String>
where
    E: sqlx::PgExecutor<'e>,
{
    let token = new_token();
    sqlx::query(
        "insert into sessions (id, token_hash, user_id, tenant_id, mfa_verified, expires_at)
         values ($1, $2, $3, $4, $5, $6)",
    )
    .bind(new_id())
    .bind(token_hash(&token))
    .bind(user_id)
    .bind(tenant_id)
    .bind(mfa_verified)
    .bind(Utc::now() + Duration::hours(ABSOLUTE_TTL_HOURS))
    .execute(db)
    .await?;
    Ok(token)
}

/// Looks up a live session (not revoked, not expired, not idle) and touches it.
pub async fn lookup(pool: &PgPool, token: &str) -> sqlx::Result<Option<SessionRow>> {
    sqlx::query_as(
        "update sessions set last_seen_at = now()
         where token_hash = $1 and revoked_at is null and expires_at > now()
           and last_seen_at > now() - make_interval(mins => $2)
         returning id, user_id, tenant_id, mfa_verified, expires_at",
    )
    .bind(token_hash(token))
    .bind(IDLE_TTL_MINUTES as i32)
    .fetch_optional(pool)
    .await
}

pub async fn revoke<'e, E: sqlx::PgExecutor<'e>>(db: E, session_id: Uuid) -> sqlx::Result<()> {
    sqlx::query("update sessions set revoked_at = now() where id = $1 and revoked_at is null")
        .bind(session_id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn revoke_all_for_user<'e, E: sqlx::PgExecutor<'e>>(
    db: E,
    user_id: Uuid,
) -> sqlx::Result<()> {
    sqlx::query("update sessions set revoked_at = now() where user_id = $1 and revoked_at is null")
        .bind(user_id)
        .execute(db)
        .await?;
    Ok(())
}

pub fn cookie(token: String, secure: bool) -> Cookie<'static> {
    Cookie::build((COOKIE, token))
        .http_only(true)
        .secure(secure)
        .same_site(SameSite::Lax)
        .path("/")
        .max_age(time_duration(ABSOLUTE_TTL_HOURS * 3600))
        .build()
}

pub fn removal_cookie(secure: bool) -> Cookie<'static> {
    Cookie::build((COOKIE, ""))
        .http_only(true)
        .secure(secure)
        .same_site(SameSite::Lax)
        .path("/")
        .max_age(time_duration(0))
        .build()
}

fn time_duration(secs: i64) -> time::Duration {
    time::Duration::seconds(secs)
}
