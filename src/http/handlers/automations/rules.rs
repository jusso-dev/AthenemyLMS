use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::{Map, Value, json};

use crate::actions::audit;
use crate::actions::automations::is_action;
use crate::mail::automations::is_template;
use crate::models::{AutomationRule, Cohort, Course, User, WebhookEndpoint};
use crate::support::developer::{is_event_type, organizations};

/// The recipe builder form: trigger, optional course condition, action, and action settings.
#[laravel::input]
#[validate(authenticated)]
pub struct RuleForm {
    #[validate(required, max_length(120))]
    name: String,
    #[validate(required, max_length(64))]
    event_type: String,
    #[validate(required, max_length(64))]
    action_type: String,
    #[serde(default)]
    enabled: bool,
    #[validate(min_value(1))]
    condition_course_id: Option<i64>,
    #[validate(max_length(64))]
    template: Option<String>,
    #[validate(max_length(200))]
    subject: Option<String>,
    #[validate(max_length(1000))]
    intro: Option<String>,
    #[validate(max_length(200))]
    title: Option<String>,
    #[validate(min_value(1))]
    course_id: Option<i64>,
    #[validate(min_value(1))]
    cohort_id: Option<i64>,
    #[validate(min_value(1))]
    webhook_endpoint_id: Option<i64>,
    #[validate(min_value(1), max_value(365))]
    inactive_days: Option<i64>,
    #[validate(min_value(1), max_value(90))]
    within_days: Option<i64>,
}

/// Creates a rule in the organisation named by the route.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(organization_id): Params<i64>,
    Valid(form): Valid<RuleForm>,
) -> laravel::Result<Redirect> {
    organizations::ensure_manages(&user, organization_id, organizations::AUTOMATIONS).await?;
    let config = config(organization_id, &form).await?;

    let rule = create!(AutomationRule {
        organization_id,
        name: &form.name,
        event_type: &form.event_type,
        action_type: &form.action_type,
        enabled: form.enabled,
        config: config.clone(),
        created_by_id: Some(user.id),
    })
    .await?;

    audit::log(
        Some(organization_id),
        Some(user.id),
        "automation_rule.created",
        "automation_rule",
        rule.id,
        json!({ "event_type": rule.event_type, "action_type": rule.action_type, "enabled": rule.enabled, "config": config }),
    )
    .await?;
    inertia::flash("toast", "Automation rule created.")?;

    Ok(Redirect::to(format!(
        "/dashboard/automations?organization={organization_id}"
    )))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
    Valid(form): Valid<RuleForm>,
) -> laravel::Result<Redirect> {
    let mut rule = owned(&user, id).await?;
    let config = config(rule.organization_id, &form).await?;

    update!(rule {
        name: &form.name,
        event_type: &form.event_type,
        action_type: &form.action_type,
        enabled: form.enabled,
        config: config.clone(),
    })
    .await?;

    audit::log(
        Some(rule.organization_id),
        Some(user.id),
        "automation_rule.updated",
        "automation_rule",
        rule.id,
        json!({ "event_type": rule.event_type, "action_type": rule.action_type, "enabled": rule.enabled, "config": config }),
    )
    .await?;
    inertia::flash("toast", "Automation rule saved.")?;

    Ok(Redirect::to(format!(
        "/dashboard/automations?organization={}",
        rule.organization_id
    )))
}

/// Enables or disables a rule from the list without opening the builder.
pub async fn toggle(Authenticated(user): Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    let mut rule = owned(&user, id).await?;
    let enabled = !rule.enabled;
    update!(rule { enabled }).await?;

    audit::log(
        Some(rule.organization_id),
        Some(user.id),
        if enabled {
            "automation_rule.enabled"
        } else {
            "automation_rule.disabled"
        },
        "automation_rule",
        rule.id,
        json!({}),
    )
    .await?;
    inertia::flash("toast", if enabled { "Rule enabled." } else { "Rule paused." })?;

    Ok(Redirect::to(format!(
        "/dashboard/automations?organization={}",
        rule.organization_id
    )))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    let rule = owned(&user, id).await?;
    let organization_id = rule.organization_id;

    audit::log(
        Some(organization_id),
        Some(user.id),
        "automation_rule.deleted",
        "automation_rule",
        rule.id,
        json!({ "name": rule.name }),
    )
    .await?;
    rule.delete().await?;
    inertia::flash("toast", "Automation rule deleted.")?;

    Ok(Redirect::to(format!(
        "/dashboard/automations?organization={organization_id}"
    )))
}

