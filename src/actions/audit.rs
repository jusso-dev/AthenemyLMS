use laravel::model::create;
use serde_json::Value;

use crate::models::AuditLog;

pub async fn log(
    organization_id: Option<i64>,
    actor_id: Option<i64>,
    action: &str,
    entity_type: &str,
    entity_id: impl ToString,
    metadata: Value,
) -> laravel::Result<()> {
    create!(AuditLog {
        organization_id,
        actor_id,
        action,
        entity_type,
        entity_id: entity_id.to_string(),
        metadata,
    })
    .await?;

    Ok(())
}
