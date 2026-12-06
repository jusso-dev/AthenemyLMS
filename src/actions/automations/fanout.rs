use laravel::db;
use serde_json::{Value, json};

use crate::actions::automations::condition_course_id;
use crate::actions::developer::webhooks;
use crate::models::{AutomationRule, LearningEvent, WebhookEndpoint};

/// Events produced by the scheduled scans; they target one rule and only explicitly subscribed endpoints.
const SCAN_EVENTS: &[&str] = &[
    "learner.inactive",
    "enrollment.due_soon",
    "enrollment.overdue",
    "course.overdue",
];

#[derive(Default, Debug)]
pub struct FanOut {
    pub events: usize,
    pub runs: Vec<i64>,
    pub deliveries: Vec<i64>,
}

/// Claims undispatched events (skipping rows another worker holds), creates one automation run per
/// matching rule and one webhook delivery per subscribed endpoint, and marks the events dispatched,
/// all in one transaction so a failure leaves the events for the next sweep.
pub async fn dispatch_pending(limit: i64) -> laravel::Result<FanOut> {
    db::transaction(async |_| {
        let ids = db::query!(
            "SELECT id FROM learning_events
             WHERE dispatched_at IS NULL
             ORDER BY id
             LIMIT {limit}
             FOR UPDATE SKIP LOCKED"
        )
        .select_as::<i64>()
        .await?;

        let mut result = FanOut::default();
        if ids.is_empty() {
            return Ok(result);
        }

        let events = LearningEvent::query()
            .filter(LearningEvent::id.is_in(ids.clone()))
            .get()
            .await?;
        for event in &events {
            fan_out(event, &mut result).await?;
        }

        let now = laravel::now().timestamp();
        db::query!("UPDATE learning_events SET dispatched_at = {now} WHERE id IN ({...ids})")
            .update()
            .await?;
        result.events = events.len();

        Ok(result)
    })
    .await
}

async fn fan_out(event: &LearningEvent, result: &mut FanOut) -> laravel::Result<()> {
    let Some(organization_id) = event.organization_id else {
        return Ok(());
    };

    let targeted_rule = event.payload.get("rule_id").and_then(Value::as_i64);
    let rules = AutomationRule::query()
        .filter(AutomationRule::organization_id.eq(organization_id))
        .filter(AutomationRule::enabled.eq(true))
        .filter(AutomationRule::event_type.eq(event.kind.as_str()))
        .get()
        .await?;

    for rule in rules {
        if targeted_rule.is_some_and(|rule_id| rule_id != rule.id) {
            continue;
        }
        if condition_course_id(&rule.config).is_some_and(|course_id| event.course_id != Some(course_id)) {
            continue;
        }

        let (rule_id, event_id, now) = (rule.id, event.id, laravel::now().timestamp());
        let metadata = json!({ "action_type": rule.action_type, "event_type": event.kind });
        let run_id = db::query!(
            "INSERT INTO automation_runs
                (organization_id, automation_rule_id, learning_event_id, status, attempts, metadata, created_at, updated_at)
             VALUES ({organization_id}, {rule_id}, {event_id}, 'pending', 0, {metadata}, {now}, {now})
             ON CONFLICT (automation_rule_id, learning_event_id) DO NOTHING
             RETURNING id"
        )
        .insert_returning_id()
        .await?;
        result.runs.extend(run_id);
    }

    let endpoints = WebhookEndpoint::query()
        .filter(WebhookEndpoint::organization_id.eq(organization_id))
        .filter(WebhookEndpoint::active.eq(true))
        .get()
        .await?;

    let event_key = format!("le_{}", event.id);
    let mut data = event.payload.clone();
    if let Some(object) = data.as_object_mut() {
        object.insert("user_id".into(), json!(event.user_id));
        object.insert("course_id".into(), json!(event.course_id));
    }
    let body = webhooks::payload(&event.kind, &event_key, organization_id, data);

    for endpoint in endpoints.iter().filter(|endpoint| subscribed(endpoint, &event.kind)) {
        let delivery = webhooks::enqueue(endpoint.id, &event.kind, &event_key, &body, Some(event.id)).await?;
        result.deliveries.extend(delivery);
    }

    Ok(())
}

fn subscribed(endpoint: &WebhookEndpoint, event_type: &str) -> bool {
    if SCAN_EVENTS.contains(&event_type) {
        return endpoint
            .event_types
            .as_array()
            .is_some_and(|types| types.iter().any(|subscribed| subscribed == event_type));
    }
    endpoint.subscribes_to(event_type)
}
