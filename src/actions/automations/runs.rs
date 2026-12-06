use laravel::db;
use laravel::mail;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions::automations::preferences::{self, Channel};
use crate::actions::automations::{config_i64, config_str};
use crate::actions::developer::webhooks;
use crate::actions::{audit, enrollments};
use crate::mail::automations::{LifecycleEmail, is_template};
use crate::models::{
    AutomationRule, AutomationRun, Cohort, Course, LearningEvent, NotificationDelivery, OrganizationMembership,
    OrganizationRole, User, WebhookEndpoint,
};
use crate::support::developer::notification_category;

pub const MAX_ATTEMPTS: i32 = 5;
const LEASE_SECONDS: i64 = 300;

/// What happened when a run executed. `Skipped` is terminal and not an error.
enum Outcome {
    Succeeded(Value),
    Skipped(String),
}

/// A failure, with whether retrying could help.
struct Failure {
    message: String,
    retryable: bool,
}

impl Failure {
    fn permanent(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            retryable: false,
        }
    }

    fn transient(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            retryable: true,
        }
    }
}

impl From<laravel::Error> for Failure {
    fn from(error: laravel::Error) -> Self {
        laravel::report(error);
        Self::transient("The action failed unexpectedly; it will be retried.")
    }
}

/// Seconds to wait after a failed attempt: 30s, 2m, 8m, 32m.
pub fn retry_delay(attempt: i32) -> i64 {
    let exponent = (attempt.max(1) - 1).min(8) as u32;
    (30_i64 * 4_i64.pow(exponent)).min(2 * 60 * 60)
}

/// Ids of runs due for execution, including ones whose worker stopped mid-run.
pub async fn due(limit: i64) -> laravel::Result<Vec<i64>> {
    let now = laravel::now().timestamp();
    let stale = (laravel::now() - LEASE_SECONDS.seconds()).timestamp();

    db::query!(
        "SELECT id FROM automation_runs
         WHERE (status IN ('pending', 'retrying') AND (next_retry_at IS NULL OR next_retry_at <= {now}))
            OR (status = 'running' AND updated_at <= {stale})
         ORDER BY id
         LIMIT {limit}"
    )
    .select_as::<i64>()
    .await
}

/// Executes one attempt of a run, recording success, a skip, or a failure with its next retry.
/// Returns the delay before the next attempt when the run should be retried.
pub async fn execute(run_id: i64) -> laravel::Result<Option<i64>> {
    let Some(attempts) = claim(run_id).await? else {
        return Ok(None);
    };

    let mut run = AutomationRun::find_or_fail(run_id).await?;
    let outcome = perform(&run).await;

    let now = laravel::now().timestamp();
    let mut delay = None;
    match outcome {
        Ok(Outcome::Succeeded(result)) => {
            let metadata = merge(run.metadata.clone(), json!({ "result": result }));
            update!(run {
                status: "succeeded",
                error: None::<String>,
                metadata,
                next_retry_at: None::<laravel::time::Timestamp>,
                finished_at: now,
            })
            .await?;
        }
        Ok(Outcome::Skipped(reason)) => {
            update!(run {
                status: "skipped",
                error: reason,
                next_retry_at: None::<laravel::time::Timestamp>,
                finished_at: now,
            })
            .await?;
        }
        Err(failure) => {
            let retry = failure.retryable && attempts < MAX_ATTEMPTS;
            delay = retry.then(|| retry_delay(attempts));
            let next_retry_at = delay.map(|delay| (laravel::now() + delay.seconds()).timestamp());
            update!(run {
                status: if retry { "retrying" } else { "failed" },
                error: failure.message,
                next_retry_at,
                finished_at: if retry { None } else { Some(now) },
            })
            .await?;
        }
    }

    Ok(delay)
}

/// Queues a fresh attempt for a finished run. A succeeded run is only re-executed when forced,
/// and its notifications stay deduplicated unless forced too.
pub async fn replay(actor: &User, run: &mut AutomationRun, force: bool) -> laravel::Result<bool> {
    if run.status == "succeeded" && !force {
        return Ok(false);
    }

    let metadata = merge(
        run.metadata.clone(),
        json!({ "replays": replays(run) + 1, "forced": force }),
    );
    update!(run {
        status: "pending",
        attempts: 0,
        error: None::<String>,
        next_retry_at: None::<laravel::time::Timestamp>,
        finished_at: None::<laravel::time::Timestamp>,
        metadata,
    })
    .await?;

    audit::log(
        Some(run.organization_id),
        Some(actor.id),
        "automation_run.replayed",
        "automation_run",
        run.id,
        json!({ "forced": force }),
    )
    .await?;

    Ok(true)
}

