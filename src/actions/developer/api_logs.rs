use laravel::db;
use laravel::model::create;
use laravel::prelude::*;

use crate::models::ApiRequestLog;

pub const RETENTION_DAYS: i64 = 30;

pub struct Entry<'a> {
    pub organization_id: i64,
    pub api_key_id: i64,
    pub method: &'a str,
    pub path: &'a str,
    pub status: u16,
    pub duration_ms: i32,
    pub request_id: &'a str,
    pub idempotent_replay: bool,
}

/// Records one authenticated API request. Bodies, query strings, and headers are never stored.
pub async fn record(entry: Entry<'_>) -> laravel::Result<()> {
    let path: String = entry.path.chars().take(512).collect();
    create!(ApiRequestLog {
        organization_id: entry.organization_id,
        api_key_id: Some(entry.api_key_id),
        method: entry.method,
        path,
        status: i32::from(entry.status),
        duration_ms: entry.duration_ms,
        request_id: Some(entry.request_id.to_owned()).filter(|id| !id.is_empty()),
        idempotent_replay: entry.idempotent_replay,
    })
    .await?;

    Ok(())
}

/// Deletes request logs past retention and idempotency records past their 24-hour window.
pub async fn purge() -> laravel::Result<u64> {
    let cutoff = (laravel::now() - RETENTION_DAYS.days()).timestamp();
    let now = laravel::now().timestamp();

    let logs = db::query!("DELETE FROM api_request_logs WHERE created_at < {cutoff}")
        .delete()
        .await?;
    db::query!("DELETE FROM api_idempotency_keys WHERE expires_at <= {now}")
        .delete()
        .await?;

    Ok(logs)
}
