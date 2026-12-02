//! Integration tests against a real PostgreSQL. Requires DATABASE_URL pointing at a role that
//! can create databases (sqlx creates one per test). See README "Running tests".

mod common;

use axum::http::{Method, StatusCode};
use common::{app_pool, totp, TestApp};
use serde_json::json;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::PgPool;

async fn app(opts: PgPoolOptions, conn: PgConnectOptions) -> TestApp {
    TestApp::new(app_pool(opts, conn).await)
}

#[sqlx::test]
async fn sign_up_requires_mfa_enrolment_before_anything_else(
    opts: PgPoolOptions,
    conn: PgConnectOptions,
) {
    let app = app(opts, conn).await;
    let r = app
        .post(
            "/tenants",
            None,
            json!({ "organisation_name": "Acme", "full_name": "Ada", "email": "ada@acme.test",
                    "password": "correct horse battery", "locale": "fr" }),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED);
    let cookie = r.cookie.unwrap();

    let me = app.get("/me", &cookie).await;
    assert_eq!(me.status, StatusCode::OK);
    assert_eq!(me.body["mfa_enrolment_required"], true);
    assert_eq!(me.body["tenant"]["default_locale"], "fr");
    assert_eq!(me.body["roles"][0]["role_key"], "tenant_admin");

    let sites = app.get("/sites", &cookie).await;
    assert_eq!(sites.status, StatusCode::FORBIDDEN);
    assert_eq!(sites.body["code"], "mfa_enrolment_required");
    assert!(sites.body["correlation_id"].is_string());
}

