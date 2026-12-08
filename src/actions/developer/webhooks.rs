use std::time::Instant;

use laravel::db;
use laravel::http::client::{self, reqwest};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::str;
use serde_json::{Value, json};

use crate::actions::audit;
use crate::models::{User, WebhookDelivery, WebhookDeliveryAttempt, WebhookEndpoint};
use crate::support::developer::webhook_url::{self, PublicOnlyResolver};
use crate::support::developer::{generate_signing_secret, is_event_type, signing};

pub const MAX_ATTEMPTS: i32 = 8;
pub const TEST_EVENT: &str = "endpoint.test";
pub const API_VERSION: &str = "2026-12-07";
const LEASE_SECONDS: i64 = 300;

pub struct EndpointInput<'a> {
    pub url: &'a str,
    pub description: Option<&'a str>,
    pub event_types: &'a [String],
}

/// Creates an endpoint and returns the plaintext signing secret, shown to the admin only once.
pub async fn create_endpoint(
    actor: Option<&User>,
    organization_id: i64,
    input: EndpointInput<'_>,
) -> laravel::Result<(WebhookEndpoint, String)> {
    webhook_url::validate_configured(input.url).map_err(|message| laravel::abort_with(422, message))?;

    let secret = generate_signing_secret();
    let event_types = known_event_types(input.event_types);

    let endpoint = create!(WebhookEndpoint {
        organization_id,
        url: input.url,
        signing_secret: &secret,
        event_types: json!(event_types),
        active: true,
        created_by_id: actor.map(|actor| actor.id),
        description: input.description,
        secret_hint: format!("…{}", &secret[secret.len() - 4..]),
    })
    .await?;

    audit::log(
        Some(organization_id),
        actor.map(|actor| actor.id),
        "webhook_endpoint.created",
        "webhook_endpoint",
        endpoint.id,
        json!({ "url": endpoint.url, "event_types": event_types }),
    )
    .await?;

    Ok((endpoint, secret))
}

pub async fn update_endpoint(
    actor: Option<&User>,
    endpoint: &mut WebhookEndpoint,
    input: EndpointInput<'_>,
    active: bool,
) -> laravel::Result<()> {
    webhook_url::validate_configured(input.url).map_err(|message| laravel::abort_with(422, message))?;
    let event_types = known_event_types(input.event_types);

    update!(endpoint {
        url: input.url,
        description: input.description,
        event_types: json!(event_types),
        active,
    })
    .await?;

    audit::log(
        Some(endpoint.organization_id),
        actor.map(|actor| actor.id),
        "webhook_endpoint.updated",
        "webhook_endpoint",
        endpoint.id,
        json!({ "url": endpoint.url, "event_types": event_types, "active": active }),
    )
    .await
}

pub async fn delete_endpoint(actor: Option<&User>, endpoint: WebhookEndpoint) -> laravel::Result<()> {
    audit::log(
        Some(endpoint.organization_id),
        actor.map(|actor| actor.id),
        "webhook_endpoint.deleted",
        "webhook_endpoint",
        endpoint.id,
        json!({ "url": endpoint.url }),
    )
    .await?;

    endpoint.delete().await?;

    Ok(())
}

/// The JSON body sent to endpoints for an event.
pub fn payload(event_type: &str, event_key: &str, organization_id: i64, data: Value) -> Value {
    json!({
        "id": format!("evt_{event_key}"),
        "type": event_type,
        "api_version": API_VERSION,
        "created_at": laravel::now().timestamp().to_string(),
        "organization_id": organization_id,
        "data": data,
    })
}

/// Queues a delivery once per endpoint and event key; returns `None` when it already exists.
pub async fn enqueue(
    endpoint_id: i64,
    event_type: &str,
    event_key: &str,
    payload: &Value,
    learning_event_id: Option<i64>,
) -> laravel::Result<Option<i64>> {
    let now = laravel::now().timestamp();

    db::query!(
        "INSERT INTO webhook_deliveries
            (webhook_endpoint_id, event_type, event_key, payload, status, attempts, learning_event_id, created_at, updated_at)
         VALUES ({endpoint_id}, {event_type}, {event_key}, {payload}, 'pending', 0, {learning_event_id}, {now}, {now})
         ON CONFLICT (webhook_endpoint_id, event_key) DO NOTHING
         RETURNING id"
    )
    .insert_returning_id()
    .await
}

