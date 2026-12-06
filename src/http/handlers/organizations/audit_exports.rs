use laravel::http::Download;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::audit;
use crate::http::handlers::organizations::audit_logs::{AuditFilters, filtered};
use crate::http::handlers::organizations::managed;
use crate::models::{AuditLog, User};

const MAX_ROWS: u64 = 10_000;

pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<AuditFilters>,
) -> laravel::Result<Download> {
    let organization = managed(&user, filters.organization, "audit.read").await?;
    let logs = filtered(&organization, &filters)?
        .with(AuditLog::actor)
        .latest(AuditLog::created_at)
        .order_by(AuditLog::id.desc())
        .limit(MAX_ROWS)
        .get()
        .await?;

    let mut csv =
        String::from("created_at,action,severity,entity_type,entity_id,actor_name,actor_email,ip_address,metadata\n");
    for log in &logs {
        let actor = log.actor.as_ref();
        let row = [
            log.created_at.to_string(),
            log.action.clone(),
            log.severity.clone(),
            log.entity_type.clone(),
            log.entity_id.clone().unwrap_or_default(),
            actor.map(|actor| actor.name.clone()).unwrap_or_default(),
            actor.map(|actor| actor.email.clone()).unwrap_or_default(),
            log.ip_address.clone().unwrap_or_default(),
            log.metadata.as_ref().map(|value| value.to_string()).unwrap_or_default(),
        ];
        csv.push_str(&row.iter().map(|cell| csv_cell(cell)).collect::<Vec<_>>().join(","));
        csv.push('\n');
    }

    audit::log(
        Some(organization.id),
        Some(user.id),
        "audit.exported",
        "organization",
        organization.id,
        json!({ "rows": logs.len(), "filters": filters }),
    )
    .await?;

    Ok(Download::new(format!("{}-audit-log.csv", organization.slug), csv))
}

/// Quotes a CSV cell and neutralises spreadsheet formula prefixes...
fn csv_cell(value: &str) -> String {
    let value = if value.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{value}")
    } else {
        value.to_owned()
    };

    format!("\"{}\"", value.replace('"', "\"\""))
}