#[sqlx::test]
async fn duplicate_email_and_weak_password_are_rejected(
    opts: PgPoolOptions,
    conn: PgConnectOptions,
) {
    let app = app(opts, conn).await;
    app.admin("Acme", "ada@acme.test").await;
    let r = app
        .post(
            "/tenants",
            None,
            json!({ "organisation_name": "Other", "full_name": "Ada", "email": "ADA@acme.test",
                    "password": "correct horse battery", "locale": "en" }),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(r.body["code"], "email_taken");

    let r = app
        .post(
            "/tenants",
            None,
            json!({ "organisation_name": "X", "full_name": "B", "email": "b@x.test", "password": "short", "locale": "en" }),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.body["code"], "weak_password");
}

#[sqlx::test]
async fn onboarding_flow(opts: PgPoolOptions, conn: PgConnectOptions) {
    let app = app(opts, conn).await;
    let (cookie, _) = app.admin("Acme", "ada@acme.test").await;

    let r = app
        .post("/tenant/onboarding/complete", Some(&cookie), json!({}))
        .await;
    assert_eq!(r.body["code"], "site_required");

    let r = app
        .post(
            "/sites",
            Some(&cookie),
            json!({ "name": "HQ", "timezone": "Mars/Base" }),
        )
        .await;
    assert_eq!(r.body["code"], "invalid_timezone");

    let site = app.create_site(&cookie, "HQ").await;
    let r = app
        .post(
            "/departments",
            Some(&cookie),
            json!({ "name": "Ops", "site_id": site }),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED);
    let parent = r.body["id"].as_str().unwrap().to_string();
    let r = app
        .post(
            "/departments",
            Some(&cookie),
            json!({ "name": "Night shift", "parent_id": parent }),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED);

    let r = app
        .post("/tenant/onboarding/complete", Some(&cookie), json!({}))
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let me = app.get("/me", &cookie).await;
    assert_eq!(me.body["tenant"]["onboarding_completed"], true);
    assert_eq!(me.body["mfa_enrolment_required"], false);
}

#[sqlx::test]
async fn tenants_cannot_see_each_others_data(opts: PgPoolOptions, conn: PgConnectOptions) {
    let app = app(opts, conn).await;
    let (a, _) = app.admin("Acme", "ada@acme.test").await;
    let (b, _) = app.admin("Beta", "bob@beta.test").await;
    let a_site = app.create_site(&a, "Acme HQ").await;

    assert_eq!(
        app.get(&format!("/sites/{a_site}"), &b).await.status,
        StatusCode::NOT_FOUND
    );
    let list = app.get("/sites", &b).await;
    assert_eq!(list.body.as_array().unwrap().len(), 0);
    let users = app.get("/users", &b).await;
    assert_eq!(users.body["items"].as_array().unwrap().len(), 1);

    // Referencing another tenant's site as a department parent fails the composite FK.
    let r = app
        .post(
            "/departments",
            Some(&b),
            json!({ "name": "Sneaky", "site_id": a_site }),
        )
        .await;
    assert_eq!(r.body["code"], "invalid_reference");
    let r = app
        .request(
            Method::PATCH,
            &format!("/sites/{a_site}"),
            Some(&b),
            Some(json!({ "name": "pwned" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn row_level_security_filters_even_without_where_clause(
    opts: PgPoolOptions,
    conn: PgConnectOptions,
) {
    let app = app(opts, conn).await;
    let (a, a_tenant) = app.admin("Acme", "ada@acme.test").await;
    let (_b, b_tenant) = app.admin("Beta", "bob@beta.test").await;
    app.create_site(&a, "Acme HQ").await;

    let count = |pool: PgPool, tenant: String| async move {
        let mut tx = savms::db::tenant_tx(&pool, tenant.parse().unwrap(), None)
            .await
            .unwrap();
        let n: i64 = sqlx::query_scalar("select count(*) from sites")
            .fetch_one(&mut *tx)
            .await
            .unwrap();
        n
    };
    assert_eq!(count(app.db.clone(), a_tenant).await, 1);
    assert_eq!(count(app.db.clone(), b_tenant).await, 0);

    // No tenant context at all: nothing visible.
    let n: i64 = sqlx::query_scalar("select count(*) from sites")
        .fetch_one(&app.db)
        .await
        .unwrap();
    assert_eq!(n, 0);
}

#[sqlx::test]
async fn audit_log_is_append_only(opts: PgPoolOptions, conn: PgConnectOptions) {
    let app = app(opts, conn).await;
    let (_a, tenant) = app.admin("Acme", "ada@acme.test").await;
    let mut tx = savms::db::tenant_tx(&app.db, tenant.parse().unwrap(), None)
        .await
        .unwrap();
    let n: i64 = sqlx::query_scalar("select count(*) from audit_events")
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    assert!(n >= 2, "tenant.created and mfa.enabled recorded");
    let upd = sqlx::query("update audit_events set action = 'x'")
        .execute(&mut *tx)
        .await;
    assert!(upd.is_err(), "update must be rejected");
}

#[sqlx::test]
async fn login_mfa_and_lockout(opts: PgPoolOptions, conn: PgConnectOptions) {
    let app = app(opts, conn).await;
    app.admin("Acme", "ada@acme.test").await;

    let r = app
        .post(
            "/auth/login",
            None,
            json!({ "email": "ada@acme.test", "password": "correct horse battery" }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body["mfa_required"], true);
    let pending = r.cookie.unwrap();
    assert_eq!(app.get("/me", &pending).await.body["code"], "mfa_required");

    let secret: String = {
        let enc: String =
            sqlx::query_scalar("select mfa_secret from users where email = 'ada@acme.test'")
                .fetch_one(&app.db)
                .await
                .unwrap();
        String::from_utf8(
            savms::crypto::decrypt(&savms::config::Config::for_tests().encryption_key, &enc)
                .unwrap(),
        )
        .unwrap()
    };
    let r = app
        .post(
            "/auth/mfa/verify",
            Some(&pending),
            json!({ "code": "000000x" }),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let r = app
        .post(
            "/auth/mfa/verify",
            Some(&pending),
            json!({ "code": totp(&secret, "ada@acme.test") }),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let full = r.cookie.unwrap();
    assert_eq!(app.get("/me", &full).await.status, StatusCode::OK);
    // The pre-MFA session was rotated away.
    assert_eq!(
        app.get("/me", &pending).await.status,
        StatusCode::UNAUTHORIZED
    );

    for _ in 0..5 {
        let r = app
            .post(
                "/auth/login",
                None,
                json!({ "email": "ada@acme.test", "password": "wrong password!!" }),
            )
            .await;
        assert_eq!(r.body["code"], "invalid_credentials");
    }
    let r = app
        .post(
            "/auth/login",
            None,
            json!({ "email": "ada@acme.test", "password": "correct horse battery" }),
        )
        .await;
    assert_eq!(r.body["code"], "account_locked");

    let r = app
        .post(
            "/auth/login",
            None,
            json!({ "email": "nobody@x.test", "password": "whatever123456" }),
        )
        .await;
    assert_eq!(r.body["code"], "invalid_credentials");
}

async fn invitation_token(db: &PgPool) -> String {
    let payload: serde_json::Value =
        sqlx::query_scalar("select payload from outbox where payload->'template'->>'name' = 'invitation' order by created_at desc limit 1")
            .fetch_one(db)
            .await
            .unwrap();
    let link = payload["template"]["link"].as_str().unwrap();
    link.split("token=").nth(1).unwrap().to_string()
}

#[sqlx::test]
async fn invitation_grants_only_the_invited_role(opts: PgPoolOptions, conn: PgConnectOptions) {
    let app = app(opts, conn).await;
    let (admin, _) = app.admin("Acme", "ada@acme.test").await;
    let r = app
        .post(
            "/users/invitations",
            Some(&admin),
            json!({ "email": "eve@acme.test", "role_key": "employee", "scope_type": "tenant" }),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let token = invitation_token(&app.db).await;

    let r = app
        .request(Method::GET, &format!("/invitations/{token}"), None, None)
        .await;
    assert_eq!(r.body["tenant_name"], "Acme");
    assert_eq!(r.body["existing_account"], false);

    let r = app
        .post(
            &format!("/invitations/{token}/accept"),
            None,
            json!({ "full_name": "Eve", "password": "another long password" }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let eve = r.cookie.unwrap();

    // Single use.
    let again = app
        .request(Method::GET, &format!("/invitations/{token}"), None, None)
        .await;
    assert_eq!(again.status, StatusCode::NOT_FOUND);

    // Employees are not privileged (no MFA needed) and cannot manage sites or invite.
    let me = app.get("/me", &eve).await;
    assert_eq!(me.body["mfa_enrolment_required"], false);
    let r = app
        .post(
            "/sites",
            Some(&eve),
            json!({ "name": "X", "timezone": "Africa/Lagos" }),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = app
        .post(
            "/users/invitations",
            Some(&eve),
            json!({ "email": "z@acme.test", "role_key": "tenant_admin", "scope_type": "tenant" }),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn deactivation_revokes_access_and_protects_last_admin(
    opts: PgPoolOptions,
    conn: PgConnectOptions,
) {
    let app = app(opts, conn).await;
    let (admin, _) = app.admin("Acme", "ada@acme.test").await;
    app.post(
        "/users/invitations",
        Some(&admin),
        json!({ "email": "eve@acme.test", "role_key": "manager", "scope_type": "tenant" }),
    )
    .await;
    let token = invitation_token(&app.db).await;
    let r = app
        .post(
            &format!("/invitations/{token}/accept"),
            None,
            json!({ "full_name": "Eve", "password": "another long password" }),
        )
        .await;
    let eve_cookie = r.cookie.unwrap();
    let eve_id = app.get("/me", &eve_cookie).await.body["user"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let admin_id = app.get("/me", &admin).await.body["user"]["id"]
        .as_str()
        .unwrap()
        .to_string();

    let r = app
        .post(
            &format!("/users/{admin_id}/deactivate"),
            Some(&admin),
            json!({}),
        )
        .await;
    assert_eq!(r.body["code"], "cannot_deactivate_self");

    let r = app
        .post(
            &format!("/users/{eve_id}/deactivate"),
            Some(&admin),
            json!({}),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    assert_eq!(
        app.get("/me", &eve_cookie).await.status,
        StatusCode::UNAUTHORIZED
    );
}

#[sqlx::test]
async fn password_reset_revokes_sessions(opts: PgPoolOptions, conn: PgConnectOptions) {
    let app = app(opts, conn).await;
    let (admin, _) = app.admin("Acme", "ada@acme.test").await;
    let r = app
        .post(
            "/auth/password/forgot",
            None,
            json!({ "email": "nobody@x.test" }),
        )
        .await;
    assert_eq!(r.status, StatusCode::ACCEPTED);
    let r = app
        .post(
            "/auth/password/forgot",
            None,
            json!({ "email": "ada@acme.test" }),
        )
        .await;
    assert_eq!(r.status, StatusCode::ACCEPTED);

    let payload: serde_json::Value = sqlx::query_scalar(
        "select payload from outbox where payload->'template'->>'name' = 'password_reset'",
    )
    .fetch_one(&app.db)
    .await
    .unwrap();
    let token = payload["template"]["link"]
        .as_str()
        .unwrap()
        .split("token=")
        .nth(1)
        .unwrap()
        .to_string();

    let r = app
        .post(
            "/auth/password/reset",
            None,
            json!({ "token": token, "password": "a brand new password" }),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    assert_eq!(
        app.get("/me", &admin).await.status,
        StatusCode::UNAUTHORIZED
    );
    let r = app
        .post(
            "/auth/password/reset",
            None,
            json!({ "token": token, "password": "a brand new password" }),
        )
        .await;
    assert_eq!(r.body["code"], "invalid_token");
}

#[sqlx::test]
async fn idempotency_replays_and_detects_mismatch(opts: PgPoolOptions, conn: PgConnectOptions) {
    use savms::idempotency::{check, store, Outcome};
    let app = app(opts, conn).await;
    let (_a, tenant) = app.admin("Acme", "ada@acme.test").await;
    let tenant = tenant.parse().unwrap();
    let body = json!({ "x": 1 });

    let mut tx = savms::db::tenant_tx(&app.db, tenant, None).await.unwrap();
    assert!(matches!(
        check(&mut tx, tenant, "k1", &body).await.unwrap(),
        Outcome::New
    ));
    store(&mut tx, tenant, "k1", &body, 201, &json!({ "id": "abc" }))
        .await
        .unwrap();
    tx.commit().await.unwrap();

    let mut tx = savms::db::tenant_tx(&app.db, tenant, None).await.unwrap();
    match check(&mut tx, tenant, "k1", &body).await.unwrap() {
        Outcome::Replay { status, body } => {
            assert_eq!(status, 201);
            assert_eq!(body["id"], "abc");
        }
        Outcome::New => panic!("expected replay"),
    }
    assert!(check(&mut tx, tenant, "k1", &json!({ "x": 2 }))
        .await
        .is_err());
}

#[sqlx::test]
async fn outbox_retries_failed_deliveries(opts: PgPoolOptions, conn: PgConnectOptions) {
    let app = app(opts, conn).await;
    app.post(
        "/auth/password/forgot",
        None,
        json!({ "email": "nobody@x.test" }),
    )
    .await;
    app.admin("Acme", "ada@acme.test").await;
    app.post(
        "/auth/password/forgot",
        None,
        json!({ "email": "ada@acme.test" }),
    )
    .await;

    let n =
        savms::outbox::dispatch_batch(&app.db, 10, |_| async { Err(anyhow::anyhow!("smtp down")) })
            .await
            .unwrap();
    assert_eq!(n, 1);
    let (attempts, status): (i32, String) = sqlx::query_as("select attempts, status from outbox")
        .fetch_one(&app.db)
        .await
        .unwrap();
    assert_eq!((attempts, status.as_str()), (1, "pending"));
    // Not due yet, so nothing is picked up again immediately.
    let n = savms::outbox::dispatch_batch(&app.db, 10, |_| async { Ok(()) })
        .await
        .unwrap();
    assert_eq!(n, 0);
}
