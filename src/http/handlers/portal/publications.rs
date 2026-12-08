use laravel::prelude::*;
use serde_json::json;

use crate::actions::{audit, portal};
use crate::models::{Organization, OrganizationPolicy, User};

pub async fn store(Authenticated(user): Authenticated<User>, organization: Organization) -> laravel::Result<Redirect> {
    OrganizationPolicy::require(&user, &organization, "portal.manage").await?;

    let portal = portal::publish(portal::ensure(organization.id).await?).await?;
    audit::log(
        Some(organization.id),
        Some(user.id),
        "portal.published",
        "organization_portal",
        portal.id,
        json!({ "published_at": portal.published_at }),
    )
    .await?;

    Ok(Redirect::back().with("status", "Portal published. Your changes are live."))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    organization: Organization,
) -> laravel::Result<Redirect> {
    OrganizationPolicy::require(&user, &organization, "portal.manage").await?;

    let portal = portal::unpublish(portal::ensure(organization.id).await?).await?;
    audit::log(
        Some(organization.id),
        Some(user.id),
        "portal.unpublished",
        "organization_portal",
        portal.id,
        json!({}),
    )
    .await?;

    Ok(Redirect::back().with("status", "Portal taken offline. Public pages now return 404."))
}
