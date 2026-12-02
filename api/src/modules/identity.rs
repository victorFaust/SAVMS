//! Identity: login, sessions, MFA, password reset, `/me`, invitations, users and roles.

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use axum_extra::extract::CookieJar;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;
use uuid::Uuid;

use super::validate;
use crate::audit::{self, AuditEvent};
use crate::auth::session;
use crate::auth::{mfa, AuthUser, AuthUserAllowEnrolment, PendingSession};
use crate::authz::{Grant, Scope};
use crate::crypto;
use crate::db::{self, new_id};
use crate::email::{EmailMessage, Template};
use crate::error::{AppError, AppResult};
use crate::outbox::{self, Message};
use crate::pagination::{self, Page, PageParams};
use crate::AppState;

const MAX_FAILED_LOGINS: i32 = 5;
const LOCKOUT_MINUTES: i64 = 15;
const INVITATION_DAYS: i64 = 7;

/// Endpoints that get the strict per-IP rate limit.
pub fn public_router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(login))
        .routes(routes!(verify_mfa))
        .routes(routes!(forgot_password))
        .routes(routes!(reset_password))
        .routes(routes!(get_invitation))
        .routes(routes!(accept_invitation))
}

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(logout))
        .routes(routes!(switch_tenant))
        .routes(routes!(start_mfa_enrolment))
        .routes(routes!(confirm_mfa_enrolment))
        .routes(routes!(me))
        .routes(routes!(list_users))
        .routes(routes!(invite_user))
        .routes(routes!(deactivate_user))
        .routes(routes!(list_roles))
}

// ------------------------------------------------------------------ helpers

fn with_session(jar: CookieJar, token: String, state: &AppState) -> CookieJar {
    jar.add(session::cookie(token, state.config.cookie_secure))
}

async fn first_active_tenant(state: &AppState, user_id: Uuid) -> sqlx::Result<Option<Uuid>> {
    let mut tx = db::user_tx(&state.db, user_id).await?;
    let t = sqlx::query_scalar(
        "select tenant_id from tenant_memberships
         where user_id = $1 and status = 'active' order by created_at limit 1",
    )
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(t)
}

// ------------------------------------------------------------------ login / logout

#[derive(Deserialize, ToSchema)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Serialize, ToSchema)]
pub struct LoginResponse {
    /// True when the user must now submit a TOTP or recovery code to `/auth/mfa/verify`.
    pub mfa_required: bool,
}

#[derive(sqlx::FromRow)]
struct LoginUser {
    id: Uuid,
    password_hash: Option<String>,
    status: String,
    locked_until: Option<DateTime<Utc>>,
    mfa_enabled: bool,
}

#[utoipa::path(post, path = "/auth/login", tag = "auth", request_body = LoginRequest,
    responses((status = 200, body = LoginResponse), (status = 401, body = crate::error::Problem)))]
async fn login(
    State(state): State<AppState>,
    jar: CookieJar,
    Json(req): Json<LoginRequest>,
) -> AppResult<(CookieJar, Json<LoginResponse>)> {
    let email = req.email.trim().to_lowercase();
    let user: Option<LoginUser> = sqlx::query_as(
        "select id, password_hash, status, locked_until, mfa_enabled_at is not null as mfa_enabled
         from users where email = $1",
    )
    .bind(&email)
    .fetch_optional(&state.db)
    .await?;

    let Some(user) = user.filter(|u| u.status == "active" && u.password_hash.is_some()) else {
        crypto::dummy_verify(&req.password);
        return Err(AppError::Unauthorized("invalid_credentials"));
    };
    if user.locked_until.is_some_and(|t| t > Utc::now()) {
        return Err(AppError::Unauthorized("account_locked"));
    }
    if !crypto::verify_password(
        &req.password,
        user.password_hash.as_deref().unwrap_or_default(),
    ) {
        sqlx::query(
            "update users set failed_logins = failed_logins + 1,
                    locked_until = case when failed_logins + 1 >= $2 then now() + make_interval(mins => $3) end
             where id = $1",
        )
        .bind(user.id)
        .bind(MAX_FAILED_LOGINS)
        .bind(LOCKOUT_MINUTES as i32)
        .execute(&state.db)
        .await?;
        return Err(AppError::Unauthorized("invalid_credentials"));
    }
    sqlx::query("update users set failed_logins = 0, locked_until = null where id = $1")
        .bind(user.id)
        .execute(&state.db)
        .await?;

    let tenant = first_active_tenant(&state, user.id).await?;
    let token = session::create(&state.db, user.id, tenant, !user.mfa_enabled).await?;
    Ok((
        with_session(jar, token, &state),
        Json(LoginResponse {
            mfa_required: user.mfa_enabled,
        }),
    ))
}

