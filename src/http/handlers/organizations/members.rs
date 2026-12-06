use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::json;

use crate::actions::{audit, organizations};
use crate::http::handlers::organizations::{OrganizationScope, managed};
use crate::models::{
    CustomOrganizationRole, Organization, OrganizationMembership, OrganizationPolicy, OrganizationRole, User,
};

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateMember {
    role: OrganizationRole,
    custom_role_id: Option<i64>,
}

#[derive(Serialize)]
struct MemberRow {
    id: i64,
    role: OrganizationRole,
    custom_role_id: Option<i64>,
    joined_at: laravel::time::Timestamp,
    user: MemberUser,
}

#[derive(Serialize)]
struct MemberUser {
    id: i64,
    name: String,
    email: String,
    suspended: bool,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(scope): Query<OrganizationScope>,
) -> laravel::Result<Page> {
    let organization = managed(&user, scope.organization, "members.manage").await?;
    let memberships = OrganizationMembership::query()
        .filter(OrganizationMembership::organization_id.eq(organization.id))
        .with(OrganizationMembership::user)
        .order_by(OrganizationMembership::created_at)
        .order_by(OrganizationMembership::id)
        .get()
        .await?;
    let members: Vec<MemberRow> = memberships
        .into_iter()
        .map(|membership| {
            let member: &User = &membership.user;
            MemberRow {
                id: membership.id,
                role: membership.role,
                custom_role_id: membership.custom_role_id,
                joined_at: membership.created_at,
                user: MemberUser {
                    id: member.id,
                    name: member.name.clone(),
                    email: member.email.clone(),
                    suspended: member.suspended_at.is_some(),
                },
            }
        })
        .collect();
    let roles = custom_roles(organization.id).await?;
    let viewer_role = viewer_role(&user, &organization).await?;

    Ok(inertia::render(
        "organizations/Members",
        props! { organization, members, roles, viewer_role },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut membership: OrganizationMembership,
    Valid(form): Valid<UpdateMember>,
) -> laravel::Result<Redirect> {
    let organization = Organization::find_or_fail(membership.organization_id).await?;
    OrganizationPolicy::require(&user, &organization, "members.manage").await?;

    let touches_owner = membership.role == OrganizationRole::Owner || form.role == OrganizationRole::Owner;
    if touches_owner && !acts_as_owner(&user, &organization).await? {
        invalid!(role => "Only an owner can grant or change the owner role.");
    }
    if !acts_as_admin(&user, &organization).await?
        && (membership.user_id == user.id
            || form.role == OrganizationRole::Admin
            || membership.role == OrganizationRole::Admin)
    {
        invalid!(role => "Only owners and admins can change admins or their own role.");
    }
    if membership.role == OrganizationRole::Owner
        && form.role != OrganizationRole::Owner
        && organizations::owner_count(organization.id).await? <= 1
    {
        invalid!(role => "An organisation must keep at least one owner.");
    }
    if let Some(role_id) = form.custom_role_id
        && !CustomOrganizationRole::query()
            .filter(CustomOrganizationRole::id.eq(role_id))
            .filter(CustomOrganizationRole::organization_id.eq(organization.id))
            .exists()
            .await?
    {
        invalid!(custom_role_id => "Choose a role from this organisation.");
    }

    let before = json!({ "role": membership.role, "custom_role_id": membership.custom_role_id });
    update!(membership {
        role: form.role,
        custom_role_id: form.custom_role_id,
    })
    .await?;
    audit::log(
        Some(organization.id),
        Some(user.id),
        "member.role_changed",
        "organization_membership",
        membership.id,
        json!({
            "user_id": membership.user_id,
            "before": before,
            "after": { "role": membership.role, "custom_role_id": membership.custom_role_id },
        }),
    )
    .await?;

    Ok(Redirect::back().with("status", "Member updated."))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    membership: OrganizationMembership,
) -> laravel::Result<Redirect> {
    let organization = Organization::find_or_fail(membership.organization_id).await?;
    OrganizationPolicy::require(&user, &organization, "members.manage").await?;

    if membership.role == OrganizationRole::Owner {
        if !acts_as_owner(&user, &organization).await? {
            laravel::abort!(403, "Only an owner can remove another owner.");
        }
        if organizations::owner_count(organization.id).await? <= 1 {
            return Ok(Redirect::back().with("status", "You can't remove the last owner of an organisation."));
        }
    }

    let (membership_id, member_id, role) = (membership.id, membership.user_id, membership.role);
    membership.delete().await?;
    audit::log(
        Some(organization.id),
        Some(user.id),
        "member.removed",
        "organization_membership",
        membership_id,
        json!({ "user_id": member_id, "role": role }),
    )
    .await?;

    Ok(Redirect::back().with("status", "Member removed."))
}

pub async fn custom_roles(organization_id: i64) -> laravel::Result<Vec<CustomOrganizationRole>> {
    CustomOrganizationRole::query()
        .filter(CustomOrganizationRole::organization_id.eq(organization_id))
        .order_by(CustomOrganizationRole::name)
        .get()
        .await
}

pub async fn viewer_role(user: &User, organization: &Organization) -> laravel::Result<Option<OrganizationRole>> {
    Ok(OrganizationMembership::find_for(organization.id, user.id)
        .await?
        .map(|membership| membership.role))
}

/// Owners and admins by base role; custom-role grants never let someone raise their own access...
pub async fn acts_as_admin(user: &User, organization: &Organization) -> laravel::Result<bool> {
    Ok(user.is_admin()
        || viewer_role(user, organization)
            .await?
            .is_some_and(OrganizationRole::can_manage_organization))
}

async fn acts_as_owner(user: &User, organization: &Organization) -> laravel::Result<bool> {
    Ok(user.is_admin() || viewer_role(user, organization).await? == Some(OrganizationRole::Owner))
}