pub async fn send_test(actor: &User, endpoint: &WebhookEndpoint) -> laravel::Result<i64> {
    let key = format!("test_{}", str::random(16).to_lowercase());
    let body = payload(
        TEST_EVENT,
        &key,
        endpoint.organization_id,
        json!({ "message": "This is a test event from Athenemy.", "endpoint_id": endpoint.id, "sent_by": actor.id }),
    );

    enqueue(endpoint.id, TEST_EVENT, &key, &body, None)
        .await?
        .ok_or_else(|| laravel::abort(409))
}

/// Re-sends a delivery with the same payload and event id, a fresh signature, and a new retry budget.
pub async fn replay(actor: &User, delivery: &mut WebhookDelivery, organization_id: i64) -> laravel::Result<()> {
    update!(delivery {
        status: "pending",
        attempts: 0,
        next_retry_at: None::<laravel::time::Timestamp>,
    })
    .await?;

    audit::log(
        Some(organization_id),
        Some(actor.id),
        "webhook_delivery.replayed",
        "webhook_delivery",
        delivery.id,
        json!({ "event_type": delivery.event_type }),
    )
    .await
}

/// Ids of deliveries due for a (re)try, including ones whose sender stopped mid-attempt.
pub async fn due(limit: i64) -> laravel::Result<Vec<i64>> {
    let now = laravel::now().timestamp();
    let stale = (laravel::now() - LEASE_SECONDS.seconds()).timestamp();

    db::query!(
        "SELECT id FROM webhook_deliveries
         WHERE (status IN ('pending', 'retrying') AND (next_retry_at IS NULL OR next_retry_at <= {now}))
            OR (status = 'sending' AND updated_at <= {stale})
         ORDER BY id
         LIMIT {limit}"
    )
    .select_as::<i64>()
    .await
}

/// Seconds to wait after a failed attempt: 1m, 4m, 16m, 64m, ~4h, then 6h.
pub fn retry_delay(attempt: i32) -> i64 {
    let exponent = (attempt.max(1) - 1).min(10) as u32;
    (60_i64 * 4_i64.pow(exponent)).min(6 * 60 * 60)
}

/// Makes one signed delivery attempt and records its outcome. Returns the delay before the next
/// attempt when the delivery should be retried, so the queue job can release itself.
pub async fn deliver(delivery_id: i64) -> laravel::Result<Option<i64>> {
    let Some(attempts) = claim(delivery_id).await? else {
        return Ok(None);
    };

    let mut delivery = WebhookDelivery::find_or_fail(delivery_id).await?;
    let endpoint = WebhookEndpoint::find_or_fail(delivery.webhook_endpoint_id).await?;

    if !endpoint.active && delivery.event_type != TEST_EVENT {
        update!(delivery {
            status: "skipped",
            response_summary: "Endpoint is disabled.",
            next_retry_at: None::<laravel::time::Timestamp>,
        })
        .await?;
        return Ok(None);
    }

    let body = serde_json::to_string(&delivery.payload)?;
    let signed_at = laravel::now().timestamp().as_second();
    let started = Instant::now();
    let outcome = send(&endpoint, &delivery, &body, signed_at).await;
    let duration_ms = i32::try_from(started.elapsed().as_millis()).unwrap_or(i32::MAX);

    let (status_code, error, retryable) = match outcome {
        Ok(code) if (200..300).contains(&code) => (Some(code), None, false),
        Ok(code) => (
            Some(code),
            Some(format!("Endpoint responded with HTTP {code}.")),
            code == 408 || code == 429 || code >= 500,
        ),
        Err(Failure::Rejected(message)) => (None, Some(message.to_owned()), false),
        Err(Failure::Connection) => (
            None,
            Some("Could not connect, or the endpoint timed out.".to_owned()),
            true,
        ),
    };

    let attempt = next_attempt_number(delivery.id).await?;
    create!(WebhookDeliveryAttempt {
        webhook_delivery_id: delivery.id,
        attempt,
        status_code,
        error: error.clone(),
        duration_ms,
        signed_at,
    })
    .await?;

    let max_attempts = if delivery.event_type == TEST_EVENT {
        1
    } else {
        MAX_ATTEMPTS
    };
    let retry = error.is_some() && retryable && attempts < max_attempts;
    let status = match (&error, retry) {
        (None, _) => "delivered",
        (Some(_), true) => "retrying",
        (Some(_), false) => "failed",
    };
    let delay = retry.then(|| retry_delay(attempts));
    let next_retry_at = delay.map(|delay| (laravel::now() + delay.seconds()).timestamp());
    let delivered_at = error.is_none().then(|| laravel::now().timestamp());

    update!(delivery {
        status,
        status_code,
        response_summary: error,
        duration_ms,
        next_retry_at,
        delivered_at,
    })
    .await?;

    if delivered_at.is_some() {
        let id = endpoint.id;
        let now = laravel::now().timestamp();
        db::query!("UPDATE webhook_endpoints SET last_delivery_at = {now} WHERE id = {id}")
            .update()
            .await?;
    }

    Ok(delay)
}

