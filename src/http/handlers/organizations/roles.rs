use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::actions::audit;
use crate::actions::organizations::{self, CAPABILITIES, PRESETS};
use crate::http::handlers::organizations::{OrganizationScope, managed, members};
use crate::models::{CustomOrganizationRole, Organization, OrganizationMembership, OrganizationPolicy, User};

#[laravel::input]
#[validate(authenticated)]
pub struct RoleForm {
    #[validate(required, max_length(80))]
    name: String,
    #[validate(max_length(500))]
    description: Option<String>,
    #[serde(default)]
    #[validate(max_items(50), distinct, each(max_length(60)))]
    capabilities: Vec<String>,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(scope): Query<OrganizationScope>,
) -> laravel::Result<Page> {
    let organization = managed(&user, scope.organization, "roles.manage").await?;
    let roles = members::custom_roles(organization.id).await?;
    let viewer_role = members::viewer_role(&user, &organization).await?;

    Ok(inertia::render(
        "organizations/Roles",
        props! { organization, roles, viewer_role, capabilities => CAPABILITIES, presets => PRESETS },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    organization: Organization,
    Valid(form): Valid<RoleForm>,
) -> laravel::Result<Redirect> {
    OrganizationPolicy::require(&user, &organization, "roles.manage").await?;
    let capabilities = checked_capabilities(&form.capabilities)?;

    if name_taken(organization.id, &form.name, None).await? {
        invalid!(name => "A role with that name already exists.");
    }

    let role = create!(CustomOrganizationRole {
        organization_id: organization.id,
        name: &form.name,
        description: form.description.as_deref(),
        capabilities: json!(capabilities),
    })
    .await?;
    audit::log(
        Some(organization.id),
        Some(user.id),
        "role.created",
        "custom_organization_role",
        role.id,
        json!({ "name": role.name, "capabilities": role.capabilities }),
    )
    .await?;

    Ok(Redirect::back().with("status", format!("Role \"{}\" created.", role.name)))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut role: CustomOrganizationRole,
    Valid(form): Valid<RoleForm>,
) -> laravel::Result<Redirect> {
    let organization = Organization::find_or_fail(role.organization_id).await?;
    OrganizationPolicy::require(&user, &organization, "roles.manage").await?;
    ensure_not_own_role(&user, &organization, &role).await?;
    let capabilities = checked_capabilities(&form.capabilities)?;

    if name_taken(organization.id, &form.name, Some(role.id)).await? {
        invalid!(name => "A role with that name already exists.");
    }

    let before = json!({ "name": role.name, "capabilities": role.capabilities });
    update!(role {
        name: &form.name,
        description: form.description.as_deref(),
        capabilities: json!(capabilities),
    })
    .await?;
    audit::log(
        Some(organization.id),
        Some(user.id),
        "role.updated",
        "custom_organization_role",
        role.id,
        json!({ "before": before, "after": { "name": role.name, "capabilities": role.capabilities } }),
    )
    .await?;

    Ok(Redirect::back().with("status", "Role updated."))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    role: CustomOrganizationRole,
) -> laravel::Result<Redirect> {
    let organization = Organization::find_or_fail(role.organization_id).await?;
    OrganizationPolicy::require(&user, &organization, "roles.manage").await?;

    update!(OrganizationMembership::query().filter(OrganizationMembership::custom_role_id.eq(role.id)) {
        custom_role_id: None::<i64>,
    })
    .await?;
    let (id, name) = (role.id, role.name.clone());
    role.delete().await?;
    audit::log(
        Some(organization.id),
        Some(user.id),
        "role.deleted",
        "custom_organization_role",
        id,
        json!({ "name": name }),
    )
    .await?;

    Ok(Redirect::back().with("status", "Role deleted."))
}

async fn ensure_not_own_role(
    user: &User,
    organization: &Organization,
    role: &CustomOrganizationRole,
) -> laravel::Result<()> {
    let holds_role = OrganizationMembership::find_for(organization.id, user.id)
        .await?
        .is_some_and(|membership| membership.custom_role_id == Some(role.id));
    if holds_role && !members::acts_as_admin(user, organization).await? {
        invalid!(name => "You can't change the role that grants your own access.");
    }

    Ok(())
}

fn checked_capabilities(capabilities: &[String]) -> laravel::Result<Vec<String>> {
    if let Some(unknown) = capabilities.iter().find(|key| !organizations::is_capability(key)) {
        invalid!(capabilities => format!("Unknown capability: {unknown}."));
    }

    Ok(capabilities.to_vec())
}

async fn name_taken(organization_id: i64, name: &str, except: Option<i64>) -> laravel::Result<bool> {
    CustomOrganizationRole::query()
        .filter(CustomOrganizationRole::organization_id.eq(organization_id))
        .filter(CustomOrganizationRole::name.eq(name))
        .filter(except.map(|id| CustomOrganizationRole::id.ne(id)))
        .exists()
        .await
}