async fn claim(run_id: i64) -> laravel::Result<Option<i32>> {
    let now = laravel::now().timestamp();
    let stale = (laravel::now() - LEASE_SECONDS.seconds()).timestamp();

    let row = db::query!(
        "UPDATE automation_runs
         SET status = 'running', attempts = attempts + 1, updated_at = {now}
         WHERE id = {run_id}
           AND ((status IN ('pending', 'retrying') AND (next_retry_at IS NULL OR next_retry_at <= {now}))
             OR (status = 'running' AND updated_at <= {stale}))
         RETURNING attempts"
    )
    .update_returning()
    .await?;

    row.map(|row| row.try_get::<i32>("attempts")).transpose()
}

async fn perform(run: &AutomationRun) -> Result<Outcome, Failure> {
    let Some(rule_id) = run.automation_rule_id else {
        return Ok(Outcome::Skipped("The rule was deleted.".into()));
    };
    let Some(rule) = AutomationRule::find(rule_id).await? else {
        return Ok(Outcome::Skipped("The rule was deleted.".into()));
    };
    if !rule.enabled {
        return Ok(Outcome::Skipped("The rule is disabled.".into()));
    }
    let event = match run.learning_event_id {
        Some(id) => LearningEvent::find(id).await?,
        None => None,
    };
    let Some(event) = event else {
        return Ok(Outcome::Skipped("The triggering event no longer exists.".into()));
    };

    let context = Context::load(&event).await?;
    match rule.action_type.as_str() {
        "send_email" => send_email(run, &rule, &event, &context).await,
        "in_app" => notify_in_app(run, &rule, &event, &context).await,
        "notify_admins" => notify_admins(run, &rule, &event, &context).await,
        "enroll_in_course" => enroll(&rule, &context).await,
        "add_to_cohort" => add_to_cohort(&rule, &context).await,
        "webhook" => send_webhook(&rule, &event).await,
        other => Ok(Outcome::Skipped(format!("Unsupported action type `{other}`."))),
    }
}

/// The learner and course an event concerns.
struct Context {
    user: Option<User>,
    course: Option<Course>,
}

impl Context {
    async fn load(event: &LearningEvent) -> laravel::Result<Self> {
        let user = match event.user_id {
            Some(id) => User::find(id).await?,
            None => None,
        };
        let course = match event.course_id {
            Some(id) => Course::find(id).await?,
            None => None,
        };
        Ok(Self { user, course })
    }
}

async fn send_email(
    run: &AutomationRun,
    rule: &AutomationRule,
    event: &LearningEvent,
    context: &Context,
) -> Result<Outcome, Failure> {
    let Some(user) = &context.user else {
        return Ok(Outcome::Skipped("The event has no learner to email.".into()));
    };
    let template = config_str(&rule.config, "template").unwrap_or("welcome");
    if !is_template(template) {
        return Err(Failure::permanent(format!("Unknown email template `{template}`.")));
    }
    let category = notification_category(&event.kind);
    if !preferences::allows(user.id, category, Channel::Email).await? {
        return Ok(Outcome::Skipped(format!("The learner turned off {category} emails.")));
    }

    let email = lifecycle_email(template, rule, event.into(), user, context.course.as_ref(), category)?;
    let key = notification_key(run, event, "email");
    let Some(mut delivery) = record_notification(run, "email", user, template, &email.subject, &key, event).await?
    else {
        return Ok(Outcome::Succeeded(json!({ "deduplicated": true })));
    };

    match mail::to(user).send(email).await {
        Ok(_) => {
            update!(delivery {
                status: "sent",
                sent_at: laravel::now(),
                error: None::<String>
            })
            .await?;
            Ok(Outcome::Succeeded(json!({ "notification_delivery_id": delivery.id })))
        }
        Err(error) => {
            laravel::report(error);
            let message = "The mail provider rejected or failed the message.";
            update!(delivery {
                status: "failed",
                error: message
            })
            .await?;
            Err(Failure::transient(message))
        }
    }
}

