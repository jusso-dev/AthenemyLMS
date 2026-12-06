use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::Inertia;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::actions::{audit, organizations};
use crate::models::{OrganizationMembership, OrganizationRole, User};

#[laravel::input]
#[validate(authenticated, form = "delete_account")]
pub struct DeleteAccount {
    #[validate(required, current_password)]
    password: Password,
    #[validate(required)]
    confirmation: String,
}

pub async fn destroy(
    auth: Auth<User>,
    inertia: Inertia,
    Valid(form): Valid<DeleteAccount>,
) -> laravel::Result<Redirect> {
    let user = auth.user().await?.or_abort(401)?;

    if form.confirmation.trim() != "DELETE" {
        invalid!(confirmation => "Type DELETE to confirm.");
    }
    if let Some(organization_id) = sole_owned_organization(&user).await? {
        invalid!(confirmation => format!(
            "Transfer ownership of organisation #{organization_id} before deleting your account."
        ));
    }

    audit::log(
        None,
        Some(user.id),
        "user.deleted",
        "user",
        user.id,
        json!({ "email": user.email }),
    )
    .await?;
    auth.logout().await?;
    user.delete().await?;
    inertia.clear_history();

    Ok(Redirect::to("/").with("status", "Your account has been deleted."))
}

async fn sole_owned_organization(user: &User) -> laravel::Result<Option<i64>> {
    let owned = OrganizationMembership::query()
        .filter(OrganizationMembership::user_id.eq(user.id))
        .filter(OrganizationMembership::role.eq(OrganizationRole::Owner))
        .pluck(OrganizationMembership::organization_id)
        .await?;

    for organization_id in owned {
        if organizations::owner_count(organization_id).await? <= 1 {
            return Ok(Some(organization_id));
        }
    }

    Ok(None)
}
