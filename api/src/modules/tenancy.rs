//! Tenancy: self-service sign-up, tenant settings, onboarding, sites and departments.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use axum_extra::extract::CookieJar;
use chrono::{DateTime, Utc};
use rand::Rng;
use serde::{Deserialize, Serialize};
use serde_json::json;
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;
use uuid::Uuid;

use super::validate;
use crate::audit::{self, AuditEvent};
use crate::auth::{session, AuthUser};
use crate::authz::Scope;
use crate::crypto;
use crate::db::{self, new_id};
use crate::error::{is_unique_violation, AppError, AppResult};
use crate::AppState;

const TENANT_ADMIN_ROLE: &str = "tenant_admin";

pub fn public_router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(sign_up))
}

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(get_tenant, update_tenant))
        .routes(routes!(complete_onboarding))
        .routes(routes!(list_sites, create_site))
        .routes(routes!(get_site, update_site))
        .routes(routes!(list_departments, create_department))
        .routes(routes!(update_department))
}

fn slugify(name: &str) -> String {
    let base: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let base: String = base.chars().take(40).collect();
    let suffix: u32 = rand::thread_rng().gen_range(1000..10000);
    if base.is_empty() {
        format!("org-{suffix}")
    } else {
        format!("{base}-{suffix}")
    }
}

// ------------------------------------------------------------------ sign-up

#[derive(Deserialize, ToSchema)]
pub struct SignUpRequest {
    pub organisation_name: String,
    pub full_name: String,
    pub email: String,
    pub password: String,
    /// `en`, `fr` or `pt`.
    pub locale: String,
}

#[derive(Serialize, ToSchema)]
pub struct SignUpResponse {
    pub tenant_id: Uuid,
    pub user_id: Uuid,
}

#[utoipa::path(post, path = "/tenants", tag = "tenancy", request_body = SignUpRequest,
    responses((status = 201, body = SignUpResponse), (status = 409, body = crate::error::Problem)))]
async fn sign_up(
    State(state): State<AppState>,
    jar: CookieJar,
    Json(req): Json<SignUpRequest>,
) -> AppResult<(StatusCode, CookieJar, Json<SignUpResponse>)> {
    let org = validate::name("organisation_name", &req.organisation_name)?;
    let full_name = validate::name("full_name", &req.full_name)?;
    let email = validate::email(&req.email)?;
    validate::password(&req.password)?;
    let locale = validate::locale(&req.locale)?;
    let password_hash = crypto::hash_password(&req.password)?;

    let tenant_id = new_id();
    let user_id = new_id();
    let mut tx = db::tenant_tx(&state.db, tenant_id, Some(user_id)).await?;
    sqlx::query("insert into tenants (id, name, slug, default_locale) values ($1, $2, $3, $4)")
        .bind(tenant_id)
        .bind(&org)
        .bind(slugify(&org))
        .bind(&locale)
        .execute(&mut *tx)
        .await?;
    let inserted = sqlx::query("insert into users (id, email, password_hash, full_name, locale) values ($1, $2, $3, $4, $5)")
        .bind(user_id)
        .bind(&email)
        .bind(password_hash)
        .bind(&full_name)
        .bind(&locale)
        .execute(&mut *tx)
        .await;
    if let Err(e) = inserted {
        return Err(if is_unique_violation(&e, "users_email_key") {
            AppError::conflict(
                "email_taken",
                "an account with this email already exists; sign in instead",
            )
        } else {
            e.into()
        });
    }
    sqlx::query("insert into tenant_memberships (tenant_id, user_id) values ($1, $2)")
        .bind(tenant_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "insert into role_assignments (id, tenant_id, user_id, role_id, scope_type)
         select $1, $2, $3, id, 'tenant' from roles where tenant_id is null and key = $4",
    )
    .bind(new_id())
    .bind(tenant_id)
    .bind(user_id)
    .bind(TENANT_ADMIN_ROLE)
    .execute(&mut *tx)
    .await?;
    audit::record(
        &mut tx,
        AuditEvent::user(tenant_id, user_id, "tenant.created").target("tenant", tenant_id),
    )
    .await?;
    // MFA is not enrolled yet, so the session is "verified"; /me then requires enrolment.
    let token = session::create(&mut *tx, user_id, Some(tenant_id), true).await?;
    tx.commit().await?;

    Ok((
        StatusCode::CREATED,
        jar.add(session::cookie(token, state.config.cookie_secure)),
        Json(SignUpResponse { tenant_id, user_id }),
    ))
}

