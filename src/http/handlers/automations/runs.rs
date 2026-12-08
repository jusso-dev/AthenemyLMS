use laravel::auth::Authenticated;
use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::{Value, json};

use crate::actions::automations::runs;
use crate::jobs::automations::RunAutomation;
use crate::models::{AutomationRule, AutomationRun, LearningEvent, NotificationDelivery, User, WebhookDelivery};
use crate::support::developer::organizations;
use crate::support::filters::DateRange;

pub const PER_PAGE: i64 = 25;
pub const STATUSES: &[&str] = &["pending", "running", "retrying", "succeeded", "skipped", "failed"];

#[laravel::query]
pub struct RunFilters {
    pub organization: Option<i64>,
    pub status: Option<String>,
    pub rule: Option<i64>,
    pub from: Option<String>,
    pub to: Option<String>,
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u32,
}

#[derive(Serialize, db::FromRow)]
pub struct RunRow {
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

/// Run history with status, recipe, and date-range filters, paginated.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    laravel::http::Query(filters): laravel::http::Query<RunFilters>,
) -> laravel::Result<Page> {
    let (organization, organizations) =
        organizations::current(&user, filters.organization, organizations::AUTOMATIONS).await?;
    let (runs, pagination, applied) = list(organization.id, &filters).await?;
    let rules: Vec<Value> = AutomationRule::query()
        .filter(AutomationRule::organization_id.eq(organization.id))
        .order_by(AutomationRule::name)
        .get()
        .await?
        .into_iter()
        .map(|rule| json!({ "id": rule.id, "name": rule.name }))
        .collect();

    Ok(inertia::render(
        "automations/Runs",
        props! { organization, organizations, runs, pagination, filters => applied, rules, statuses => STATUSES },
    ))
}

