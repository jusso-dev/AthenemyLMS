use laravel::auth::Authenticated;
use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::json;

use crate::actions::developer::api_logs::RETENTION_DAYS;
use crate::models::User;
use crate::support::developer::organizations;
use crate::support::filters::DateRange;

#[laravel::query]
pub struct LogFilters {
    pub organization: Option<i64>,
    pub status: Option<String>,
    pub key: Option<i64>,
    pub from: Option<String>,
    pub to: Option<String>,
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u32,
}

#[derive(Serialize, db::FromRow)]
struct LogRow {
    id: i64,
    api_key_id: Option<i64>,
    key_name: Option<String>,
    key_prefix: Option<String>,
    method: String,
    path: String,
    status: i32,
    duration_ms: i32,
    request_id: Option<String>,
    idempotent_replay: bool,
    created_at: Timestamp,
}

const PER_PAGE: i64 = 50;

/// Request logs for the organisation's API keys, newest first, kept for 30 days.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    laravel::http::Query(filters): laravel::http::Query<LogFilters>,
) -> laravel::Result<Page> {
    let (organization, organizations) =
        organizations::current(&user, filters.organization, organizations::DEVELOPER).await?;
    let organization_id = organization.id;
    let range = DateRange::parse(filters.from.as_deref(), filters.to.as_deref());
    let (from, to) = (range.from, range.to);
    let class = match filters.status.as_deref() {
        Some("success") => Some("success"),
        Some("client_error") => Some("client_error"),
        Some("server_error") => Some("server_error"),
        _ => None,
    };
    let key_id = filters.key;
    let page = i64::from(filters.page.max(1));
    let offset = (page - 1) * PER_PAGE;

    let total = db::query!(
        "SELECT COUNT(*) FROM api_request_logs l
         WHERE l.organization_id = {organization_id}
           AND ({key_id} IS NULL OR l.api_key_id = {key_id})
           AND ({from} IS NULL OR l.created_at >= {from})
           AND ({to} IS NULL OR l.created_at < {to})
           AND ({class} IS NULL
                OR ({class} = 'success' AND l.status < 400)
                OR ({class} = 'client_error' AND l.status BETWEEN 400 AND 499)
                OR ({class} = 'server_error' AND l.status >= 500))"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);

    let logs = db::query!(
        "SELECT l.id, l.api_key_id, k.name AS key_name, k.key_prefix, l.method, l.path, l.status,
                l.duration_ms, l.request_id, l.idempotent_replay, l.created_at
         FROM api_request_logs l
         LEFT JOIN api_keys k ON k.id = l.api_key_id
         WHERE l.organization_id = {organization_id}
           AND ({key_id} IS NULL OR l.api_key_id = {key_id})
           AND ({from} IS NULL OR l.created_at >= {from})
           AND ({to} IS NULL OR l.created_at < {to})
           AND ({class} IS NULL
                OR ({class} = 'success' AND l.status < 400)
                OR ({class} = 'client_error' AND l.status BETWEEN 400 AND 499)
                OR ({class} = 'server_error' AND l.status >= 500))
         ORDER BY l.id DESC
         LIMIT {PER_PAGE} OFFSET {offset}"
    )
    .select_as::<LogRow>()
    .await?;

    let keys = db::query!(
        "SELECT id, name, key_prefix FROM api_keys WHERE organization_id = {organization_id} ORDER BY id DESC"
    )
    .select()
    .await?
    .into_iter()
    .map(|row| -> laravel::Result<serde_json::Value> {
        Ok(json!({
            "id": row.try_get::<i64>("id")?,
            "name": row.try_get::<String>("name")?,
            "key_prefix": row.try_get::<String>("key_prefix")?,
        }))
    })
    .collect::<laravel::Result<Vec<_>>>()?;

    Ok(inertia::render(
        "developer/ApiLogs",
        props! {
            organization,
            organizations,
            logs,
            keys,
            pagination => json!({ "page": page, "per_page": PER_PAGE, "total": total, "last_page": ((total + PER_PAGE - 1) / PER_PAGE).max(1) }),
            filters => json!({ "status": class, "key": key_id, "from": range.from_input, "to": range.to_input }),
            retention_days => RETENTION_DAYS,
        },
    ))
}
