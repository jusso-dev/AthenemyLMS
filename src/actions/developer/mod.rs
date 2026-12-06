pub mod api_logs;
pub mod webhooks;

use laravel::model::{create, update};
use laravel::time::Timestamp;
use serde_json::json;

use crate::actions::audit;
use crate::models::{ApiKey, User};
use crate::support::developer::{generate_api_key, hash_key, is_scope, key_prefix};

pub struct NewApiKey<'a> {
    pub organization_id: i64,
    pub name: &'a str,
    pub scopes: &'a [String],
    pub expires_at: Option<Timestamp>,
    pub rate_limit_per_minute: i32,
}

/// Creates a key and returns it with the raw secret, which is never stored and shown only once.
pub async fn create_api_key(actor: &User, input: NewApiKey<'_>) -> laravel::Result<(ApiKey, String)> {
    let raw = generate_api_key();
    let scopes: Vec<&str> = input
        .scopes
        .iter()
        .map(String::as_str)
        .filter(|scope| is_scope(scope))
        .collect();

    let key = create!(ApiKey {
        organization_id: input.organization_id,
        name: input.name,
        key_prefix: key_prefix(&raw),
        key_hash: hash_key(&raw),
        scopes: json!(scopes),
        created_by_id: Some(actor.id),
        expires_at: input.expires_at,
        rate_limit_per_minute: input.rate_limit_per_minute,
    })
    .await?;

    audit::log(
        Some(input.organization_id),
        Some(actor.id),
        "api_key.created",
        "api_key",
        key.id,
        json!({ "name": key.name, "scopes": scopes, "prefix": key.key_prefix }),
    )
    .await?;

    Ok((key, raw))
}

pub async fn revoke_api_key(actor: &User, key: &mut ApiKey) -> laravel::Result<()> {
    if key.revoked_at.is_some() {
        return Ok(());
    }

    update!(key {
        revoked_at: laravel::now()
    })
    .await?;

    audit::log(
        Some(key.organization_id),
        Some(actor.id),
        "api_key.revoked",
        "api_key",
        key.id,
        json!({ "prefix": key.key_prefix }),
    )
    .await
}
