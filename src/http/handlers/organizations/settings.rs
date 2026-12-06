use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::audit;
use crate::http::handlers::organizations::{OrganizationScope, managed, members};
use crate::models::{Organization, OrganizationPolicy, User};

#[laravel::input(fills = Organization)]
#[validate(authenticated)]
pub struct OrganizationForm {
    #[validate(required, min_length(2), max_length(120))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, min_length(2), max_length(60), alpha_dash, ascii, unique(Organization::slug, ignore = route("organization")))]
    slug: String,
    #[transform(lowercase)]
    #[validate(email, max_length(255))]
    support_email: Option<String>,
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(scope): Query<OrganizationScope>,
) -> laravel::Result<Page> {
    let organization = managed(&user, scope.organization, "organization.manage").await?;
    let viewer_role = members::viewer_role(&user, &organization).await?;

    Ok(inertia::render(
        "organizations/Settings",
        props! { organization, viewer_role },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut organization: Organization,
    Valid(form): Valid<OrganizationForm>,
) -> laravel::Result<Redirect> {
    OrganizationPolicy::require(&user, &organization, "organization.manage").await?;
    let before =
        json!({ "name": organization.name, "slug": organization.slug, "support_email": organization.support_email });

    update!(organization { ..form }).await?;
    audit::log(
        Some(organization.id),
        Some(user.id),
        "organization.updated",
        "organization",
        organization.id,
        json!({
            "before": before,
            "after": { "name": organization.name, "slug": organization.slug, "support_email": organization.support_email },
        }),
    )
    .await?;

    Ok(Redirect::back().with("status", "Organisation settings saved."))
}
