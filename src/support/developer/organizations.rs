use serde::Serialize;

use crate::models::{Organization, OrganizationMembership, OrganizationRole, User};

#[derive(Clone, Serialize)]
pub struct ManagedOrganization {
    pub id: i64,
    pub name: String,
    pub slug: String,
}

/// Organizations the user administers: owner/admin memberships, or every organization for site admins.
pub async fn managed_by(user: &User) -> laravel::Result<Vec<ManagedOrganization>> {
    let organizations = if user.is_admin() {
        Organization::query().order_by(Organization::name).get().await?
    } else {
        let ids: Vec<i64> = OrganizationMembership::query()
            .filter(OrganizationMembership::user_id.eq(user.id))
            .filter(OrganizationMembership::role.is_in([OrganizationRole::Owner, OrganizationRole::Admin]))
            .pluck(OrganizationMembership::organization_id)
            .await?;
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
) -> laravel::Result<(ManagedOrganization, Vec<ManagedOrganization>)> {
    let managed = managed_by(user).await?;
    let current = match requested {
        Some(id) => managed.iter().find(|organization| organization.id == id),
        None => managed.first(),
    }
    .cloned()
    .ok_or_else(|| laravel::abort_with(403, "You need to be an organisation owner or admin."))?;

    Ok((current, managed))
}

/// Whether the user may administer the organization; callers respond 404 otherwise.
pub async fn can_manage(user: &User, organization_id: i64) -> laravel::Result<bool> {
    if user.is_admin() {
        return Ok(true);
    }
    OrganizationMembership::can_manage_organization(organization_id, user.id).await
}

pub async fn ensure_manages(user: &User, organization_id: i64) -> laravel::Result<()> {
    if can_manage(user, organization_id).await? {
        Ok(())
    } else {
        Err(laravel::abort(404))
    }
}
