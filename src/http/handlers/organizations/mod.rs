pub mod audit_exports;
pub mod audit_logs;
pub mod invitation_resends;
pub mod invitations;
pub mod members;
pub mod onboarding;
pub mod organization_invitations;
pub mod privacy;
pub mod roles;
pub mod settings;
pub mod training_record_exports;

use laravel::prelude::*;

use crate::models::{Organization, OrganizationMembership, OrganizationPolicy, User};

#[laravel::query]
pub struct OrganizationScope {
    pub organization: Option<i64>,
}

/// Resolves the organisation the signed-in user may work on with `capability`: the requested one,
/// or the first one where they hold it.
pub async fn managed(user: &User, requested: Option<i64>, capability: &str) -> laravel::Result<Organization> {
    let organization = match requested {
        Some(id) => Organization::find(id).await?.or_abort(404)?,
        None => first_managed(user, capability).await?.or_abort(404)?,
    };

    OrganizationPolicy::require(user, &organization, capability).await?;

    Ok(organization)
}

async fn first_managed(user: &User, capability: &str) -> laravel::Result<Option<Organization>> {
    let ids = OrganizationMembership::organization_ids_with(user.id, capability).await?;

    match ids.first() {
        Some(id) => Organization::find(*id).await,
        None => Ok(None),
    }
}
