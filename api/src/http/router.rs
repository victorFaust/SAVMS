use std::time::Duration;

use axum::extract::State;
use axum::http::{header, HeaderValue, StatusCode};
use axum::routing::get;
use axum::{middleware, Json, Router};
use serde_json::json;
use tower_http::catch_panic::CatchPanicLayer;
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::TraceLayer;
use utoipa::OpenApi;
use utoipa_axum::router::OpenApiRouter;

use super::{correlation, rate_limit};
use crate::modules::{identity, tenancy};
use crate::AppState;

#[derive(OpenApi)]
#[openapi(
    info(title = "SAVMS API", version = "1.0.0", description = "Staff Attendance & Visitor Management"),
    servers((url = "/api/v1")),
    tags((name = "auth"), (name = "identity"), (name = "tenancy"))
)]
struct ApiDoc;

fn api(state: &AppState) -> OpenApiRouter<AppState> {
    let public = identity::public_router()
        .merge(tenancy::public_router())
        .layer(middleware::from_fn_with_state(
            state.clone(),
            rate_limit::middleware,
        ));
    OpenApiRouter::with_openapi(ApiDoc::openapi())
        .merge(public)
        .merge(identity::router())
        .merge(tenancy::router())
}

/// The generated OpenAPI document (paths are relative to `/api/v1`).
pub fn openapi() -> utoipa::openapi::OpenApi {
    let state_free = OpenApiRouter::<AppState>::with_openapi(ApiDoc::openapi())
        .merge(identity::public_router())
        .merge(tenancy::public_router())
        .merge(identity::router())
        .merge(tenancy::router());
    state_free.split_for_parts().1
}

async fn live() -> Json<serde_json::Value> {
    Json(json!({ "status": "ok" }))
}

async fn ready(State(state): State<AppState>) -> (StatusCode, Json<serde_json::Value>) {
    match sqlx::query("select 1").execute(&state.db).await {
        Ok(_) => (StatusCode::OK, Json(json!({ "status": "ok" }))),
        Err(_) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "status": "database_unavailable" })),
        ),
    }
}

pub fn build_router(state: AppState) -> Router {
    let (api_router, spec) = api(&state).split_for_parts();
    let spec_json = serde_json::to_value(&spec).expect("openapi serializes");

    Router::new()
        .route("/health/live", get(live))
        .route("/health/ready", get(ready))
        .route(
            "/api/v1/openapi.json",
            get(move || async move { Json(spec_json.clone()) }),
        )
        .nest("/api/v1", api_router)
        .with_state(state)
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_FRAME_OPTIONS,
            HeaderValue::from_static("DENY"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::REFERRER_POLICY,
            HeaderValue::from_static("no-referrer"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        ))
        .layer(RequestBodyLimitLayer::new(1024 * 1024))
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            Duration::from_secs(30),
        ))
        .layer(TraceLayer::new_for_http())
        .layer(middleware::from_fn(correlation::middleware))
        .layer(CatchPanicLayer::new())
}