async fn notify_in_app(
    run: &AutomationRun,
    rule: &AutomationRule,
    event: &LearningEvent,
    context: &Context,
) -> Result<Outcome, Failure> {
    let Some(user) = &context.user else {
        return Ok(Outcome::Skipped("The event has no learner to notify.".into()));
    };
    let category = notification_category(&event.kind);
    if !preferences::allows(user.id, category, Channel::InApp).await? {
        return Ok(Outcome::Skipped(format!(
            "The learner turned off {category} notifications."
        )));
    }

    let course_title = context
        .course
        .as_ref()
        .map_or("your course", |course| course.title.as_str());
    let title = config_str(&rule.config, "title")
        .map(|title| title.replace("{course}", course_title))
        .unwrap_or_else(|| default_in_app_title(&event.kind, course_title));
    let key = notification_key(run, event, "in_app");

    let Some(mut delivery) = record_notification(run, "in_app", user, "in_app", &title, &key, event).await? else {
        return Ok(Outcome::Succeeded(json!({ "deduplicated": true })));
    };
    update!(delivery {
        status: "sent",
        sent_at: laravel::now()
    })
    .await?;

    Ok(Outcome::Succeeded(json!({ "notification_delivery_id": delivery.id })))
}

/// Emails every owner and admin of the organisation about the event's learner (escalations).
async fn notify_admins(
    run: &AutomationRun,
    rule: &AutomationRule,
    event: &LearningEvent,
    context: &Context,
) -> Result<Outcome, Failure> {
    let template = config_str(&rule.config, "template").unwrap_or("overdue_escalation");
    if !is_template(template) {
        return Err(Failure::permanent(format!("Unknown email template `{template}`.")));
    }
    let admin_ids: Vec<i64> = OrganizationMembership::query()
        .filter(OrganizationMembership::organization_id.eq(rule.organization_id))
        .filter(OrganizationMembership::role.is_in([OrganizationRole::Owner, OrganizationRole::Admin]))
        .pluck(OrganizationMembership::user_id)
        .await?;
    let admins = User::query().filter(User::id.is_in(admin_ids)).get().await?;
    if admins.is_empty() {
        return Ok(Outcome::Skipped("The organisation has no owners or admins.".into()));
    }

    let category = notification_category(&event.kind);
    let mut sent = Vec::new();
    let mut failed = false;
    for admin in admins
        .iter()
        .filter(|admin| context.user.as_ref().is_none_or(|learner| learner.id != admin.id))
    {
        if !preferences::allows(admin.id, category, Channel::Email).await? {
            continue;
        }
        let mut email = lifecycle_email(template, rule, event.into(), admin, context.course.as_ref(), category)?;
        email.subject_name = context.user.as_ref().map(|learner| learner.name.clone());
        if let Some(course) = &context.course {
            email.action_url = absolute(&format!("/dashboard/courses/{}/participants", course.slug));
        }
        let key = format!("{}:admin:{}", notification_key(run, event, "email"), admin.id);
        let Some(mut delivery) =
            record_notification(run, "email", admin, template, &email.subject, &key, event).await?
        else {
            continue;
        };
        match mail::to(admin).send(email).await {
            Ok(_) => {
                update!(delivery {
                    status: "sent",
                    sent_at: laravel::now(),
                    error: None::<String>
                })
                .await?;
                sent.push(delivery.id);
            }
            Err(error) => {
                laravel::report(error);
                update!(delivery {
                    status: "failed",
                    error: "The mail provider rejected or failed the message."
                })
                .await?;
                failed = true;
            }
        }
    }

    if failed {
        return Err(Failure::transient("At least one escalation email failed."));
    }
    Ok(Outcome::Succeeded(json!({ "notification_delivery_ids": sent })))
}

