use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::json;

use crate::actions::developer::webhooks::{self, EndpointInput};
use crate::jobs::automations::DeliverWebhook;
use crate::models::{User, WebhookDelivery, WebhookDeliveryAttempt, WebhookEndpoint};
use crate::support::developer::{EVENT_TYPES, is_event_type, organizations, webhook_url};
use crate::support::filters::DateRange;

#[laravel::input]
#[validate(authenticated)]
pub struct StoreEndpoint {
    #[validate(required, min_value(1))]
    organization_id: i64,
    #[validate(required, url("https", "http"), max_length(2048))]
    url: String,
    #[validate(max_length(255))]
    description: Option<String>,
    #[serde(default)]
    #[validate(max_items(20), each(max_length(64)))]
    event_types: Vec<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateEndpoint {
    #[validate(required, url("https", "http"), max_length(2048))]
    url: String,
    #[validate(max_length(255))]
    description: Option<String>,
    #[serde(default)]
    #[validate(max_items(20), each(max_length(64)))]
    event_types: Vec<String>,
    #[serde(default)]
    active: bool,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<StoreEndpoint>,
) -> laravel::Result<Redirect> {
    organizations::ensure_manages(&user, input.organization_id, organizations::DEVELOPER).await?;
    check(&input.url, &input.event_types)?;

    let (_, secret) = webhooks::create_endpoint(
        Some(&user),
        input.organization_id,
        EndpointInput {
            url: &input.url,
            description: input.description.as_deref(),
            event_types: &input.event_types,
        },
    )
    .await?;

    inertia::flash(
        "secret",
        json!({ "kind": "signing_secret", "name": input.url, "value": secret }),
    )?;
    inertia::flash(
        "toast",
        "Webhook endpoint created. Copy the signing secret now — it won't be shown again.",
    )?;

    Ok(Redirect::to(format!(
        "/dashboard/developer?organization={}",
        input.organization_id
    )))
}

#[derive(Serialize)]
struct DeliveryRow {
    id: i64,
    event_type: String,
    status: String,
    status_code: Option<i32>,
    response_summary: Option<String>,
    attempts: i32,
    duration_ms: Option<i32>,
    next_retry_at: Option<Timestamp>,
    delivered_at: Option<Timestamp>,
    created_at: Timestamp,
    payload: serde_json::Value,
    history: Vec<AttemptRow>,
}

#[derive(Serialize)]
struct AttemptRow {
    attempt: i32,
    status_code: Option<i32>,
    error: Option<String>,
    duration_ms: Option<i32>,
    signed_at: Option<i64>,
    created_at: Timestamp,
}

#[laravel::query]
pub struct DeliveryFilters {
    status: Option<String>,
    from: Option<String>,
    to: Option<String>,
    #[default = 1]
    #[validate(min_value(1))]
    page: u32,
}

const DELIVERY_STATUSES: &[&str] = &["pending", "sending", "retrying", "delivered", "failed", "skipped"];
const PER_PAGE: u64 = 25;

pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
    laravel::http::Query(filters): laravel::http::Query<DeliveryFilters>,
) -> laravel::Result<Page> {
    let endpoint = owned(&user, id).await?;
    let status = filters
        .status
        .clone()
        .filter(|status| DELIVERY_STATUSES.contains(&status.as_str()));
    let range = DateRange::parse(filters.from.as_deref(), filters.to.as_deref());

    let mut query = WebhookDelivery::query().filter(WebhookDelivery::webhook_endpoint_id.eq(endpoint.id));
    if let Some(status) = &status {
        query = query.filter(WebhookDelivery::status.eq(status.as_str()));
    }
    if let Some(from) = range.from {
        query = query.filter(WebhookDelivery::created_at.ge(from));
    }
    if let Some(to) = range.to {
        query = query.filter(WebhookDelivery::created_at.lt(to));
    }
    let total = query.clone().count().await?;
    let page = u64::from(filters.page.max(1));
    let rows = query
        .order_by(WebhookDelivery::id.desc())
        .offset((page - 1) * PER_PAGE)
        .limit(PER_PAGE)
        .get()
        .await?;
    let ids: Vec<i64> = rows.iter().map(|delivery| delivery.id).collect();
    let attempts = WebhookDeliveryAttempt::query()
        .filter(WebhookDeliveryAttempt::webhook_delivery_id.is_in(ids))
        .order_by(WebhookDeliveryAttempt::attempt)
        .get()
        .await?;

    let deliveries: Vec<DeliveryRow> = rows
        .into_iter()
        .map(|delivery| DeliveryRow {
            history: attempts
                .iter()
                .filter(|attempt| attempt.webhook_delivery_id == delivery.id)
                .map(|attempt| AttemptRow {
                    attempt: attempt.attempt,
                    status_code: attempt.status_code,
                    error: attempt.error.clone(),
                    duration_ms: attempt.duration_ms,
                    signed_at: attempt.signed_at,
                    created_at: attempt.created_at,
                })
                .collect(),
            id: delivery.id,
            event_type: delivery.event_type,
            status: delivery.status,
            status_code: delivery.status_code,
            response_summary: delivery.response_summary,
            attempts: delivery.attempts,
            duration_ms: delivery.duration_ms,
            next_retry_at: delivery.next_retry_at,
            delivered_at: delivery.delivered_at,
            created_at: delivery.created_at,
            payload: delivery.payload,
        })
        .collect();

    Ok(inertia::render(
        "developer/Webhook",
        props! {
            endpoint => json!({
                "id": endpoint.id,
                "organization_id": endpoint.organization_id,
                "url": endpoint.url,
                "description": endpoint.description,
                "event_types": endpoint.event_types,
                "active": endpoint.active,
                "secret_hint": endpoint.secret_hint,
                "last_delivery_at": endpoint.last_delivery_at,
            }),
            deliveries,
            pagination => json!({ "page": page, "per_page": PER_PAGE, "total": total, "last_page": total.div_ceil(PER_PAGE).max(1) }),
            filters => json!({ "status": status, "from": range.from_input, "to": range.to_input }),
            statuses => DELIVERY_STATUSES,
            event_types => EVENT_TYPES,
            max_attempts => webhooks::MAX_ATTEMPTS,
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
    Valid(input): Valid<UpdateEndpoint>,
) -> laravel::Result<Redirect> {
    let mut endpoint = owned(&user, id).await?;
    check(&input.url, &input.event_types)?;

    webhooks::update_endpoint(
        Some(&user),
        &mut endpoint,
        EndpointInput {
            url: &input.url,
            description: input.description.as_deref(),
            event_types: &input.event_types,
        },
        input.active,
    )
    .await?;
    inertia::flash("toast", "Webhook endpoint updated.")?;

    Ok(Redirect::to(format!("/dashboard/developer/webhooks/{id}")))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    let endpoint = owned(&user, id).await?;
    let organization_id = endpoint.organization_id;

    webhooks::delete_endpoint(Some(&user), endpoint).await?;
    inertia::flash("toast", "Webhook endpoint deleted.")?;

    Ok(Redirect::to(format!(
        "/dashboard/developer?organization={organization_id}"
    )))
}

/// Sends a signed `endpoint.test` event now and reports the endpoint's response.
pub async fn test(Authenticated(user): Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    let endpoint = owned(&user, id).await?;

    let delivery_id = webhooks::send_test(&user, &endpoint).await?;
    DeliverWebhook { delivery_id }.dispatch_sync().await?;

    let delivery = WebhookDelivery::find_or_fail(delivery_id).await?;
    let message = match (delivery.status.as_str(), delivery.status_code) {
        ("delivered", Some(code)) => format!("Test event delivered — endpoint responded HTTP {code}."),
        (_, Some(code)) => format!("Test event failed — endpoint responded HTTP {code}."),
        _ => format!(
            "Test event failed — {}",
            delivery.response_summary.as_deref().unwrap_or("no response.")
        ),
    };
    inertia::flash("toast", message)?;

    Ok(Redirect::to(format!("/dashboard/developer/webhooks/{id}")))
}

async fn owned(user: &User, id: i64) -> laravel::Result<WebhookEndpoint> {
    let endpoint = WebhookEndpoint::find(id).await?.or_abort(404)?;
    organizations::ensure_manages(user, endpoint.organization_id, organizations::DEVELOPER).await?;
    Ok(endpoint)
}

fn check(url: &str, event_types: &[String]) -> laravel::Result<()> {
    if let Err(message) = webhook_url::validate_configured(url) {
        laravel::validation::invalid!(url => message);
    }
    if event_types.iter().any(|event_type| !is_event_type(event_type)) {
        laravel::validation::invalid!(event_types => "Choose event types from the list.");
    }
    Ok(())
}
