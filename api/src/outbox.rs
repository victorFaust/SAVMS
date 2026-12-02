//! Transactional outbox. Side effects are enqueued in the same transaction as the state
//! change and dispatched by the worker with retries.

use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

use crate::db::{new_id, Tx};

pub const MAX_ATTEMPTS: i32 = 8;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Message {
    Email(crate::email::EmailMessage),
}

impl Message {
    fn kind(&self) -> &'static str {
        match self {
            Message::Email(_) => "email",
        }
    }
}

pub async fn enqueue(tx: &mut Tx, tenant_id: Option<Uuid>, msg: &Message) -> sqlx::Result<()> {
    sqlx::query("insert into outbox (id, tenant_id, kind, payload) values ($1, $2, $3, $4)")
        .bind(new_id())
        .bind(tenant_id)
        .bind(msg.kind())
        .bind(serde_json::to_value(msg).expect("outbox message serializes"))
        .execute(&mut **tx)
        .await?;
    Ok(())
}

#[derive(sqlx::FromRow)]
pub struct Row {
    pub id: Uuid,
    pub payload: Value,
    pub attempts: i32,
}

/// Exponential backoff: 30s, 1m, 2m, 4m ... capped at 1h.
pub fn backoff(attempts: i32) -> Duration {
    let secs = 30i64.saturating_mul(1i64 << attempts.clamp(0, 7));
    Duration::seconds(secs.min(3600))
}

/// Claims due messages and dispatches each with `handler`. Safe to run from many workers
/// concurrently (`FOR UPDATE SKIP LOCKED`). Returns the number processed.
pub async fn dispatch_batch<F, Fut>(pool: &PgPool, batch: i64, handler: F) -> anyhow::Result<usize>
where
    F: Fn(Message) -> Fut,
    Fut: std::future::Future<Output = anyhow::Result<()>>,
{
    let mut tx = pool.begin().await?;
    let rows: Vec<Row> = sqlx::query_as(
        "select id, payload, attempts from outbox
         where status = 'pending' and next_attempt_at <= now()
         order by next_attempt_at
         limit $1
         for update skip locked",
    )
    .bind(batch)
    .fetch_all(&mut *tx)
    .await?;

    let n = rows.len();
    for row in rows {
        let result = match serde_json::from_value::<Message>(row.payload) {
            Ok(msg) => handler(msg).await,
            Err(e) => Err(anyhow::anyhow!("undecodable payload: {e}")),
        };
        match result {
            Ok(()) => {
                sqlx::query("update outbox set status = 'sent', sent_at = now(), attempts = attempts + 1 where id = $1")
                    .bind(row.id)
                    .execute(&mut *tx)
                    .await?;
            }
            Err(e) => {
                let attempts = row.attempts + 1;
                let dead = attempts >= MAX_ATTEMPTS;
                if dead {
                    tracing::error!(outbox_id = %row.id, error = %e, "outbox message dead-lettered");
                } else {
                    tracing::warn!(outbox_id = %row.id, error = %e, attempts, "outbox delivery failed");
                }
                sqlx::query(
                    "update outbox set attempts = $2, last_error = $3, next_attempt_at = $4,
                            status = case when $5 then 'dead' else 'pending' end
                     where id = $1",
                )
                .bind(row.id)
                .bind(attempts)
                .bind(e.to_string())
                .bind(Utc::now() + backoff(attempts))
                .bind(dead)
                .execute(&mut *tx)
                .await?;
            }
        }
    }
    tx.commit().await?;
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_grows_and_caps() {
        assert_eq!(backoff(0).num_seconds(), 30);
        assert_eq!(backoff(1).num_seconds(), 60);
        assert_eq!(backoff(20).num_seconds(), 3600);
    }
}