async fn enroll(rule: &AutomationRule, context: &Context) -> Result<Outcome, Failure> {
    let Some(user) = &context.user else {
        return Ok(Outcome::Skipped("The event has no learner to enrol.".into()));
    };
    let Some(course_id) = config_i64(&rule.config, "course_id") else {
        return Err(Failure::permanent("Choose a course for this rule."));
    };
    let course = Course::query()
        .filter(Course::id.eq(course_id) & Course::organization_id.eq(rule.organization_id))
        .first()
        .await?
        .ok_or_else(|| Failure::permanent("The rule's course is not in this organisation."))?;

    let enrollment = enrollments::enroll(user, &course, "automation").await?;

    Ok(Outcome::Succeeded(json!({ "enrollment_id": enrollment.id })))
}

async fn add_to_cohort(rule: &AutomationRule, context: &Context) -> Result<Outcome, Failure> {
    let Some(user) = &context.user else {
        return Ok(Outcome::Skipped("The event has no learner to add.".into()));
    };
    let Some(cohort_id) = config_i64(&rule.config, "cohort_id") else {
        return Err(Failure::permanent("Choose a cohort for this rule."));
    };
    let cohort = Cohort::find(cohort_id)
        .await?
        .ok_or_else(|| Failure::permanent("The rule's cohort no longer exists."))?;
    let cohort_organization = match cohort.organization_id {
        Some(id) => Some(id),
        None => Course::find(cohort.course_id)
            .await?
            .and_then(|course| course.organization_id),
    };
    if cohort_organization != Some(rule.organization_id) {
        return Err(Failure::permanent("The rule's cohort is not in this organisation."));
    }

    let (user_id, now) = (user.id, laravel::now().timestamp());
    let added = db::query!(
        "INSERT INTO cohort_memberships (cohort_id, user_id, created_at, updated_at)
         VALUES ({cohort_id}, {user_id}, {now}, {now})
         ON CONFLICT (cohort_id, user_id) DO NOTHING"
    )
    .insert()
    .await?
    .rows_affected();

    Ok(Outcome::Succeeded(
        json!({ "cohort_id": cohort_id, "added": added > 0 }),
    ))
}

async fn send_webhook(rule: &AutomationRule, event: &LearningEvent) -> Result<Outcome, Failure> {
    let Some(endpoint_id) = config_i64(&rule.config, "webhook_endpoint_id") else {
        return Err(Failure::permanent("Choose a webhook endpoint for this rule."));
    };
    let endpoint = WebhookEndpoint::query()
        .filter(WebhookEndpoint::id.eq(endpoint_id) & WebhookEndpoint::organization_id.eq(rule.organization_id))
        .first()
        .await?
        .ok_or_else(|| Failure::permanent("The rule's webhook endpoint is not in this organisation."))?;

    let key = format!("rule_{}_le_{}", rule.id, event.id);
    let body = webhooks::payload(&event.kind, &key, rule.organization_id, event.payload.clone());
    let delivery_id = webhooks::enqueue(endpoint.id, &event.kind, &key, &body, Some(event.id)).await?;
    if let Some(id) = delivery_id {
        crate::jobs::automations::DeliverWebhook { delivery_id: id }
            .dispatch()
            .await?;
    }

    Ok(Outcome::Succeeded(json!({ "webhook_delivery_id": delivery_id })))
}

/// Inserts the notification row, returning `None` when its idempotency key was already used.
async fn record_notification(
    run: &AutomationRun,
    channel: &str,
    user: &User,
    template: &str,
    subject: &str,
    key: &str,
    event: &LearningEvent,
) -> laravel::Result<Option<NotificationDelivery>> {
    if let Some(existing) = NotificationDelivery::query()
        .filter(NotificationDelivery::idempotency_key.eq(key))
        .first()
        .await?
    {
        return Ok(match existing.status.as_str() {
            "sent" => None,
            _ => Some(existing),
        });
    }

    let recipient = if channel == "email" {
        user.email.clone()
    } else {
        format!("user:{}", user.id)
    };
    let metadata = json!({
        "event_type": event.kind,
        "course_id": event.course_id,
        "url": action_url(event.into()),
    });

    let delivery = create!(NotificationDelivery {
        organization_id: run.organization_id,
        automation_run_id: run.id,
        user_id: user.id,
        channel,
        recipient,
        template,
        subject,
        status: "pending",
        metadata,
        idempotency_key: key,
    })
    .await?;

    Ok(Some(delivery))
}