#[utoipa::path(post, path = "/auth/logout", tag = "auth", responses((status = 204)))]
async fn logout(
    State(state): State<AppState>,
    PendingSession(s): PendingSession,
    jar: CookieJar,
) -> AppResult<(CookieJar, StatusCode)> {
    session::revoke(&state.db, s.id).await?;
    Ok((
        jar.add(session::removal_cookie(state.config.cookie_secure)),
        StatusCode::NO_CONTENT,
    ))
}

#[derive(Deserialize, ToSchema)]
pub struct SwitchTenantRequest {
    pub tenant_id: Uuid,
}

#[utoipa::path(post, path = "/auth/switch-tenant", tag = "auth", request_body = SwitchTenantRequest,
    responses((status = 204), (status = 403, body = crate::error::Problem)))]
async fn switch_tenant(
    State(state): State<AppState>,
    PendingSession(s): PendingSession,
    Json(req): Json<SwitchTenantRequest>,
) -> AppResult<StatusCode> {
    if !s.mfa_verified {
        return Err(AppError::Unauthorized("mfa_required"));
    }
    let mut tx = db::user_tx(&state.db, s.user_id).await?;
    let ok: Option<String> = sqlx::query_scalar(
        "select status from tenant_memberships where tenant_id = $1 and user_id = $2",
    )
    .bind(req.tenant_id)
    .bind(s.user_id)
    .fetch_optional(&mut *tx)
    .await?;
    if ok.as_deref() != Some("active") {
        return Err(AppError::Forbidden("membership_inactive"));
    }
    sqlx::query("update sessions set tenant_id = $2 where id = $1")
        .bind(s.id)
        .bind(req.tenant_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

// ------------------------------------------------------------------ MFA

#[derive(Deserialize, ToSchema)]
pub struct MfaCodeRequest {
    /// Six-digit TOTP code, or a recovery code.
    pub code: String,
}

#[utoipa::path(post, path = "/auth/mfa/verify", tag = "auth", request_body = MfaCodeRequest,
    responses((status = 204), (status = 401, body = crate::error::Problem)))]
async fn verify_mfa(
    State(state): State<AppState>,
    PendingSession(s): PendingSession,
    jar: CookieJar,
    Json(req): Json<MfaCodeRequest>,
) -> AppResult<(CookieJar, StatusCode)> {
    let (email, secret): (String, Option<String>) =
        sqlx::query_as("select email::text, mfa_secret from users where id = $1")
            .bind(s.user_id)
            .fetch_one(&state.db)
            .await?;
    let secret = secret.ok_or(AppError::Unauthorized("mfa_not_enrolled"))?;
    let secret = String::from_utf8(crypto::decrypt(&state.config.encryption_key, &secret)?)
        .map_err(|e| AppError::Internal(e.into()))?;

    let mut ok = mfa::verify(&secret, &email, &req.code);
    if !ok {
        let used = sqlx::query(
            "update mfa_recovery_codes set used_at = now()
             where user_id = $1 and code_hash = $2 and used_at is null",
        )
        .bind(s.user_id)
        .bind(crypto::token_hash(&mfa::normalise_recovery_code(&req.code)))
        .execute(&state.db)
        .await?;
        ok = used.rows_affected() == 1;
    }
    if !ok {
        return Err(AppError::Unauthorized("invalid_mfa_code"));
    }

    // Rotate the session on privilege change.
    let mut tx = state.db.begin().await?;
    session::revoke(&mut *tx, s.id).await?;
    let token = session::create(&mut *tx, s.user_id, s.tenant_id, true).await?;
    tx.commit().await?;
    Ok((with_session(jar, token, &state), StatusCode::NO_CONTENT))
}

#[derive(Serialize, ToSchema)]
pub struct MfaEnrolmentStart {
    /// Base32 secret for manual entry.
    pub secret: String,
    /// `otpauth://` URL to render as a QR code.
    pub otpauth_url: String,
}

