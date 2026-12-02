use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use savms::config::Config;
use savms::http::rate_limit::RateLimiter;
use savms::{db, http, AppState};

fn init_tracing() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,sqlx=warn,tower_http=info".into()),
        )
        .json()
        .init();
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let _ = dotenvy::dotenv();
    init_tracing();
    let config = Config::from_env()?;

    if let Some(owner) = &config.migration_database_url {
        db::migrate(owner).await?;
        tracing::info!("migrations applied");
    }

    let state = AppState {
        db: db::connect(&config.database_url).await?,
        rate_limiter: Arc::new(RateLimiter::new(10, Duration::from_secs(60))),
        config: Arc::new(config),
    };
    let addr = state.config.bind_addr.clone();
    let app = http::build_router(state);

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    tracing::info!(%addr, "SAVMS API listening");
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async {
        let _ = tokio::signal::ctrl_c().await;
        tracing::info!("shutting down");
    })
    .await?;
    Ok(())
}
