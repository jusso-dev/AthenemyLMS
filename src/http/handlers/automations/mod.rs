pub mod notification_preferences;
pub mod notifications;
pub mod presets;
pub mod recipe_tests;
pub mod rules;
pub mod runs;

use laravel::auth::Authenticated;
use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::{Value, json};

use crate::actions::automations::ACTIONS;
use crate::actions::automations::presets::PRESETS;
use crate::mail::automations::TEMPLATES;
use crate::models::{AutomationRule, Course, User, WebhookEndpoint};
use crate::support::developer::{EVENT_TYPES, organizations};
use crate::support::filters::DateRange;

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

pub async fn show(
    Authenticated(user): Authenticated<User>,
    laravel::http::Query(filters): laravel::http::Query<runs::RunFilters>,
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

    let (runs, runs_pagination, applied) = runs::list(organization_id, &filters).await?;
    let (notifications, _, _) = notification_page(organization_id, &NotificationFilters::default()).await?;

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
            runs_pagination,
            notifications,
            filters => applied,
            presets => PRESETS,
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

#[laravel::query]
#[derive(Default)]
pub struct NotificationFilters {
    pub organization: Option<i64>,
    pub status: Option<String>,
    pub channel: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u32,
}

/// The organisation's notification log with status, channel, and date filters, paginated.
pub async fn notification_log(
    Authenticated(user): Authenticated<User>,
    laravel::http::Query(filters): laravel::http::Query<NotificationFilters>,
) -> laravel::Result<Page> {
    let (organization, organizations) =
        organizations::current(&user, filters.organization, organizations::AUTOMATIONS).await?;
    let (notifications, pagination, applied) = notification_page(organization.id, &filters).await?;

    Ok(inertia::render(
        "automations/Notifications",
        props! { organization, organizations, notifications, pagination, filters => applied },
    ))
}

async fn notification_page(
    organization_id: i64,
    filters: &NotificationFilters,
) -> laravel::Result<(Vec<NotificationRow>, Value, Value)> {
    let status = filters
        .status
        .clone()
        .filter(|status| ["pending", "sent", "failed"].contains(&status.as_str()));
    let channel = filters
        .channel
        .clone()
        .filter(|channel| ["email", "in_app"].contains(&channel.as_str()));
    let range = DateRange::parse(filters.from.as_deref(), filters.to.as_deref());
    let (from, to) = (range.from, range.to);
    let page = i64::from(filters.page.max(1));
    let (per_page, offset) = (runs::PER_PAGE, (page - 1) * runs::PER_PAGE);

    let total = db::query!(
        "SELECT COUNT(*) FROM notification_deliveries
         WHERE organization_id = {organization_id}
           AND ({status} IS NULL OR status = {status})
           AND ({channel} IS NULL OR channel = {channel})
           AND ({from} IS NULL OR created_at >= {from})
           AND ({to} IS NULL OR created_at < {to})"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    let rows = db::query!(
        "SELECT id, channel, recipient, template, subject, status, error, automation_run_id, read_at, sent_at, created_at
         FROM notification_deliveries
         WHERE organization_id = {organization_id}
           AND ({status} IS NULL OR status = {status})
           AND ({channel} IS NULL OR channel = {channel})
           AND ({from} IS NULL OR created_at >= {from})
           AND ({to} IS NULL OR created_at < {to})
         ORDER BY id DESC
         LIMIT {per_page} OFFSET {offset}"
    )
    .select_as::<NotificationRow>()
    .await?;

    Ok((
        rows,
        runs::pagination(page, total),
        json!({ "status": status, "channel": channel, "from": range.from_input, "to": range.to_input }),
    ))
}