#[utoipa::path(post, path = "/auth/mfa/enrolment", tag = "auth",
    responses((status = 200, body = MfaEnrolmentStart), (status = 409, body = crate::error::Problem)))]
async fn start_mfa_enrolment(
    State(state): State<AppState>,
    AuthUserAllowEnrolment(user): AuthUserAllowEnrolment,
) -> AppResult<Json<MfaEnrolmentStart>> {
    if user.mfa_enabled {
        return Err(AppError::conflict(
            "mfa_already_enabled",
            "MFA is already enabled",
        ));
    }
    let email: String = sqlx::query_scalar("select email::text from users where id = $1")
        .bind(user.user_id)
        .fetch_one(&state.db)
        .await?;
    let secret = mfa::new_secret();
    sqlx::query("update users set mfa_pending_secret = $2, updated_at = now() where id = $1")
        .bind(user.user_id)
        .bind(crypto::encrypt(
            &state.config.encryption_key,
            secret.as_bytes(),
        )?)
        .execute(&state.db)
        .await?;
    Ok(Json(MfaEnrolmentStart {
        otpauth_url: mfa::otpauth_url(&secret, &email)?,
        secret,
    }))
}

#[derive(Serialize, ToSchema)]
pub struct MfaEnrolmentDone {
    /// Shown once. Each code works one time.
    pub recovery_codes: Vec<String>,
}

#[utoipa::path(post, path = "/auth/mfa/enrolment/confirm", tag = "auth", request_body = MfaCodeRequest,
    responses((status = 200, body = MfaEnrolmentDone), (status = 422, body = crate::error::Problem)))]
async fn confirm_mfa_enrolment(
    State(state): State<AppState>,
    AuthUserAllowEnrolment(user): AuthUserAllowEnrolment,
    jar: CookieJar,
    Json(req): Json<MfaCodeRequest>,
) -> AppResult<(CookieJar, Json<MfaEnrolmentDone>)> {
    let (email, pending): (String, Option<String>) =
        sqlx::query_as("select email::text, mfa_pending_secret from users where id = $1")
            .bind(user.user_id)
            .fetch_one(&state.db)
            .await?;
    let pending = pending
        .ok_or_else(|| AppError::unprocessable("no_pending_enrolment", "start enrolment first"))?;
    let secret = String::from_utf8(crypto::decrypt(&state.config.encryption_key, &pending)?)
        .map_err(|e| AppError::Internal(e.into()))?;
    if !mfa::verify(&secret, &email, &req.code) {
        return Err(AppError::unprocessable(
            "invalid_mfa_code",
            "the code is incorrect or expired",
        ));
    }

    let codes = mfa::recovery_codes();
    let mut tx = db::tenant_tx(&state.db, user.tenant_id, Some(user.user_id)).await?;
    sqlx::query(
        "update users set mfa_secret = mfa_pending_secret, mfa_pending_secret = null,
                mfa_enabled_at = now(), updated_at = now() where id = $1",
    )
    .bind(user.user_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query("delete from mfa_recovery_codes where user_id = $1")
        .bind(user.user_id)
        .execute(&mut *tx)
        .await?;
    for c in &codes {
        sqlx::query("insert into mfa_recovery_codes (id, user_id, code_hash) values ($1, $2, $3)")
            .bind(new_id())
            .bind(user.user_id)
            .bind(crypto::token_hash(c))
            .execute(&mut *tx)
            .await?;
    }
    audit::record(
        &mut tx,
        AuditEvent::user(user.tenant_id, user.user_id, "mfa.enabled").target("user", user.user_id),
    )
    .await?;
    session::revoke(&mut *tx, user.session_id).await?;
    let token = session::create(&mut *tx, user.user_id, Some(user.tenant_id), true).await?;
    tx.commit().await?;
    Ok((
        with_session(jar, token, &state),
        Json(MfaEnrolmentDone {
            recovery_codes: codes,
        }),
    ))
}

// ------------------------------------------------------------------ password reset

#[derive(Deserialize, ToSchema)]
pub struct ForgotPasswordRequest {
    pub email: String,
}

#[utoipa::path(post, path = "/auth/password/forgot", tag = "auth", request_body = ForgotPasswordRequest,
    responses((status = 202, description = "Always returned, whether or not the email exists")))]