/// Dedupe key: one notification per rule, channel, and scan episode when the event names one,
/// else one per run and channel. A forced replay gets a fresh key.
fn notification_key(run: &AutomationRun, event: &LearningEvent, channel: &str) -> String {
    let base = match event.payload.get("dedupe_key").and_then(Value::as_str) {
        Some(episode) => format!(
            "automation:{}:{channel}:{episode}",
            run.automation_rule_id.unwrap_or_default()
        ),
        None => format!("automation:{}:{channel}", run.id),
    };
    let replays = replays(run);
    let forced = run
        .metadata
        .as_ref()
        .and_then(|metadata| metadata.get("forced"))
        .and_then(Value::as_bool)
        == Some(true);
    if forced && replays > 0 {
        format!("{base}:replay:{replays}")
    } else {
        base
    }
}

fn replays(run: &AutomationRun) -> i64 {
    run.metadata
        .as_ref()
        .and_then(|metadata| metadata.get("replays"))
        .and_then(Value::as_i64)
        .unwrap_or(0)
}

/// The parts of an event that templates read; real events and dry-run samples both provide one.
#[derive(Clone, Copy)]
pub struct EventView<'a> {
    pub kind: &'a str,
    pub payload: &'a Value,
}

impl<'a> From<&'a LearningEvent> for EventView<'a> {
    fn from(event: &'a LearningEvent) -> Self {
        Self {
            kind: &event.kind,
            payload: &event.payload,
        }
    }
}

pub(crate) fn lifecycle_email(
    template: &str,
    rule: &AutomationRule,
    event: EventView<'_>,
    user: &User,
    course: Option<&Course>,
    category: &str,
) -> laravel::Result<LifecycleEmail> {
    let course_title = course.map_or_else(|| "your course".to_owned(), |course| course.title.clone());
    let due_at = event
        .payload
        .get("due_at")
        .and_then(Value::as_str)
        .map(|due| due.chars().take(10).collect::<String>());
    let subject = LifecycleEmail::subject_for(
        template,
        &course_title,
        due_at.as_deref(),
        config_str(&rule.config, "subject"),
    );

    let unsubscribe_url = laravel::url::signed_route(
        crate::http::handlers::automations::notification_preferences::unsubscribe,
        (user.id, category),
    )?;

    Ok(LifecycleEmail {
        template: template.to_owned(),
        subject,
        learner_name: user.name.clone(),
        course_title,
        action_url: absolute(&action_url(event)),
        certificate_number: event
            .payload
            .get("certificate_number")
            .and_then(Value::as_str)
            .map(str::to_owned),
        days_inactive: event.payload.get("days_inactive").and_then(Value::as_i64),
        due_at,
        score: event.payload.get("score").map(|score| match score {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        }),
        intro: config_str(&rule.config, "intro").map(str::to_owned),
        days_overdue: event.payload.get("days_overdue").and_then(Value::as_i64),
        subject_name: None,
        unsubscribe_url: Some(unsubscribe_url),
        preferences_url: Some(absolute("/dashboard/notifications/preferences")),
    })
}

fn action_url(event: EventView<'_>) -> String {
    let slug = event
        .payload
        .get("course")
        .and_then(|course| course.get("slug"))
        .or_else(|| event.payload.get("course_slug"))
        .and_then(Value::as_str);

    match (
        event.kind,
        event.payload.get("certificate_number").and_then(Value::as_str),
        slug,
    ) {
        ("certificate.issued", Some(number), _) => format!("/certificates/{number}"),
        (_, _, Some(slug)) => format!("/learn/{slug}"),
        _ => "/dashboard/my-courses".to_owned(),
    }
}

fn absolute(path: &str) -> String {
    format!("{}{path}", laravel::config().app.url.trim_end_matches('/'))
}

fn default_in_app_title(event_type: &str, course_title: &str) -> String {
    match event_type {
        "enrollment.created" => format!("You're enrolled in {course_title}"),
        "course.completed" => format!("You completed {course_title}"),
        "certificate.issued" => format!("Your certificate for {course_title} is ready"),
        "learner.inactive" => format!("Pick up where you left off in {course_title}"),
        "enrollment.due_soon" => format!("{course_title} is due soon"),
        "course.overdue" => format!("{course_title} is overdue"),
        "required_course.assigned" => format!("You've been assigned {course_title}"),
        "discussion.replied" => format!("New reply in {course_title}"),
        "live_session.scheduled" => format!("Live session scheduled for {course_title}"),
        "assessment.graded" => format!("Your assessment in {course_title} was graded"),
        "submission.released" => format!("Your feedback in {course_title} is ready"),
        "grade.overridden" => format!("Your grade in {course_title} was updated"),
        "badge.awarded" => "You earned a new badge".to_owned(),
        "learning_plan.completed" => "You completed a learning plan".to_owned(),
        _ => format!("Update about {course_title}"),
    }
}