// ------------------------------------------------------------------ tenant

#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub struct TenantView {
    pub id: Uuid,
    pub name: String,
    pub slug: String,
    pub status: String,
    pub default_locale: String,
    pub onboarding_completed_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

const TENANT_COLS: &str =
    "id, name, slug, status, default_locale, onboarding_completed_at, created_at";

#[utoipa::path(get, path = "/tenant", tag = "tenancy", responses((status = 200, body = TenantView)))]
async fn get_tenant(State(state): State<AppState>, user: AuthUser) -> AppResult<Json<TenantView>> {
    let t = sqlx::query_as(&format!("select {TENANT_COLS} from tenants where id = $1"))
        .bind(user.tenant_id)
        .fetch_one(&state.db)
        .await?;
    Ok(Json(t))
}

#[derive(Deserialize, ToSchema)]
pub struct UpdateTenantRequest {
    pub name: Option<String>,
    pub default_locale: Option<String>,
}

#[utoipa::path(patch, path = "/tenant", tag = "tenancy", request_body = UpdateTenantRequest,
    responses((status = 200, body = TenantView)))]
async fn update_tenant(
    State(state): State<AppState>,
    user: AuthUser,
    Json(req): Json<UpdateTenantRequest>,
) -> AppResult<Json<TenantView>> {
    user.perms
        .require("tenant.settings.manage", Scope::Tenant)?;
    let name = req
        .name
        .as_deref()
        .map(|n| validate::name("name", n))
        .transpose()?;
    let locale = req
        .default_locale
        .as_deref()
        .map(validate::locale)
        .transpose()?;
    let mut tx = db::tenant_tx(&state.db, user.tenant_id, Some(user.user_id)).await?;
    let t: TenantView = sqlx::query_as(&format!(
        "update tenants set name = coalesce($2, name), default_locale = coalesce($3, default_locale)
         where id = $1 returning {TENANT_COLS}"
    ))
    .bind(user.tenant_id)
    .bind(&name)
    .bind(&locale)
    .fetch_one(&mut *tx)
    .await?;
    audit::record(
        &mut tx,
        AuditEvent::user(user.tenant_id, user.user_id, "tenant.updated")
            .target("tenant", user.tenant_id)
            .details(json!({ "name": name, "default_locale": locale })),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(t))
}

#[utoipa::path(post, path = "/tenant/onboarding/complete", tag = "tenancy",
    responses((status = 204), (status = 422, body = crate::error::Problem)))]
async fn complete_onboarding(
    State(state): State<AppState>,
    user: AuthUser,
) -> AppResult<StatusCode> {
    user.perms
        .require("tenant.settings.manage", Scope::Tenant)?;
    let mut tx = db::tenant_tx(&state.db, user.tenant_id, Some(user.user_id)).await?;
    let has_site: bool =
        sqlx::query_scalar("select exists(select 1 from sites where status = 'active')")
            .fetch_one(&mut *tx)
            .await?;
    if !has_site {
        return Err(AppError::unprocessable(
            "site_required",
            "create at least one site first",
        ));
    }
    sqlx::query("update tenants set onboarding_completed_at = coalesce(onboarding_completed_at, now()) where id = $1")
        .bind(user.tenant_id)
        .execute(&mut *tx)
        .await?;
    audit::record(
        &mut tx,
        AuditEvent::user(user.tenant_id, user.user_id, "tenant.onboarding_completed"),
    )
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

// ------------------------------------------------------------------ sites

#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub struct SiteView {
    pub id: Uuid,
    pub name: String,
    pub timezone: String,
    pub address: Option<String>,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

const SITE_COLS: &str = "id, name, timezone, address, status, created_at";

#[utoipa::path(get, path = "/sites", tag = "tenancy", responses((status = 200, body = Vec<SiteView>)))]
async fn list_sites(
    State(state): State<AppState>,
    user: AuthUser,
) -> AppResult<Json<Vec<SiteView>>> {
    user.perms.require_any("sites.read")?;
    let filter = user.perms.site_filter("sites.read");
    let mut tx = db::tenant_tx(&state.db, user.tenant_id, Some(user.user_id)).await?;
    let sites = sqlx::query_as(&format!(
        "select {SITE_COLS} from sites where ($1::uuid[] is null or id = any($1)) order by name"
    ))
    .bind(filter)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(sites))
}