async fn forgot_password(
    State(state): State<AppState>,
    Json(req): Json<ForgotPasswordRequest>,
) -> AppResult<StatusCode> {
    let email = req.email.trim().to_lowercase();
    let user: Option<(Uuid, String)> =
        sqlx::query_as("select id, locale from users where email = $1 and status = 'active'")
            .bind(&email)
            .fetch_optional(&state.db)
            .await?;
    if let Some((user_id, locale)) = user {
        let token = crypto::new_token();
        let mut tx = state.db.begin().await?;
        sqlx::query("insert into password_resets (id, user_id, token_hash, expires_at) values ($1, $2, $3, $4)")
            .bind(new_id())
            .bind(user_id)
            .bind(crypto::token_hash(&token))
            .bind(Utc::now() + Duration::hours(1))
            .execute(&mut *tx)
            .await?;
        let link = format!("{}/reset-password?token={token}", state.config.app_url);
        outbox::enqueue(
            &mut tx,
            None,
            &Message::Email(EmailMessage {
                to: email,
                locale,
                template: Template::PasswordReset { link },
            }),
        )
        .await?;
        tx.commit().await?;
    }
    Ok(StatusCode::ACCEPTED)
}

#[derive(Deserialize, ToSchema)]
pub struct ResetPasswordRequest {
    pub token: String,
    pub password: String,
}

#[utoipa::path(post, path = "/auth/password/reset", tag = "auth", request_body = ResetPasswordRequest,
    responses((status = 204), (status = 422, body = crate::error::Problem)))]
async fn reset_password(
    State(state): State<AppState>,
    Json(req): Json<ResetPasswordRequest>,
) -> AppResult<StatusCode> {
    validate::password(&req.password)?;
    let mut tx = state.db.begin().await?;
    let user_id: Option<Uuid> = sqlx::query_scalar(
        "update password_resets set used_at = now()
         where token_hash = $1 and used_at is null and expires_at > now()
         returning user_id",
    )
    .bind(crypto::token_hash(&req.token))
    .fetch_optional(&mut *tx)
    .await?;
    let user_id = user_id.ok_or_else(|| {
        AppError::unprocessable("invalid_token", "this link is invalid or has expired")
    })?;
    sqlx::query(
        "update users set password_hash = $2, failed_logins = 0, locked_until = null, updated_at = now()
         where id = $1",
    )
    .bind(user_id)
    .bind(crypto::hash_password(&req.password)?)
    .execute(&mut *tx)
    .await?;
    session::revoke_all_for_user(&mut *tx, user_id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

// ------------------------------------------------------------------ /me

#[derive(Serialize, ToSchema)]
pub struct MeUser {
    pub id: Uuid,
    pub email: String,
    pub full_name: String,
    pub locale: String,
    pub mfa_enabled: bool,
}

#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub struct MeTenant {
    pub id: Uuid,
    pub name: String,
    pub status: String,
    pub default_locale: String,
    pub onboarding_completed: bool,
}

#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub struct Membership {
    pub tenant_id: Uuid,
    pub tenant_name: String,
}

#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub struct RoleAssignmentView {
    pub role_key: String,
    pub role_name: String,
    pub scope_type: String,
    pub scope_id: Option<Uuid>,
}

#[derive(Serialize, ToSchema)]
pub struct Me {
    pub user: MeUser,
    pub tenant: MeTenant,
    pub memberships: Vec<Membership>,
    pub roles: Vec<RoleAssignmentView>,
    pub permissions: Vec<Grant>,
    /// When true the UI must send the user through MFA enrolment; other endpoints return 403.
    pub mfa_enrolment_required: bool,
    /// Plan features. Stubbed until billing (Phase 4).
    pub entitlements: Vec<String>,
}

