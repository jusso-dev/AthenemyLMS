use serde::Serialize;

use crate::models::{Organization, OrganizationMembership, User};

pub const DEVELOPER: &str = "developer.manage";
pub const AUTOMATIONS: &str = "automations.manage";

#[derive(Clone, Serialize)]
pub struct ManagedOrganization {
    pub id: i64,
    pub name: String,
    pub slug: String,
}

/// Organizations where the user holds `capability` (base or custom role), or every organization for site admins.
pub async fn managed_by(user: &User, capability: &str) -> laravel::Result<Vec<ManagedOrganization>> {
    let organizations = if user.is_admin() {
        Organization::query().order_by(Organization::name).get().await?
    } else {
        let ids = OrganizationMembership::organization_ids_with(user.id, capability).await?;
        Organization::query()
            .filter(Organization::id.is_in(ids))
            .order_by(Organization::name)
            .get()
            .await?
    };

    Ok(organizations
        .into_iter()
        .map(|organization| ManagedOrganization {
            id: organization.id,
            name: organization.name,
            slug: organization.slug,
        })
        .collect())
}

/// The organization an admin page works on: the requested one if the user manages it, else their first.
pub async fn current(
    user: &User,
    requested: Option<i64>,
    capability: &str,
) -> laravel::Result<(ManagedOrganization, Vec<ManagedOrganization>)> {
    let managed = managed_by(user, capability).await?;
    let current = match requested {
        Some(id) => managed.iter().find(|organization| organization.id == id),
        None => managed.first(),
    }
    .cloned()
    .ok_or_else(|| laravel::abort_with(403, "Your organisation role doesn't allow that."))?;

    Ok((current, managed))
}

/// Whether the user holds `capability` in the organization; callers respond 404 otherwise.
pub async fn can_manage(user: &User, organization_id: i64, capability: &str) -> laravel::Result<bool> {
    if user.is_admin() {
        return Ok(true);
    }
    OrganizationMembership::has_capability(organization_id, user.id, capability).await
}

pub async fn ensure_manages(user: &User, organization_id: i64, capability: &str) -> laravel::Result<()> {
    if can_manage(user, organization_id, capability).await? {
        Ok(())
    } else {
        Err(laravel::abort(404))
    }
}
