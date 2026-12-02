//! Database pool and tenant-scoped transactions.
//!
//! Every unit of work that touches tenant data must run inside [`tenant_tx`], which sets
//! `app.tenant_id` / `app.user_id` for the transaction so PostgreSQL row-level security
//! filters rows even if a query forgets its `tenant_id` predicate.

use anyhow::Context;
use sqlx::postgres::PgPoolOptions;
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

pub type Tx = Transaction<'static, Postgres>;

pub async fn connect(url: &str) -> anyhow::Result<PgPool> {
    PgPoolOptions::new()
        .max_connections(20)
        .acquire_timeout(std::time::Duration::from_secs(5))
        .connect(url)
        .await
        .context("connecting to database")
}

pub async fn migrate(owner_url: &str) -> anyhow::Result<()> {
    let pool = connect(owner_url).await?;
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .context("running migrations")?;
    pool.close().await;
    Ok(())
}

async fn set_context(tx: &mut Tx, tenant: Option<Uuid>, user: Option<Uuid>) -> sqlx::Result<()> {
    sqlx::query(
        "select set_config('app.tenant_id', $1, true), set_config('app.user_id', $2, true)",
    )
    .bind(tenant.map(|t| t.to_string()).unwrap_or_default())
    .bind(user.map(|u| u.to_string()).unwrap_or_default())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Transaction scoped to one tenant (and optionally the acting user).
pub async fn tenant_tx(pool: &PgPool, tenant: Uuid, user: Option<Uuid>) -> sqlx::Result<Tx> {
    let mut tx = pool.begin().await?;
    set_context(&mut tx, Some(tenant), user).await?;
    Ok(tx)
}

/// Transaction with only the user context (lists the user's own memberships).
pub async fn user_tx(pool: &PgPool, user: Uuid) -> sqlx::Result<Tx> {
    let mut tx = pool.begin().await?;
    set_context(&mut tx, None, Some(user)).await?;
    Ok(tx)
}

pub fn new_id() -> Uuid {
    Uuid::now_v7()
}