#[utoipa::path(get, path = "/me", tag = "identity", responses((status = 200, body = Me)))]
async fn me(
    State(state): State<AppState>,
    AuthUserAllowEnrolment(user): AuthUserAllowEnrolment,
) -> AppResult<Json<Me>> {
    let (email, full_name, locale, mfa_enabled): (String, String, String, bool) = sqlx::query_as(
        "select email::text, full_name, locale, mfa_enabled_at is not null from users where id = $1",
    )
    .bind(user.user_id)
    .fetch_one(&state.db)
    .await?;
    let tenant: MeTenant = sqlx::query_as(
        "select id, name, status, default_locale, onboarding_completed_at is not null as onboarding_completed
         from tenants where id = $1",
    )
    .bind(user.tenant_id)
    .fetch_one(&state.db)
    .await?;

    let mut tx = db::user_tx(&state.db, user.user_id).await?;
    let memberships: Vec<Membership> = sqlx::query_as(
        "select m.tenant_id, t.name as tenant_name from tenant_memberships m
         join tenants t on t.id = m.tenant_id
         where m.user_id = $1 and m.status = 'active' order by t.name",
    )
    .bind(user.user_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let mut tx = db::tenant_tx(&state.db, user.tenant_id, Some(user.user_id)).await?;
    let roles: Vec<RoleAssignmentView> = sqlx::query_as(
        "select r.key as role_key, r.name as role_name, ra.scope_type, ra.scope_id
         from role_assignments ra join roles r on r.id = ra.role_id
         where ra.tenant_id = $1 and ra.user_id = $2",
    )
    .bind(user.tenant_id)
    .bind(user.user_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(Json(Me {
        mfa_enrolment_required: user.mfa_enrolment_required(),
        user: MeUser {
            id: user.user_id,
            email,
            full_name,
            locale,
            mfa_enabled,
        },
        tenant,
        memberships,
        roles,
        permissions: user.perms.grants.clone(),
        entitlements: vec!["core".into()],
    }))
}

// ------------------------------------------------------------------ roles

#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub struct RoleView {
    pub id: Uuid,
    pub key: String,
    pub name: String,
    pub privileged: bool,
    pub permissions: Vec<String>,
}

#[utoipa::path(get, path = "/roles", tag = "identity", responses((status = 200, body = Vec<RoleView>)))]
async fn list_roles(
    State(state): State<AppState>,
    user: AuthUser,
) -> AppResult<Json<Vec<RoleView>>> {
    user.perms.require_any("roles.read")?;
    let mut tx = db::tenant_tx(&state.db, user.tenant_id, Some(user.user_id)).await?;
    let roles: Vec<RoleView> = sqlx::query_as(
        "select r.id, r.key, r.name, r.privileged,
                coalesce(array_agg(rp.permission order by rp.permission) filter (where rp.permission is not null), '{}') as permissions
         from roles r left join role_permissions rp on rp.role_id = r.id
         group by r.id order by r.is_builtin desc, r.name",
    )
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(roles))
}

// ------------------------------------------------------------------ users

#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub struct UserView {
    pub id: Uuid,
    pub email: String,
    pub full_name: String,
    pub status: String,
    pub mfa_enabled: bool,
    pub roles: Vec<String>,
    pub created_at: DateTime<Utc>,
}

#[utoipa::path(get, path = "/users", tag = "identity", params(PageParams),
    responses((status = 200, body = Page<UserView>)))]
async fn list_users(
    State(state): State<AppState>,
    user: AuthUser,
    Query(page): Query<PageParams>,
) -> AppResult<Json<Page<UserView>>> {
    user.perms.require("users.read", Scope::Tenant)?;
    let limit = page.limit();
    let cursor = page.decode()?;
    let mut tx = db::tenant_tx(&state.db, user.tenant_id, Some(user.user_id)).await?;
    let mut rows: Vec<UserView> = sqlx::query_as(
        "select u.id, u.email::text as email, u.full_name, m.status, u.mfa_enabled_at is not null as mfa_enabled,
                coalesce(array_agg(distinct r.key) filter (where r.key is not null), '{}') as roles,
                m.created_at
         from tenant_memberships m
         join users u on u.id = m.user_id
         left join role_assignments ra on ra.tenant_id = m.tenant_id and ra.user_id = m.user_id
         left join roles r on r.id = ra.role_id
         where m.tenant_id = $1
           and ($2::timestamptz is null or (m.created_at, u.id) > ($2, $3))
         group by u.id, m.status, m.created_at
         order by m.created_at, u.id
         limit $4",
    )
    .bind(user.tenant_id)
    .bind(cursor.map(|c| c.0))
    .bind(cursor.map(|c| c.1))
    .bind(limit + 1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let next_cursor = if rows.len() as i64 > limit {
        rows.truncate(limit as usize);
        rows.last().map(|u| pagination::encode(u.created_at, u.id))
    } else {
        None
    };
    Ok(Json(Page {
        items: rows,
        next_cursor,
    }))
}

#[derive(Deserialize, ToSchema)]
pub struct InviteRequest {
    pub email: String,
    pub role_key: String,
    /// `tenant`, `site` or `department`.
    pub scope_type: String,
    pub scope_id: Option<Uuid>,
}

#[derive(Serialize, ToSchema)]
pub struct InviteResponse {
    pub invitation_id: Uuid,
    pub expires_at: DateTime<Utc>,
}

#[utoipa::path(post, path = "/users/invitations", tag = "identity", request_body = InviteRequest,
    responses((status = 201, body = InviteResponse), (status = 403, body = crate::error::Problem)))]
