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

use laravel::prelude::*;

use crate::models::{Organization, OrganizationMembership, OrganizationPolicy, User};

#[laravel::query]
pub struct OrganizationScope {
    pub organization: Option<i64>,
}

/// Resolves the organisation the signed-in user manages: the requested one, or their first managed one.
pub async fn managed(user: &User, requested: Option<i64>) -> laravel::Result<Organization> {
    let organization = match requested {
        Some(id) => Organization::find(id).await?.or_abort(404)?,
        None => first_managed(user).await?.or_abort(404)?,
    };

    user.authorize(OrganizationPolicy::manage, &organization).await?;

    Ok(organization)
}

async fn first_managed(user: &User) -> laravel::Result<Option<Organization>> {
    let memberships = OrganizationMembership::query()
        .filter(OrganizationMembership::user_id.eq(user.id))
        .with(OrganizationMembership::organization)
        .order_by(OrganizationMembership::created_at)
        .get()
        .await?;

    Ok(memberships
        .into_iter()
        .find(|membership| membership.role.can_manage_organization())
        .map(|membership| Organization::clone(&membership.organization)))
}