#[derive(Deserialize, ToSchema)]
pub struct CreateSiteRequest {
    pub name: String,
    /// IANA timezone, e.g. `Africa/Lagos`.
    pub timezone: String,
    pub address: Option<String>,
}

#[utoipa::path(post, path = "/sites", tag = "tenancy", request_body = CreateSiteRequest,
    responses((status = 201, body = SiteView), (status = 422, body = crate::error::Problem)))]
async fn create_site(
    State(state): State<AppState>,
    user: AuthUser,
    Json(req): Json<CreateSiteRequest>,
) -> AppResult<(StatusCode, Json<SiteView>)> {
    user.perms.require("sites.manage", Scope::Tenant)?;
    let name = validate::name("name", &req.name)?;
    let tz = validate::timezone(&req.timezone)?;
    let mut tx = db::tenant_tx(&state.db, user.tenant_id, Some(user.user_id)).await?;
    let site: SiteView = sqlx::query_as(&format!(
        "insert into sites (id, tenant_id, name, timezone, address) values ($1, $2, $3, $4, $5) returning {SITE_COLS}"
    ))
    .bind(new_id())
    .bind(user.tenant_id)
    .bind(&name)
    .bind(&tz)
    .bind(req.address.as_deref().map(str::trim).filter(|a| !a.is_empty()))
    .fetch_one(&mut *tx)
    .await?;
    audit::record(
        &mut tx,
        AuditEvent::user(user.tenant_id, user.user_id, "site.created")
            .target("site", site.id)
            .details(json!({ "name": name, "timezone": tz })),
    )
    .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(site)))
}

#[utoipa::path(get, path = "/sites/{id}", tag = "tenancy", params(("id" = Uuid, Path)),
    responses((status = 200, body = SiteView), (status = 404, body = crate::error::Problem)))]
async fn get_site(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> AppResult<Json<SiteView>> {
    if !user.perms.can("sites.read", Scope::Site(id)) {
        return Err(AppError::NotFound);
    }
    let mut tx = db::tenant_tx(&state.db, user.tenant_id, Some(user.user_id)).await?;
    let site = sqlx::query_as(&format!("select {SITE_COLS} from sites where id = $1"))
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(AppError::NotFound)?;
    tx.commit().await?;
    Ok(Json(site))
}

#[derive(Deserialize, ToSchema)]
pub struct UpdateSiteRequest {
    pub name: Option<String>,
    pub timezone: Option<String>,
    pub address: Option<String>,
    /// `active` or `archived`.
    pub status: Option<String>,
}

#[utoipa::path(patch, path = "/sites/{id}", tag = "tenancy", params(("id" = Uuid, Path)),
    request_body = UpdateSiteRequest, responses((status = 200, body = SiteView)))]
async fn update_site(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateSiteRequest>,
) -> AppResult<Json<SiteView>> {
    user.perms.require("sites.manage", Scope::Site(id))?;
    let name = req
        .name
        .as_deref()
        .map(|n| validate::name("name", n))
        .transpose()?;
    let tz = req
        .timezone
        .as_deref()
        .map(validate::timezone)
        .transpose()?;
    if let Some(s) = req.status.as_deref() {
        if s != "active" && s != "archived" {
            return Err(AppError::unprocessable(
                "invalid_status",
                "status must be active or archived",
            ));
        }
    }
    let mut tx = db::tenant_tx(&state.db, user.tenant_id, Some(user.user_id)).await?;
    let site: SiteView = sqlx::query_as(&format!(
        "update sites set name = coalesce($2, name), timezone = coalesce($3, timezone),
                address = coalesce($4, address), status = coalesce($5, status)
         where id = $1 returning {SITE_COLS}"
    ))
    .bind(id)
    .bind(&name)
    .bind(&tz)
    .bind(&req.address)
    .bind(&req.status)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(AppError::NotFound)?;
    audit::record(
        &mut tx,
        AuditEvent::user(user.tenant_id, user.user_id, "site.updated")
            .target("site", id)
            .details(json!({ "name": name, "timezone": tz, "status": req.status })),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(site))
}