async fn invite_user(
    State(state): State<AppState>,
    user: AuthUser,
    Json(req): Json<InviteRequest>,
) -> AppResult<(StatusCode, Json<InviteResponse>)> {
    let email = validate::email(&req.email)?;
    let scope = Scope::from_parts(&req.scope_type, req.scope_id).ok_or_else(|| {
        AppError::unprocessable(
            "invalid_scope",
            "scope_type/scope_id combination is invalid",
        )
    })?;
    user.perms.require("users.invite", scope)?;

    let mut tx = db::tenant_tx(&state.db, user.tenant_id, Some(user.user_id)).await?;
    let role: Option<(Uuid, Vec<String>)> = sqlx::query_as(
        "select r.id, coalesce(array_agg(rp.permission) filter (where rp.permission is not null), '{}')
         from roles r left join role_permissions rp on rp.role_id = r.id
         where r.key = $1 group by r.id",
    )
    .bind(&req.role_key)
    .fetch_optional(&mut *tx)
    .await?;
    let (role_id, role_perms) =
        role.ok_or_else(|| AppError::unprocessable("unknown_role", "role does not exist"))?;
    // No privilege escalation: you can only grant permissions you hold for that scope.
    if let Some(p) = role_perms.iter().find(|p| !user.perms.can(p, scope)) {
        return Err(AppError::Forbidden(if p.is_empty() {
            "forbidden"
        } else {
            "cannot_grant_role"
        }));
    }
    // Scope target must belong to this tenant (RLS hides other tenants' rows).
    let scope_exists = match scope {
        Scope::Tenant => true,
        Scope::Site(id) => {
            sqlx::query_scalar("select exists(select 1 from sites where id = $1)")
                .bind(id)
                .fetch_one(&mut *tx)
                .await?
        }
        Scope::Department(id) => {
            sqlx::query_scalar("select exists(select 1 from departments where id = $1)")
                .bind(id)
                .fetch_one(&mut *tx)
                .await?
        }
    };
    if !scope_exists {
        return Err(AppError::unprocessable(
            "invalid_scope",
            "scope target not found",
        ));
    }

    let already_member: bool = sqlx::query_scalar(
        "select exists(select 1 from tenant_memberships m join users u on u.id = m.user_id
                       where m.tenant_id = $1 and u.email = $2)",
    )
    .bind(user.tenant_id)
    .bind(&email)
    .fetch_one(&mut *tx)
    .await?;
    if already_member {
        return Err(AppError::conflict(
            "already_member",
            "this person is already a member",
        ));
    }

    let token = crypto::new_token();
    let id = new_id();
    let expires_at = Utc::now() + Duration::days(INVITATION_DAYS);
    sqlx::query(
        "insert into invitations (id, tenant_id, email, role_id, scope_type, scope_id, token_hash, invited_by, expires_at)
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(id)
    .bind(user.tenant_id)
    .bind(&email)
    .bind(role_id)
    .bind(scope.type_str())
    .bind(scope.id())
    .bind(crypto::token_hash(&token))
    .bind(user.user_id)
    .bind(expires_at)
    .execute(&mut *tx)
    .await?;

    let (tenant_name, locale): (String, String) =
        sqlx::query_as("select name, default_locale from tenants where id = $1")
            .bind(user.tenant_id)
            .fetch_one(&mut *tx)
            .await?;
    let inviter_name: String = sqlx::query_scalar("select full_name from users where id = $1")
        .bind(user.user_id)
        .fetch_one(&mut *tx)
        .await?;
    outbox::enqueue(
        &mut tx,
        Some(user.tenant_id),
        &Message::Email(EmailMessage {
            to: email.clone(),
            locale,
            template: Template::Invitation {
                tenant_name,
                inviter_name,
                link: format!("{}/invite?token={token}", state.config.app_url),
            },
        }),
    )
    .await?;
    audit::record(
        &mut tx,
        AuditEvent::user(user.tenant_id, user.user_id, "user.invited")
            .target("invitation", id)
            .details(json!({ "role": req.role_key, "scope_type": scope.type_str(), "scope_id": scope.id() })),
    )
    .await?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        Json(InviteResponse {
            invitation_id: id,
            expires_at,
        }),
    ))
}

