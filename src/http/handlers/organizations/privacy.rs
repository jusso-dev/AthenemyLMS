use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::{audit, organizations};
use crate::http::handlers::organizations::{OrganizationScope, managed, members};
use crate::models::{Organization, OrganizationPolicy, User};

#[laravel::input]
#[validate(authenticated)]
pub struct PrivacyForm {
    #[serde(default)]
    allow_public_catalog: bool,
    #[serde(default)]
    allow_public_certificates: bool,
    #[serde(default)]
    require_mfa_for_admins: bool,
    #[serde(default)]
    export_training_records_enabled: bool,
    #[validate(min_value(30), max_value(3650))]
    data_retention_days: Option<i32>,
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(scope): Query<OrganizationScope>,
) -> laravel::Result<Page> {
    let organization = managed(&user, scope.organization, "privacy.manage").await?;
    let privacy = organizations::privacy_settings(organization.id).await?;
    let viewer_role = members::viewer_role(&user, &organization).await?;

    Ok(inertia::render(
        "organizations/Privacy",
        props! { organization, privacy, viewer_role },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    organization: Organization,
    Valid(form): Valid<PrivacyForm>,
) -> laravel::Result<Redirect> {
    OrganizationPolicy::require(&user, &organization, "privacy.manage").await?;
    let mut privacy = organizations::privacy_settings(organization.id).await?;
    let before = json!(privacy);

    update!(privacy {
        allow_public_catalog: form.allow_public_catalog,
        allow_public_certificates: form.allow_public_certificates,
        require_mfa_for_admins: form.require_mfa_for_admins,
        export_training_records_enabled: form.export_training_records_enabled,
        data_retention_days: form.data_retention_days,
    })
    .await?;
    audit::log(
        Some(organization.id),
        Some(user.id),
        "privacy.updated",
        "organization_privacy_settings",
        privacy.id,
        json!({ "before": before, "after": privacy }),
    )
    .await?;

    Ok(Redirect::back().with("status", "Privacy settings saved."))
}
