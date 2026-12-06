pub mod api;
pub mod api_achievements;
pub mod api_activities;
pub mod api_keys;
pub mod api_logs;
pub mod api_resources;
pub mod course_outlines;
pub mod deliveries;
pub mod docs;
pub mod webhook_endpoints;

use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{ApiKey, User, WebhookEndpoint};
use crate::support::developer::organizations;
use crate::support::developer::{EVENT_TYPES, SCOPES};

#[laravel::query]
pub struct OrganizationQuery {
    pub organization: Option<i64>,
}

#[derive(Serialize)]
struct KeyRow {
    id: i64,
    name: String,
    key_prefix: String,
    scopes: serde_json::Value,
    rate_limit_per_minute: i32,
    expires_at: Option<Timestamp>,
    revoked_at: Option<Timestamp>,
    last_used_at: Option<Timestamp>,
    created_at: Timestamp,
}

#[derive(Serialize)]
struct EndpointRow {
    id: i64,
    url: String,
    description: Option<String>,
    event_types: serde_json::Value,
    active: bool,
    secret_hint: Option<String>,
    last_delivery_at: Option<Timestamp>,
    failed_deliveries: i64,
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    laravel::http::Query(query): laravel::http::Query<OrganizationQuery>,
) -> laravel::Result<Page> {
    let (organization, organizations) =
        organizations::current(&user, query.organization, organizations::DEVELOPER).await?;

    let keys: Vec<KeyRow> = ApiKey::query()
        .filter(ApiKey::organization_id.eq(organization.id))
        .order_by(ApiKey::id.desc())
        .get()
        .await?
        .into_iter()
        .map(|key| KeyRow {
            id: key.id,
            name: key.name,
            key_prefix: key.key_prefix,
            scopes: key.scopes,
            rate_limit_per_minute: key.rate_limit_per_minute,
            expires_at: key.expires_at,
            revoked_at: key.revoked_at,
            last_used_at: key.last_used_at,
            created_at: key.created_at,
        })
        .collect();

    let mut endpoints = Vec::new();
    for endpoint in WebhookEndpoint::query()
        .filter(WebhookEndpoint::organization_id.eq(organization.id))
        .order_by(WebhookEndpoint::id.desc())
        .get()
        .await?
    {
        let id = endpoint.id;
        let failed_deliveries = laravel::db::query!(
            "SELECT COUNT(*) FROM webhook_deliveries WHERE webhook_endpoint_id = {id} AND status = 'failed'"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
        endpoints.push(EndpointRow {
            id,
            url: endpoint.url,
            description: endpoint.description,
            event_types: endpoint.event_types,
            active: endpoint.active,
            secret_hint: endpoint.secret_hint,
            last_delivery_at: endpoint.last_delivery_at,
            failed_deliveries,
        });
    }

    let scopes: Vec<serde_json::Value> = SCOPES
        .iter()
        .map(|(scope, description)| serde_json::json!({ "value": scope, "description": description }))
        .collect();

    Ok(inertia::render(
        "developer/Index",
        props! {
            organization,
            organizations,
            keys,
            endpoints,
            scopes,
            event_types => EVENT_TYPES,
            api_base => format!("{}/api/v1", laravel::config().app.url.trim_end_matches('/')),
        },
    ))
}