enum Failure {
    Rejected(&'static str),
    Connection,
}

async fn send(
    endpoint: &WebhookEndpoint,
    delivery: &WebhookDelivery,
    body: &str,
    signed_at: i64,
) -> Result<i32, Failure> {
    webhook_url::validate_configured(&endpoint.url).map_err(Failure::Rejected)?;
    if body.len() > 256_000 {
        return Err(Failure::Rejected("Payload exceeds the 256 KB delivery limit."));
    }

    let allowed_hosts = webhook_url::allowed_hosts();
    let response = client::post(&endpoint.url)
        .header(
            "athenemy-signature",
            signing::signature_header(&endpoint.signing_secret, signed_at, body),
        )
        .header("athenemy-event", delivery.event_type.as_str())
        .header("athenemy-delivery", delivery.id.to_string())
        .header("user-agent", "Athenemy-Webhooks/1")
        .timeout(15.seconds())
        .configure_transport(move |transport| {
            transport
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .dns_resolver(PublicOnlyResolver {
                    allowed_hosts: allowed_hosts.clone(),
                })
        })
        .body(body.to_owned(), "application/json")
        .await
        .map_err(|_| Failure::Connection)?;

    Ok(i32::from(response.status().as_u16()))
}

async fn claim(delivery_id: i64) -> laravel::Result<Option<i32>> {
    let now = laravel::now().timestamp();
    let stale = (laravel::now() - LEASE_SECONDS.seconds()).timestamp();

    let row = db::query!(
        "UPDATE webhook_deliveries
         SET status = 'sending', attempts = attempts + 1, updated_at = {now}
         WHERE id = {delivery_id}
           AND ((status IN ('pending', 'retrying') AND (next_retry_at IS NULL OR next_retry_at <= {now}))
             OR (status = 'sending' AND updated_at <= {stale}))
         RETURNING attempts"
    )
    .update_returning()
    .await?;

    row.map(|row| row.try_get::<i32>("attempts")).transpose()
}

async fn next_attempt_number(delivery_id: i64) -> laravel::Result<i32> {
    Ok(db::query!(
        "SELECT COALESCE(MAX(attempt), 0) + 1 FROM webhook_delivery_attempts WHERE webhook_delivery_id = {delivery_id}"
    )
    .scalar::<i32>()
    .await?
    .unwrap_or(1))
}

fn known_event_types(event_types: &[String]) -> Vec<&str> {
    event_types
        .iter()
        .map(String::as_str)
        .filter(|event_type| is_event_type(event_type))
        .collect()
}