#[utoipa::path(post, path = "/users/{id}/deactivate", tag = "identity", params(("id" = Uuid, Path)),
    responses((status = 204), (status = 409, body = crate::error::Problem)))]
async fn deactivate_user(
    State(state): State<AppState>,
    user: AuthUser,
    Path(target): Path<Uuid>,
) -> AppResult<StatusCode> {
    user.perms.require("users.deactivate", Scope::Tenant)?;
    if target == user.user_id {
        return Err(AppError::conflict(
            "cannot_deactivate_self",
            "you cannot deactivate yourself",
        ));
    }
    let mut tx = db::tenant_tx(&state.db, user.tenant_id, Some(user.user_id)).await?;
    // Lock admin memberships so two concurrent deactivations can't remove the last admin.
    let admins: Vec<Uuid> = sqlx::query_scalar(
        "select m.user_id from tenant_memberships m
         join role_assignments ra on ra.tenant_id = m.tenant_id and ra.user_id = m.user_id
         join roles r on r.id = ra.role_id
         where m.tenant_id = $1 and m.status = 'active' and r.key = 'tenant_admin' and ra.scope_type = 'tenant'
         for update of m",
    )
    .bind(user.tenant_id)
    .fetch_all(&mut *tx)
    .await?;
    if admins.contains(&target) && admins.len() <= 1 {
        return Err(AppError::conflict(
            "last_admin",
            "a tenant must keep at least one admin",
        ));
    }
    let updated = sqlx::query(
        "update tenant_memberships set status = 'deactivated' where tenant_id = $1 and user_id = $2 and status = 'active'",
    )
    .bind(user.tenant_id)
    .bind(target)
    .execute(&mut *tx)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    sqlx::query("update sessions set revoked_at = now() where user_id = $1 and tenant_id = $2 and revoked_at is null")
        .bind(target)
        .bind(user.tenant_id)
        .execute(&mut *tx)
        .await?;
    audit::record(
        &mut tx,
        AuditEvent::user(user.tenant_id, user.user_id, "user.deactivated").target("user", target),
    )
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

// ------------------------------------------------------------------ invitations (public)

#[derive(Serialize, ToSchema)]
pub struct InvitationView {
    pub tenant_name: String,
    pub email: String,
    /// True when an account already exists for this email (accept with its password).
    pub existing_account: bool,
}

#[derive(sqlx::FromRow)]
struct InvitationRow {
    id: Uuid,
    tenant_id: Uuid,
    email: String,
    role_id: Uuid,
    scope_type: String,
    scope_id: Option<Uuid>,
    expires_at: DateTime<Utc>,
    accepted_at: Option<DateTime<Utc>>,
}

async fn load_invitation(state: &AppState, token: &str) -> AppResult<(db::Tx, InvitationRow)> {
    let hash = crypto::token_hash(token);
    let tenant: Option<Uuid> = sqlx::query_scalar("select invitation_tenant($1)")
        .bind(&hash)
        .fetch_one(&state.db)
        .await?;
    let tenant = tenant.ok_or(AppError::NotFound)?;
    let mut tx = db::tenant_tx(&state.db, tenant, None).await?;
    let inv: InvitationRow = sqlx::query_as(
        "select id, tenant_id, email::text as email, role_id, scope_type, scope_id, expires_at, accepted_at
         from invitations where token_hash = $1 for update",
    )
    .bind(&hash)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(AppError::NotFound)?;
    if inv.accepted_at.is_some() || inv.expires_at <= Utc::now() {
        return Err(AppError::NotFound);
    }
    Ok((tx, inv))
}

#[utoipa::path(get, path = "/invitations/{token}", tag = "identity", params(("token" = String, Path)),
    responses((status = 200, body = InvitationView), (status = 404, body = crate::error::Problem)))]
