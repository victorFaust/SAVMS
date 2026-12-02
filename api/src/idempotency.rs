//! Idempotency keys for mutating endpoints (used from Phase 1 onwards).
//!
//! Same key + same payload returns the stored response; same key + different payload is a
//! conflict. Call [`check`] at the start of the handler's transaction and [`store`] before commit.

use serde_json::Value;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::db::Tx;
use crate::error::AppError;

pub enum Outcome {
    /// First time we see this key: proceed.
    New,
    /// Seen before with the same payload: return this response.
    Replay { status: u16, body: Value },
}

pub fn request_hash(body: &Value) -> Vec<u8> {
    Sha256::digest(body.to_string().as_bytes()).to_vec()
}

pub async fn check(
    tx: &mut Tx,
    tenant: Uuid,
    key: &str,
    body: &Value,
) -> Result<Outcome, AppError> {
    if key.is_empty() || key.len() > 200 {
        return Err(AppError::BadRequest("invalid Idempotency-Key".into()));
    }
    // Serialise concurrent requests with the same key.
    sqlx::query("select pg_advisory_xact_lock(hashtextextended($1 || ':' || $2, 0))")
        .bind(tenant.to_string())
        .bind(key)
        .execute(&mut **tx)
        .await?;
    let row: Option<(Vec<u8>, i32, Value)> = sqlx::query_as(
        "select request_hash, response_status, response_body from idempotency_keys
         where tenant_id = $1 and key = $2",
    )
    .bind(tenant)
    .bind(key)
    .fetch_optional(&mut **tx)
    .await?;
    match row {
        None => Ok(Outcome::New),
        Some((hash, status, body_stored)) if hash == request_hash(body) => Ok(Outcome::Replay {
            status: status as u16,
            body: body_stored,
        }),
        Some(_) => Err(AppError::conflict(
            "idempotency_key_reused",
            "this Idempotency-Key was used with a different request",
        )),
    }
}

pub async fn store(
    tx: &mut Tx,
    tenant: Uuid,
    key: &str,
    request: &Value,
    status: u16,
    response: &Value,
) -> sqlx::Result<()> {
    sqlx::query(
        "insert into idempotency_keys (tenant_id, key, request_hash, response_status, response_body)
         values ($1, $2, $3, $4, $5)",
    )
    .bind(tenant)
    .bind(key)
    .bind(request_hash(request))
    .bind(status as i32)
    .bind(response)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