async fn owned(user: &User, id: i64) -> laravel::Result<AutomationRule> {
    let rule = AutomationRule::find(id).await?.or_abort(404)?;
    organizations::ensure_manages(user, rule.organization_id, organizations::AUTOMATIONS).await?;
    Ok(rule)
}

/// Validates the action's settings against the organisation and builds the stored config.
async fn config(organization_id: i64, form: &RuleForm) -> laravel::Result<Value> {
    if !is_event_type(&form.event_type) {
        laravel::validation::invalid!(event_type => "Choose a trigger from the list.");
    }
    if !is_action(&form.action_type) {
        laravel::validation::invalid!(action_type => "Choose an action from the list.");
    }

    let mut config = Map::new();
    if let Some(course_id) = form.condition_course_id {
        if !in_organization(organization_id, course_id).await? {
            laravel::validation::invalid!(condition_course_id => "Choose a course in this organisation.");
        }
        config.insert("conditions".into(), json!({ "course_id": course_id }));
    }

    match form.action_type.as_str() {
        "send_email" | "notify_admins" => {
            let template = form.template.as_deref().unwrap_or_default();
            if !is_template(template) {
                laravel::validation::invalid!(template => "Choose an email template.");
            }
            config.insert("template".into(), json!(template));
            insert_text(&mut config, "subject", form.subject.as_deref());
            insert_text(&mut config, "intro", form.intro.as_deref());
        }
        "in_app" => insert_text(&mut config, "title", form.title.as_deref()),
        "enroll_in_course" => {
            let Some(course_id) = form.course_id else {
                laravel::validation::invalid!(course_id => "Choose the course to enrol learners in.");
            };
            if !in_organization(organization_id, course_id).await? {
                laravel::validation::invalid!(course_id => "Choose a course in this organisation.");
            }
            config.insert("course_id".into(), json!(course_id));
        }
        "add_to_cohort" => {
            let Some(cohort_id) = form.cohort_id else {
                laravel::validation::invalid!(cohort_id => "Choose the cohort to add learners to.");
            };
            let cohort = Cohort::find(cohort_id).await?;
            let belongs = match &cohort {
                Some(cohort) => match cohort.organization_id {
                    Some(id) => id == organization_id,
                    None => in_organization(organization_id, cohort.course_id).await?,
                },
                None => false,
            };
            if !belongs {
                laravel::validation::invalid!(cohort_id => "Choose a cohort in this organisation.");
            }
            config.insert("cohort_id".into(), json!(cohort_id));
        }
        "webhook" => {
            let Some(endpoint_id) = form.webhook_endpoint_id else {
                laravel::validation::invalid!(webhook_endpoint_id => "Choose a webhook endpoint.");
            };
            let exists = WebhookEndpoint::query()
                .filter(WebhookEndpoint::id.eq(endpoint_id) & WebhookEndpoint::organization_id.eq(organization_id))
                .exists()
                .await?;
            if !exists {
                laravel::validation::invalid!(webhook_endpoint_id => "Choose an endpoint in this organisation.");
            }
            config.insert("webhook_endpoint_id".into(), json!(endpoint_id));
        }
        _ => {}
    }

    match form.event_type.as_str() {
        "learner.inactive" => {
            config.insert("inactive_days".into(), json!(form.inactive_days.unwrap_or(7)));
        }
        "enrollment.due_soon" => {
            config.insert("within_days".into(), json!(form.within_days.unwrap_or(3)));
        }
        _ => {}
    }

    Ok(Value::Object(config))
}

async fn in_organization(organization_id: i64, course_id: i64) -> laravel::Result<bool> {
    Course::query()
        .filter(Course::id.eq(course_id) & Course::organization_id.eq(organization_id))
        .exists()
        .await
}

fn insert_text(config: &mut Map<String, Value>, key: &str, value: Option<&str>) {
    if let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) {
        config.insert(key.into(), json!(value));
    }
}