async fn get_invitation(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> AppResult<Json<InvitationView>> {
    let (mut tx, inv) = load_invitation(&state, &token).await?;
    let tenant_name: String = sqlx::query_scalar("select name from tenants where id = $1")
        .bind(inv.tenant_id)
        .fetch_one(&mut *tx)
        .await?;
    let existing_account: bool =
        sqlx::query_scalar("select exists(select 1 from users where email = $1)")
            .bind(&inv.email)
            .fetch_one(&mut *tx)
            .await?;
    tx.rollback().await?;
    Ok(Json(InvitationView {
        tenant_name,
        email: inv.email,
        existing_account,
    }))
}

#[derive(Deserialize, ToSchema)]
pub struct AcceptInvitationRequest {
    /// Required for a new account.
    pub full_name: Option<String>,
    /// New password (new account) or existing password (existing account).
    pub password: String,
}

#[utoipa::path(post, path = "/invitations/{token}/accept", tag = "identity", params(("token" = String, Path)),
    request_body = AcceptInvitationRequest,
    responses((status = 200, body = LoginResponse), (status = 404, body = crate::error::Problem)))]
async fn accept_invitation(
    State(state): State<AppState>,
    Path(token): Path<String>,
    jar: CookieJar,
    Json(req): Json<AcceptInvitationRequest>,
) -> AppResult<(CookieJar, Json<LoginResponse>)> {
    let (mut tx, inv) = load_invitation(&state, &token).await?;
    let existing: Option<(Uuid, Option<String>, bool)> = sqlx::query_as(
        "select id, password_hash, mfa_enabled_at is not null from users where email = $1 and status = 'active'",
    )
    .bind(&inv.email)
    .fetch_optional(&mut *tx)
    .await?;

    let (user_id, mfa_enabled) = match existing {
        Some((id, hash, mfa_enabled)) => {
            if !crypto::verify_password(&req.password, hash.as_deref().unwrap_or_default()) {
                return Err(AppError::Unauthorized("invalid_credentials"));
            }
            (id, mfa_enabled)
        }
        None => {
            validate::password(&req.password)?;
            let full_name =
                validate::name("full_name", req.full_name.as_deref().unwrap_or_default())?;
            let locale: String =
                sqlx::query_scalar("select default_locale from tenants where id = $1")
                    .bind(inv.tenant_id)
                    .fetch_one(&mut *tx)
                    .await?;
            let id = new_id();
            sqlx::query("insert into users (id, email, password_hash, full_name, locale) values ($1, $2, $3, $4, $5)")
                .bind(id)
                .bind(&inv.email)
                .bind(crypto::hash_password(&req.password)?)
                .bind(full_name)
                .bind(locale)
                .execute(&mut *tx)
                .await?;
            (id, false)
        }
    };

    sqlx::query(
        "insert into tenant_memberships (tenant_id, user_id) values ($1, $2)
         on conflict (tenant_id, user_id) do update set status = 'active'",
    )
    .bind(inv.tenant_id)
    .bind(user_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "insert into role_assignments (id, tenant_id, user_id, role_id, scope_type, scope_id)
         values ($1, $2, $3, $4, $5, $6) on conflict do nothing",
    )
    .bind(new_id())
    .bind(inv.tenant_id)
    .bind(user_id)
    .bind(inv.role_id)
    .bind(&inv.scope_type)
    .bind(inv.scope_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query("update invitations set accepted_at = now() where id = $1")
        .bind(inv.id)
        .execute(&mut *tx)
        .await?;
    audit::record(
        &mut tx,
        AuditEvent {
            tenant_id: Some(inv.tenant_id),
            actor_type: "user",
            actor_id: Some(user_id),
            action: "invitation.accepted",
            target_type: Some("invitation"),
            target_id: Some(inv.id),
            details: json!({}),
        },
    )
    .await?;
    let token = session::create(&mut *tx, user_id, Some(inv.tenant_id), !mfa_enabled).await?;
    tx.commit().await?;
    Ok((
        with_session(jar, token, &state),
        Json(LoginResponse {
            mfa_required: mfa_enabled,
        }),
    ))
}
