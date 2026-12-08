use laravel::model::create;
use serde_json::Value;

use crate::jobs::automations::DispatchLearningEvents;
use crate::models::LearningEvent;

pub struct NewEvent<'a> {
    pub kind: &'a str,
    pub organization_id: Option<i64>,
    pub user_id: Option<i64>,
    pub course_id: Option<i64>,
    pub payload: Value,
    pub idempotency_key: Option<String>,
}

/// Records an outbox event; automation and webhook fan-out happen in the dispatch job.
pub async fn record(event: NewEvent<'_>) -> laravel::Result<()> {
    if let Some(key) = &event.idempotency_key {
        let exists = LearningEvent::query()
            .filter(LearningEvent::idempotency_key.eq(key.as_str()))
            .filter(match event.organization_id {
                Some(id) => LearningEvent::organization_id.eq(id),
                None => LearningEvent::organization_id.is_null(),
            })
            .exists()
            .await?;

        if exists {
            return Ok(());
        }
    }

    create!(LearningEvent {
        kind: event.kind,
        organization_id: event.organization_id,
        user_id: event.user_id,
        course_id: event.course_id,
        payload: event.payload,
        idempotency_key: event.idempotency_key,
    })
    .await?;

    DispatchLearningEvents.dispatch().await?;

    Ok(())
}