fn merge(existing: Option<Value>, extra: Value) -> Value {
    let mut merged = existing.filter(Value::is_object).unwrap_or_else(|| json!({}));
    if let (Some(target), Some(source)) = (merged.as_object_mut(), extra.as_object()) {
        for (key, value) in source {
            target.insert(key.clone(), value.clone());
        }
    }
    merged
}

/// What a rule would do for a sample event, without sending, enrolling, or recording anything.
pub async fn dry_run(rule: &AutomationRule, actor: &User) -> laravel::Result<Value> {
    let course = Course::query()
        .filter(Course::organization_id.eq(rule.organization_id))
        .filter(match crate::actions::automations::condition_course_id(&rule.config) {
            Some(course_id) => Course::id.eq(course_id),
            None => Course::id.gt(0),
        })
        .order_by(Course::id)
        .first()
        .await?;
    let payload = sample_payload(rule, actor, course.as_ref());
    let event = EventView {
        kind: &rule.event_type,
        payload: &payload,
    };
    let category = notification_category(event.kind);

    let preview = match rule.action_type.as_str() {
        "send_email" | "notify_admins" => {
            let template = config_str(&rule.config, "template").unwrap_or("welcome");
            if !is_template(template) {
                json!({ "error": format!("Unknown email template `{template}`.") })
            } else {
                let mut email = lifecycle_email(template, rule, event, actor, course.as_ref(), category)?;
                if rule.action_type == "notify_admins" {
                    email.subject_name = Some("Sample Learner".into());
                }
                let rendered = mail::render(email.clone())?;
                json!({
                    "channel": "email",
                    "recipient": if rule.action_type == "notify_admins" { "Organisation owners and admins".to_owned() } else { actor.email.clone() },
                    "subject": rendered.subject(),
                    "html": rendered.html(),
                    "text": rendered.text(),
                })
            }
        }
        "in_app" => {
            let course_title = course.as_ref().map_or("your course", |course| course.title.as_str());
            let title = config_str(&rule.config, "title")
                .map(|title| title.replace("{course}", course_title))
                .unwrap_or_else(|| default_in_app_title(event.kind, course_title));
            json!({ "channel": "in_app", "recipient": actor.name, "title": title, "url": action_url(event) })
        }
        "enroll_in_course" => {
            json!({ "would": "enrol the learner", "course_id": config_i64(&rule.config, "course_id") })
        }
        "add_to_cohort" => {
            json!({ "would": "add the learner to a cohort", "cohort_id": config_i64(&rule.config, "cohort_id") })
        }
        "webhook" => json!({
            "would": "queue a signed webhook delivery",
            "webhook_endpoint_id": config_i64(&rule.config, "webhook_endpoint_id"),
            "payload": webhooks::payload(event.kind, "dry_run", rule.organization_id, payload.clone()),
        }),
        other => json!({ "error": format!("Unsupported action type `{other}`.") }),
    };

    Ok(json!({
        "rule_id": rule.id,
        "enabled": rule.enabled,
        "event": { "type": event.kind, "payload": payload, "course_id": course.as_ref().map(|course| course.id) },
        "preview": preview,
    }))
}

fn sample_payload(rule: &AutomationRule, actor: &User, course: Option<&Course>) -> Value {
    let course_json = course.map(|course| json!({ "id": course.id, "title": course.title, "slug": course.slug }));
    let due = (laravel::now() + 3.days()).timestamp().to_string();
    json!({
        "sample": true,
        "course": course_json,
        "user": { "id": actor.id, "name": actor.name, "email": actor.email },
        "due_at": due,
        "days_inactive": config_i64(&rule.config, "inactive_days").unwrap_or(7),
        "days_overdue": 2,
        "certificate_number": "ATH-SAMPLE-0001",
        "score": 92,
    })
}
