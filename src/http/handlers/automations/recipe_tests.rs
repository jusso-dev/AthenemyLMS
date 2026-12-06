use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;

use crate::actions::automations::runs;
use crate::models::{AutomationRule, User};
use crate::support::developer::organizations;

/// Dry-runs a rule against a sample event and flashes the preview; nothing is sent or stored.
pub async fn store(Authenticated(user): Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    let rule = AutomationRule::find(id).await?.or_abort(404)?;
    organizations::ensure_manages(&user, rule.organization_id, organizations::AUTOMATIONS).await?;

    let result = runs::dry_run(&rule, &user).await?;
    inertia::flash("recipe_test", result)?;

    Ok(Redirect::to(format!(
        "/dashboard/automations?organization={}#rule-{}",
        rule.organization_id, rule.id
    )))
}
