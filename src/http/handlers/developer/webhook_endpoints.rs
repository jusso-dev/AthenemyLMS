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

#[laravel::input]
#[validate(authenticated)]
pub struct StoreEndpoint {
    #[validate(required, min_value(1))]
    organization_id: i64,
    #[validate(required, url("https"), max_length(2048))]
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
    #[validate(required, url("https"), max_length(2048))]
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

pub async fn show(Authenticated(user): Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Page> {
    let endpoint = owned(&user, id).await?;

    let rows = WebhookDelivery::query()
        .filter(WebhookDelivery::webhook_endpoint_id.eq(endpoint.id))
        .order_by(WebhookDelivery::id.desc())
        .limit(50)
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
    if let Err(message) = webhook_url::validate(url) {
        laravel::validation::invalid!(url => message);
    }
    if event_types.iter().any(|event_type| !is_event_type(event_type)) {
        laravel::validation::invalid!(event_types => "Choose event types from the list.");
    }
    Ok(())
}