// ------------------------------------------------------------------ departments

#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub struct DepartmentView {
    pub id: Uuid,
    pub name: String,
    pub site_id: Option<Uuid>,
    pub parent_id: Option<Uuid>,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

const DEPT_COLS: &str = "id, name, site_id, parent_id, status, created_at";

#[utoipa::path(get, path = "/departments", tag = "tenancy", responses((status = 200, body = Vec<DepartmentView>)))]
async fn list_departments(
    State(state): State<AppState>,
    user: AuthUser,
) -> AppResult<Json<Vec<DepartmentView>>> {
    user.perms.require_any("departments.read")?;
    let mut tx = db::tenant_tx(&state.db, user.tenant_id, Some(user.user_id)).await?;
    let rows = sqlx::query_as(&format!(
        "select {DEPT_COLS} from departments order by name"
    ))
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(rows))
}

#[derive(Deserialize, ToSchema)]
pub struct CreateDepartmentRequest {
    pub name: String,
    pub site_id: Option<Uuid>,
    pub parent_id: Option<Uuid>,
}

fn map_fk(e: sqlx::Error) -> AppError {
    match &e {
        sqlx::Error::Database(db) if db.code().as_deref() == Some("23503") => {
            AppError::unprocessable("invalid_reference", "site or parent department not found")
        }
        _ => e.into(),
    }
}

#[utoipa::path(post, path = "/departments", tag = "tenancy", request_body = CreateDepartmentRequest,
    responses((status = 201, body = DepartmentView), (status = 422, body = crate::error::Problem)))]
async fn create_department(
    State(state): State<AppState>,
    user: AuthUser,
    Json(req): Json<CreateDepartmentRequest>,
) -> AppResult<(StatusCode, Json<DepartmentView>)> {
    user.perms.require("departments.manage", Scope::Tenant)?;
    let name = validate::name("name", &req.name)?;
    let mut tx = db::tenant_tx(&state.db, user.tenant_id, Some(user.user_id)).await?;
    let dept: DepartmentView = sqlx::query_as(&format!(
        "insert into departments (id, tenant_id, name, site_id, parent_id) values ($1, $2, $3, $4, $5)
         returning {DEPT_COLS}"
    ))
    .bind(new_id())
    .bind(user.tenant_id)
    .bind(&name)
    .bind(req.site_id)
    .bind(req.parent_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_fk)?;
    audit::record(
        &mut tx,
        AuditEvent::user(user.tenant_id, user.user_id, "department.created")
            .target("department", dept.id)
            .details(json!({ "name": name })),
    )
    .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(dept)))
}

#[derive(Deserialize, ToSchema)]
pub struct UpdateDepartmentRequest {
    pub name: Option<String>,
    /// `active` or `archived`.
    pub status: Option<String>,
}

#[utoipa::path(patch, path = "/departments/{id}", tag = "tenancy", params(("id" = Uuid, Path)),
    request_body = UpdateDepartmentRequest, responses((status = 200, body = DepartmentView)))]
async fn update_department(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateDepartmentRequest>,
) -> AppResult<Json<DepartmentView>> {
    user.perms.require("departments.manage", Scope::Tenant)?;
    let name = req
        .name
        .as_deref()
        .map(|n| validate::name("name", n))
        .transpose()?;
    if let Some(s) = req.status.as_deref() {
        if s != "active" && s != "archived" {
            return Err(AppError::unprocessable(
                "invalid_status",
                "status must be active or archived",
            ));
        }
    }
    let mut tx = db::tenant_tx(&state.db, user.tenant_id, Some(user.user_id)).await?;
    let dept: DepartmentView = sqlx::query_as(&format!(
        "update departments set name = coalesce($2, name), status = coalesce($3, status)
         where id = $1 returning {DEPT_COLS}"
    ))
    .bind(id)
    .bind(&name)
    .bind(&req.status)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(AppError::NotFound)?;
    audit::record(
        &mut tx,
        AuditEvent::user(user.tenant_id, user.user_id, "department.updated")
            .target("department", id),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(dept))
}

#[cfg(test)]
mod tests {
    use super::slugify;

    #[test]
    fn slugs() {
        assert!(slugify("Acme Bank PLC!").starts_with("acme-bank-plc-"));
        assert!(slugify("!!!").starts_with("org-"));
    }
}
