pub mod notifications;
pub mod rules;
pub mod runs;

use laravel::auth::Authenticated;
use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::{Value, json};

use crate::actions::automations::ACTIONS;
use crate::mail::automations::TEMPLATES;
use crate::models::{AutomationRule, Course, NotificationDelivery, User, WebhookEndpoint};
use crate::support::developer::{EVENT_TYPES, organizations};

#[derive(Serialize)]
struct RuleRow {
    id: i64,
    name: String,
    event_type: String,
    action_type: String,
    enabled: bool,
    config: Value,
    runs: i64,
    failed_runs: i64,
}

#[derive(Serialize, db::FromRow)]
struct RunRow {
    id: i64,
    rule_id: Option<i64>,
    rule_name: Option<String>,
    action_type: Option<String>,
    event_type: Option<String>,
    status: String,
    attempts: i32,
    error: Option<String>,
    next_retry_at: Option<Timestamp>,
    finished_at: Option<Timestamp>,
    created_at: Timestamp,
}

#[derive(Serialize)]
struct NotificationRow {
    id: i64,
    channel: String,
    recipient: String,
    template: String,
    subject: Option<String>,
    status: String,
    error: Option<String>,
    automation_run_id: Option<i64>,
    read_at: Option<Timestamp>,
    sent_at: Option<Timestamp>,
    created_at: Timestamp,
}

#[laravel::query]
pub struct RunFilters {
    pub organization: Option<i64>,
    pub status: Option<String>,
    pub rule: Option<i64>,
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    laravel::http::Query(filters): laravel::http::Query<RunFilters>,
) -> laravel::Result<Page> {
    let (organization, organizations) =
        organizations::current(&user, filters.organization, organizations::AUTOMATIONS).await?;
    let organization_id = organization.id;

    let mut rules = Vec::new();
    for rule in AutomationRule::query()
        .filter(AutomationRule::organization_id.eq(organization_id))
        .order_by(AutomationRule::id)
        .get()
        .await?
    {
        let id = rule.id;
        let counts = db::query!(
            "SELECT COUNT(*) AS runs, COUNT(*) FILTER (WHERE status = 'failed') AS failed
             FROM automation_runs WHERE automation_rule_id = {id}"
        )
        .select_one()
        .await?;
        let (runs, failed_runs) = match counts {
            Some(row) => (row.try_get("runs")?, row.try_get("failed")?),
            None => (0, 0),
        };
        rules.push(RuleRow {
            id,
            name: rule.name,
            event_type: rule.event_type,
            action_type: rule.action_type,
            enabled: rule.enabled,
            config: rule.config,
            runs,
            failed_runs,
        });
    }

    let status = filters.status.clone().filter(|status| !status.is_empty());
    let rule_filter = filters.rule;
    let runs = db::query!(
        "SELECT r.id, r.automation_rule_id AS rule_id, ar.name AS rule_name, ar.action_type, le.type AS event_type,
                r.status, r.attempts, r.error, r.next_retry_at, r.finished_at, r.created_at
         FROM automation_runs r
         LEFT JOIN automation_rules ar ON ar.id = r.automation_rule_id
         LEFT JOIN learning_events le ON le.id = r.learning_event_id
         WHERE r.organization_id = {organization_id}
           AND ({status} IS NULL OR r.status = {status})
           AND ({rule_filter} IS NULL OR r.automation_rule_id = {rule_filter})
         ORDER BY r.id DESC
         LIMIT 50"
    )
    .select_as::<RunRow>()
    .await?;

    let notifications: Vec<NotificationRow> = NotificationDelivery::query()
        .filter(NotificationDelivery::organization_id.eq(organization_id))
        .order_by(NotificationDelivery::id.desc())
        .limit(50)
        .get()
        .await?
        .into_iter()
        .map(|delivery| NotificationRow {
            id: delivery.id,
            channel: delivery.channel,
            recipient: delivery.recipient,
            template: delivery.template,
            subject: delivery.subject,
            status: delivery.status,
            error: delivery.error,
            automation_run_id: delivery.automation_run_id,
            read_at: delivery.read_at,
            sent_at: delivery.sent_at,
            created_at: delivery.created_at,
        })
        .collect();

    let courses: Vec<Value> = Course::query()
        .filter(Course::organization_id.eq(organization_id))
        .order_by(Course::title)
        .get()
        .await?
        .into_iter()
        .map(|course| json!({ "id": course.id, "title": course.title }))
        .collect();
    let cohorts = db::query!(
        "SELECT ch.id, ch.name, c.title AS course_title
         FROM cohorts ch JOIN courses c ON c.id = ch.course_id
         WHERE COALESCE(ch.organization_id, c.organization_id) = {organization_id}
         ORDER BY ch.name"
    )
    .select()
    .await?
    .into_iter()
    .map(|row| -> laravel::Result<Value> {
        Ok(json!({
            "id": row.try_get::<i64>("id")?,
            "name": format!("{} — {}", row.try_get::<String>("name")?, row.try_get::<String>("course_title")?),
        }))
    })
    .collect::<laravel::Result<Vec<_>>>()?;
    let endpoints: Vec<Value> = WebhookEndpoint::query()
        .filter(WebhookEndpoint::organization_id.eq(organization_id))
        .get()
        .await?
        .into_iter()
        .map(|endpoint| json!({ "id": endpoint.id, "url": endpoint.url }))
        .collect();

    let actions: Vec<Value> = ACTIONS
        .iter()
        .map(|(value, label)| json!({ "value": value, "label": label }))
        .collect();
    let templates: Vec<Value> = TEMPLATES
        .iter()
        .map(|(value, label, subject)| json!({ "value": value, "label": label, "subject": subject }))
        .collect();

    Ok(inertia::render(
        "automations/Index",
        props! {
            organization,
            organizations,
            rules,
            runs,
            notifications,
            filters => json!({ "status": filters.status, "rule": filters.rule }),
            options => json!({
                "event_types": EVENT_TYPES,
                "actions": actions,
                "templates": templates,
                "courses": courses,
                "cohorts": cohorts,
                "endpoints": endpoints,
            }),
        },
    ))
}