pub async fn list(organization_id: i64, filters: &RunFilters) -> laravel::Result<(Vec<RunRow>, Value, Value)> {
    let status = filters
        .status
        .clone()
        .filter(|status| STATUSES.contains(&status.as_str()));
    let rule = filters.rule;
    let range = DateRange::parse(filters.from.as_deref(), filters.to.as_deref());
    let (from, to) = (range.from, range.to);
    let page = i64::from(filters.page.max(1));
    let offset = (page - 1) * PER_PAGE;

    let total = db::query!(
        "SELECT COUNT(*) FROM automation_runs r
         WHERE r.organization_id = {organization_id}
           AND ({status} IS NULL OR r.status = {status})
           AND ({rule} IS NULL OR r.automation_rule_id = {rule})
           AND ({from} IS NULL OR r.created_at >= {from})
           AND ({to} IS NULL OR r.created_at < {to})"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);

    let rows = db::query!(
        "SELECT r.id, r.automation_rule_id AS rule_id, ar.name AS rule_name, ar.action_type, le.type AS event_type,
                r.status, r.attempts, r.error, r.next_retry_at, r.finished_at, r.created_at
         FROM automation_runs r
         LEFT JOIN automation_rules ar ON ar.id = r.automation_rule_id
         LEFT JOIN learning_events le ON le.id = r.learning_event_id
         WHERE r.organization_id = {organization_id}
           AND ({status} IS NULL OR r.status = {status})
           AND ({rule} IS NULL OR r.automation_rule_id = {rule})
           AND ({from} IS NULL OR r.created_at >= {from})
           AND ({to} IS NULL OR r.created_at < {to})
         ORDER BY r.id DESC
         LIMIT {PER_PAGE} OFFSET {offset}"
    )
    .select_as::<RunRow>()
    .await?;

    Ok((
        rows,
        pagination(page, total),
        json!({ "status": status, "rule": rule, "from": range.from_input, "to": range.to_input }),
    ))
}

pub fn pagination(page: i64, total: i64) -> Value {
    json!({
        "page": page,
        "per_page": PER_PAGE,
        "total": total,
        "last_page": ((total + PER_PAGE - 1) / PER_PAGE).max(1),
    })
}

/// One run: its originating event, rule, attempts, error, and the notifications it delivered.
pub async fn show(Authenticated(user): Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Page> {
    let run = AutomationRun::find(id).await?.or_abort(404)?;
    organizations::ensure_manages(&user, run.organization_id, organizations::AUTOMATIONS).await?;

    let rule = match run.automation_rule_id {
        Some(rule_id) => AutomationRule::find(rule_id).await?,
        None => None,
    };
    let event = match run.learning_event_id {
        Some(event_id) => LearningEvent::find(event_id).await?,
        None => None,
    };
    let notifications: Vec<Value> = NotificationDelivery::query()
        .filter(NotificationDelivery::automation_run_id.eq(run.id))
        .order_by(NotificationDelivery::id)
        .get()
        .await?
        .into_iter()
        .map(|delivery| {
            json!({
                "id": delivery.id,
                "channel": delivery.channel,
                "recipient": delivery.recipient,
                "template": delivery.template,
                "subject": delivery.subject,
                "status": delivery.status,
                "error": delivery.error,
                "sent_at": delivery.sent_at,
                "read_at": delivery.read_at,
            })
        })
        .collect();
    let webhook_deliveries: Vec<Value> = match run.learning_event_id {
        Some(event_id) => WebhookDelivery::query()
            .filter(WebhookDelivery::learning_event_id.eq(event_id))
            .order_by(WebhookDelivery::id)
            .get()
            .await?
            .into_iter()
            .map(|delivery| {
                json!({
                    "id": delivery.id,
                    "webhook_endpoint_id": delivery.webhook_endpoint_id,
                    "event_type": delivery.event_type,
                    "status": delivery.status,
                    "status_code": delivery.status_code,
                    "attempts": delivery.attempts,
                })
            })
            .collect(),
        None => Vec::new(),
    };

    Ok(inertia::render(
        "automations/Run",
        props! {
            run => json!({
                "id": run.id,
                "organization_id": run.organization_id,
                "status": run.status,
                "attempts": run.attempts,
                "max_attempts": runs::MAX_ATTEMPTS,
                "error": run.error,
                "metadata": run.metadata,
                "next_retry_at": run.next_retry_at,
                "finished_at": run.finished_at,
                "created_at": run.created_at,
                "updated_at": run.updated_at,
            }),
            rule => rule.map(|rule| json!({
                "id": rule.id,
                "name": rule.name,
                "event_type": rule.event_type,
                "action_type": rule.action_type,
                "enabled": rule.enabled,
                "config": rule.config,
            })),
            event => event.map(|event| json!({
                "id": event.id,
                "type": event.kind,
                "user_id": event.user_id,
                "course_id": event.course_id,
                "payload": event.payload,
                "idempotency_key": event.idempotency_key,
                "created_at": event.created_at,
                "dispatched_at": event.dispatched_at,
            })),
            notifications,
            webhook_deliveries,
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct ReplayRun {
    #[serde(default)]
    force: bool,
}

/// Re-runs an automation for the same event and rule. A succeeded run only replays when forced,
/// and only a forced replay may send its notifications again.
pub async fn replay(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
    Valid(input): Valid<ReplayRun>,
) -> laravel::Result<Redirect> {
    let mut run = AutomationRun::find(id).await?.or_abort(404)?;
    organizations::ensure_manages(&user, run.organization_id, organizations::AUTOMATIONS).await?;

    if run.status == "running" {
        inertia::flash("toast", "That run is executing right now.")?;
    } else if runs::replay(&user, &mut run, input.force).await? {
        RunAutomation { run_id: run.id }.dispatch().await?;
        inertia::flash("toast", "Run queued for replay.")?;
    } else {
        inertia::flash(
            "toast",
            "That run already succeeded. Choose “Force replay” to send it again.",
        )?;
    }

    Ok(Redirect::back())
}
