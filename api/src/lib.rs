//! SAVMS API: modular monolith. See docs/backend/00-overview.md.

pub mod audit;
pub mod auth;
pub mod authz;
pub mod config;
pub mod crypto;
pub mod db;
pub mod email;
pub mod error;
pub mod http;
pub mod idempotency;
pub mod modules;
pub mod outbox;
pub mod pagination;

use std::sync::Arc;

#[derive(Clone)]
pub struct AppState {
    pub db: sqlx::PgPool,
    pub config: Arc<config::Config>,
    pub rate_limiter: Arc<http::rate_limit::RateLimiter>,
}
