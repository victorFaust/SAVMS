//! In-memory fixed-window rate limiter for sensitive endpoints (login, reset, public tokens).
//! Per-instance only; a Redis-backed limiter can replace it when we run more than one instance.

use std::net::SocketAddr;
use std::time::{Duration, Instant};

use axum::extract::{ConnectInfo, Request, State};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use dashmap::DashMap;

use crate::error::AppError;
use crate::AppState;

pub struct RateLimiter {
    window: Duration,
    max: u32,
    hits: DashMap<String, (Instant, u32)>,
}

impl RateLimiter {
    pub fn new(max: u32, window: Duration) -> Self {
        Self {
            window,
            max,
            hits: DashMap::new(),
        }
    }

    /// Records a hit for `key`; returns false when over the limit.
    pub fn check(&self, key: &str) -> bool {
        let now = Instant::now();
        let mut entry = self.hits.entry(key.to_string()).or_insert((now, 0));
        if now.duration_since(entry.0) >= self.window {
            *entry = (now, 0);
        }
        entry.1 += 1;
        entry.1 <= self.max
    }
}

fn client_ip(req: &Request) -> String {
    // The web app proxies /api to us; trust the first X-Forwarded-For hop in that setup.
    if let Some(xff) = req
        .headers()
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
    {
        if let Some(first) = xff.split(',').next() {
            return first.trim().to_string();
        }
    }
    req.extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|c| c.0.ip().to_string())
        .unwrap_or_else(|| "unknown".into())
}

pub async fn middleware(State(state): State<AppState>, req: Request, next: Next) -> Response {
    let key = format!("{}:{}", client_ip(&req), req.uri().path());
    if !state.rate_limiter.check(&key) {
        return AppError::TooManyRequests.into_response();
    }
    next.run(req).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_after_max() {
        let rl = RateLimiter::new(2, Duration::from_secs(60));
        assert!(rl.check("a"));
        assert!(rl.check("a"));
        assert!(!rl.check("a"));
        assert!(rl.check("b"));
    }
}
