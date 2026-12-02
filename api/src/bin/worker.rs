//! Background worker: dispatches the transactional outbox (emails today; more job kinds later).

use std::sync::Arc;
use std::time::Duration;

use savms::config::Config;
use savms::db;
use savms::email::EmailSender;
use savms::outbox::{self, Message};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let _ = dotenvy::dotenv();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,sqlx=warn".into()),
        )
        .json()
        .init();

    let config = Config::from_env()?;
    let pool = db::connect(&config.database_url).await?;
    let email = Arc::new(EmailSender::new(&config.email)?);
    tracing::info!(smtp_host = %config.email.host, "worker started");

    let mut shutdown = Box::pin(tokio::signal::ctrl_c());
    loop {
        let email = email.clone();
        let processed = outbox::dispatch_batch(&pool, 20, move |msg| {
            let email = email.clone();
            async move {
                match msg {
                    Message::Email(m) => email.send(&m).await,
                }
            }
        })
        .await;

        let idle = match processed {
            Ok(0) => true,
            Ok(n) => {
                tracing::info!(processed = n, "outbox batch dispatched");
                false
            }
            Err(e) => {
                tracing::error!(error = ?e, "outbox dispatch failed");
                true
            }
        };
        if idle {
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(2)) => {}
                _ = &mut shutdown => break,
            }
        }
    }
    tracing::info!("worker stopped");
    Ok(())
}
