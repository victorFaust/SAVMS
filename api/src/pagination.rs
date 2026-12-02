//! Opaque cursor pagination over `(created_at, id)`.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::error::AppError;

#[derive(Deserialize, IntoParams)]
pub struct PageParams {
    pub cursor: Option<String>,
    pub limit: Option<i64>,
}

impl PageParams {
    pub fn limit(&self) -> i64 {
        self.limit.unwrap_or(50).clamp(1, 200)
    }

    pub fn decode(&self) -> Result<Option<(DateTime<Utc>, Uuid)>, AppError> {
        let Some(c) = &self.cursor else {
            return Ok(None);
        };
        let bad = || AppError::BadRequest("invalid cursor".into());
        let raw = URL_SAFE_NO_PAD.decode(c).map_err(|_| bad())?;
        let s = String::from_utf8(raw).map_err(|_| bad())?;
        let (ts, id) = s.split_once('|').ok_or_else(bad)?;
        Ok(Some((
            DateTime::parse_from_rfc3339(ts)
                .map_err(|_| bad())?
                .with_timezone(&Utc),
            Uuid::parse_str(id).map_err(|_| bad())?,
        )))
    }
}

pub fn encode(created_at: DateTime<Utc>, id: Uuid) -> String {
    URL_SAFE_NO_PAD.encode(format!("{}|{}", created_at.to_rfc3339(), id))
}

#[derive(Serialize, ToSchema)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub next_cursor: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_roundtrip() {
        let now = Utc::now();
        let id = Uuid::now_v7();
        let p = PageParams {
            cursor: Some(encode(now, id)),
            limit: None,
        };
        let (ts, got) = p.decode().unwrap().unwrap();
        assert_eq!(got, id);
        assert_eq!(ts.timestamp_micros(), now.timestamp_micros());
    }

    #[test]
    fn rejects_garbage() {
        let p = PageParams {
            cursor: Some("!!".into()),
            limit: None,
        };
        assert!(p.decode().is_err());
    }
}
