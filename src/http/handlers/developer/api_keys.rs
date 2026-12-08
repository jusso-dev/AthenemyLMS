use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;
use laravel::time::civil::Date;
use serde_json::json;

use crate::actions::developer::{self, NewApiKey};
use crate::models::{ApiKey, User};
use crate::support::developer::{is_scope, organizations};

#[laravel::input]
#[validate(authenticated)]
pub struct StoreApiKey {
    #[validate(required, min_value(1))]
    organization_id: i64,
    #[validate(required, max_length(120))]
    name: String,
    #[validate(required, min_items(1), max_items(10), distinct, each(max_length(64)))]
    scopes: Vec<String>,
    #[validate(after_today)]
    expires_on: Option<Date>,
    #[validate(min_value(1), max_value(10000))]
    rate_limit_per_minute: Option<i32>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<StoreApiKey>,
) -> laravel::Result<Redirect> {
    organizations::ensure_manages(&user, input.organization_id, organizations::DEVELOPER).await?;
    if input.scopes.iter().any(|scope| !is_scope(scope)) {
        laravel::validation::invalid!(scopes => "Choose scopes from the list.");
    }

    let expires_at = match input.expires_on {
        Some(date) => Some(date.at(23, 59, 59, 0).in_tz("UTC")?.timestamp()),
        None => None,
    };

    let (key, raw) = developer::create_api_key(
        &user,
        NewApiKey {
            organization_id: input.organization_id,
            name: &input.name,
            scopes: &input.scopes,
            expires_at,
            rate_limit_per_minute: input.rate_limit_per_minute.unwrap_or(120),
        },
    )
    .await?;

    inertia::flash("secret", json!({ "kind": "api_key", "name": key.name, "value": raw }))?;
    inertia::flash("toast", "API key created. Copy it now — it won't be shown again.")?;

    Ok(Redirect::to(format!(
        "/dashboard/developer?organization={}",
        input.organization_id
    )))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    let mut key = ApiKey::find(id).await?.or_abort(404)?;
    organizations::ensure_manages(&user, key.organization_id, organizations::DEVELOPER).await?;

    developer::revoke_api_key(&user, &mut key).await?;
    inertia::flash("toast", "API key revoked.")?;

    Ok(Redirect::to(format!(
        "/dashboard/developer?organization={}",
        key.organization_id
    )))
}
