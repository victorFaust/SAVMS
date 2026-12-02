//! Test harness: each test gets a fresh database (via `#[sqlx::test]`), migrated as the owner,
//! while the app pool connects as `savms_app` so row-level security is exercised for real.

#![allow(dead_code)]

use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use savms::config::Config;
use savms::http::rate_limit::RateLimiter;
use savms::AppState;
use serde_json::{json, Value};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{Executor, PgPool};
use tower::ServiceExt;

pub async fn app_pool(opts: PgPoolOptions, conn: PgConnectOptions) -> PgPool {
    opts.after_connect(|c, _| {
        Box::pin(async move {
            c.execute("set role savms_app").await?;
            Ok(())
        })
    })
    .connect_with(conn)
    .await
    .expect("connect as savms_app")
}

pub struct TestApp {
    pub router: Router,
    pub db: PgPool,
}

impl TestApp {
    pub fn new(db: PgPool) -> Self {
        let state = AppState {
            db: db.clone(),
            config: Arc::new(Config::for_tests()),
            rate_limiter: Arc::new(RateLimiter::new(1000, Duration::from_secs(60))),
        };
        Self {
            router: savms::http::build_router(state),
            db,
        }
    }

    pub async fn request(
        &self,
        method: Method,
        path: &str,
        cookie: Option<&str>,
        body: Option<Value>,
    ) -> Resp {
        let mut req = Request::builder()
            .method(method)
            .uri(format!("/api/v1{path}"));
        if let Some(c) = cookie {
            req = req.header(header::COOKIE, c);
        }
        let req = match body {
            Some(b) => req
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(b.to_string())),
            None => req.body(Body::empty()),
        }
        .unwrap();
        let res = self.router.clone().oneshot(req).await.unwrap();
        let status = res.status();
        let cookie = res
            .headers()
            .get_all(header::SET_COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .find(|v| v.starts_with("savms_session=") && !v.starts_with("savms_session=;"))
            .map(|v| v.split(';').next().unwrap().to_string());
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        Resp {
            status,
            body,
            cookie,
        }
    }

    pub async fn get(&self, path: &str, cookie: &str) -> Resp {
        self.request(Method::GET, path, Some(cookie), None).await
    }

    pub async fn post(&self, path: &str, cookie: Option<&str>, body: Value) -> Resp {
        self.request(Method::POST, path, cookie, Some(body)).await
    }

    /// Signs up a tenant and enrols the admin in MFA. Returns (session cookie, tenant id).
    pub async fn admin(&self, org: &str, email: &str) -> (String, String) {
        let r = self
            .post(
                "/tenants",
                None,
                json!({ "organisation_name": org, "full_name": "Ada Admin", "email": email,
                        "password": "correct horse battery", "locale": "en" }),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
        let tenant = r.body["tenant_id"].as_str().unwrap().to_string();
        let cookie = r.cookie.unwrap();
        let cookie = self.enrol_mfa(&cookie, email).await;
        (cookie, tenant)
    }

    pub async fn enrol_mfa(&self, cookie: &str, email: &str) -> String {
        let r = self
            .post("/auth/mfa/enrolment", Some(cookie), json!({}))
            .await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        let secret = r.body["secret"].as_str().unwrap();
        let code = totp(secret, email);
        let r = self
            .post(
                "/auth/mfa/enrolment/confirm",
                Some(cookie),
                json!({ "code": code }),
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        r.cookie.expect("session rotated after enrolment")
    }

    pub async fn create_site(&self, cookie: &str, name: &str) -> String {
        let r = self
            .post(
                "/sites",
                Some(cookie),
                json!({ "name": name, "timezone": "Africa/Lagos" }),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
        r.body["id"].as_str().unwrap().to_string()
    }
}

pub struct Resp {
    pub status: StatusCode,
    pub body: Value,
    pub cookie: Option<String>,
}

pub fn totp(secret: &str, email: &str) -> String {
    let bytes = totp_rs::Secret::Encoded(secret.into()).to_bytes().unwrap();
    totp_rs::TOTP::new(
        totp_rs::Algorithm::SHA1,
        6,
        1,
        30,
        bytes,
        Some("SAVMS".into()),
        email.into(),
    )
    .unwrap()
    .generate_current()
    .unwrap()
}
