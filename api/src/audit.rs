//! Append-only audit events, written in the same transaction as the change.

use serde_json::Value;
use uuid::Uuid;

use crate::db::{new_id, Tx};
use crate::http::correlation::current_correlation_id;

pub struct AuditEvent<'a> {
    pub tenant_id: Option<Uuid>,
    pub actor_type: &'a str,
    pub actor_id: Option<Uuid>,
    pub action: &'a str,
    pub target_type: Option<&'a str>,
    pub target_id: Option<Uuid>,
    /// Never include secrets, tokens or biometric data.
    pub details: Value,
}

impl<'a> AuditEvent<'a> {
    pub fn user(tenant_id: Uuid, actor: Uuid, action: &'a str) -> Self {
        Self {
            tenant_id: Some(tenant_id),
            actor_type: "user",
            actor_id: Some(actor),
            action,
            target_type: None,
            target_id: None,
            details: Value::Object(Default::default()),
        }
    }

    pub fn target(mut self, kind: &'a str, id: Uuid) -> Self {
        self.target_type = Some(kind);
        self.target_id = Some(id);
        self
    }

    pub fn details(mut self, details: Value) -> Self {
        self.details = details;
        self
    }
}

pub async fn record(tx: &mut Tx, e: AuditEvent<'_>) -> sqlx::Result<()> {
    sqlx::query(
        "insert into audit_events
           (id, tenant_id, actor_type, actor_id, action, target_type, target_id, correlation_id, details)
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(new_id())
    .bind(e.tenant_id)
    .bind(e.actor_type)
    .bind(e.actor_id)
    .bind(e.action)
    .bind(e.target_type)
    .bind(e.target_id)
    .bind(current_correlation_id())
    .bind(e.details)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
