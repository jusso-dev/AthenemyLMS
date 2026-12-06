use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;

use crate::actions::automations::presets;
use crate::models::User;
use crate::support::developer::organizations;

#[laravel::input]
#[validate(authenticated)]
pub struct InstallPreset {
    #[validate(required, max_length(64))]
    preset: String,
}

/// Adds a built-in recipe to the organisation as an enabled, editable rule.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(organization_id): Params<i64>,
    Valid(input): Valid<InstallPreset>,
) -> laravel::Result<Redirect> {
    organizations::ensure_manages(&user, organization_id, organizations::AUTOMATIONS).await?;
    let Some(preset) = presets::find(&input.preset) else {
        laravel::validation::invalid!(preset => "Choose a recipe from the list.");
    };

    presets::install(&user, organization_id, preset).await?;
    inertia::flash("toast", format!("Added “{}”.", preset.name))?;

    Ok(Redirect::to(format!(
        "/dashboard/automations?organization={organization_id}"
    )))
}
