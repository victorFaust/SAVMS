//! Request authentication. Handlers declare what they need by extractor type:
//!
//! - [`PendingSession`]: any live session, even one still waiting for its MFA code.
//! - [`AuthUserAllowEnrolment`]: MFA passed, but a privileged user may not have enrolled yet
//!   (used by `/me` and MFA enrolment so the UI can force enrolment).
//! - [`AuthUser`]: fully authenticated, tenant selected, MFA requirements met.

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum_extra::extract::CookieJar;
use uuid::Uuid;

use super::session::{self, SessionRow};
use crate::authz::{Grant, Permissions, Scope};
use crate::db;
use crate::error::AppError;
use crate::AppState;

#[derive(Clone, Debug)]
pub struct PendingSession(pub SessionRow);

#[derive(Clone, Debug)]
pub struct AuthUser {
    pub session_id: Uuid,
    pub user_id: Uuid,
    pub tenant_id: Uuid,
    pub perms: Permissions,
    pub privileged: bool,
    pub mfa_enabled: bool,
}

#[derive(Clone, Debug)]
pub struct AuthUserAllowEnrolment(pub AuthUser);

impl AuthUser {
    pub fn mfa_enrolment_required(&self) -> bool {
        self.privileged && !self.mfa_enabled
    }
}

async fn session_from_parts(parts: &mut Parts, state: &AppState) -> Result<SessionRow, AppError> {
    let jar = CookieJar::from_headers(&parts.headers);
    let token = jar
        .get(session::COOKIE)
        .map(|c| c.value().to_string())
        .ok_or(AppError::Unauthorized("unauthenticated"))?;
    session::lookup(&state.db, &token)
        .await?
        .ok_or(AppError::Unauthorized("unauthenticated"))
}

impl FromRequestParts<AppState> for PendingSession {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        if let Some(s) = parts.extensions.get::<PendingSession>() {
            return Ok(s.clone());
        }
        let s = PendingSession(session_from_parts(parts, state).await?);
        parts.extensions.insert(s.clone());
        Ok(s)
    }
}

#[derive(sqlx::FromRow)]
struct GrantRow {
    permission: String,
    scope_type: String,
    scope_id: Option<Uuid>,
    privileged: bool,
}

async fn resolve(parts: &mut Parts, state: &AppState) -> Result<AuthUser, AppError> {
    if let Some(u) = parts.extensions.get::<AuthUser>() {
        return Ok(u.clone());
    }
    let PendingSession(s) = PendingSession::from_request_parts(parts, state).await?;
    if !s.mfa_verified {
        return Err(AppError::Unauthorized("mfa_required"));
    }
    let tenant_id = s
        .tenant_id
        .ok_or(AppError::Forbidden("no_tenant_selected"))?;

    let (status, mfa_enabled): (String, bool) =
        sqlx::query_as("select status, mfa_enabled_at is not null from users where id = $1")
            .bind(s.user_id)
            .fetch_one(&state.db)
            .await?;
    if status != "active" {
        return Err(AppError::Unauthorized("unauthenticated"));
    }

    let mut tx = db::tenant_tx(&state.db, tenant_id, Some(s.user_id)).await?;
    let member: Option<String> = sqlx::query_scalar(
        "select status from tenant_memberships where tenant_id = $1 and user_id = $2",
    )
    .bind(tenant_id)
    .bind(s.user_id)
    .fetch_optional(&mut *tx)
    .await?;
    if member.as_deref() != Some("active") {
        return Err(AppError::Forbidden("membership_inactive"));
    }
    let rows: Vec<GrantRow> = sqlx::query_as(
        "select rp.permission, ra.scope_type, ra.scope_id, r.privileged
         from role_assignments ra
         join roles r on r.id = ra.role_id
         join role_permissions rp on rp.role_id = r.id
         where ra.tenant_id = $1 and ra.user_id = $2",
    )
    .bind(tenant_id)
    .bind(s.user_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let privileged = rows.iter().any(|r| r.privileged);
    let grants = rows
        .into_iter()
        .filter_map(|r| {
            Scope::from_parts(&r.scope_type, r.scope_id).map(|scope| Grant {
                permission: r.permission,
                scope,
            })
        })
        .collect();

    let user = AuthUser {
        session_id: s.id,
        user_id: s.user_id,
        tenant_id,
        perms: Permissions { grants },
        privileged,
        mfa_enabled,
    };
    parts.extensions.insert(user.clone());
    Ok(user)
}

impl FromRequestParts<AppState> for AuthUserAllowEnrolment {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        resolve(parts, state).await.map(AuthUserAllowEnrolment)
    }
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let u = resolve(parts, state).await?;
        if u.mfa_enrolment_required() {
            return Err(AppError::Forbidden("mfa_enrolment_required"));
        }
        Ok(u)
    }
}
