use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;

use crate::actions::automations::runs;
use crate::jobs::automations::RunAutomation;
use crate::models::{AutomationRun, User};
use crate::support::developer::organizations;

#[laravel::input]
#[validate(authenticated)]
pub struct ReplayRun {
    #[serde(default)]
    force: bool,
}

/// Re-runs an automation for the same event and rule. A succeeded run only replays when forced,
/// and only a forced replay may send its notifications again.
pub async fn replay(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
    Valid(input): Valid<ReplayRun>,
) -> laravel::Result<Redirect> {
    let mut run = AutomationRun::find(id).await?.or_abort(404)?;
    organizations::ensure_manages(&user, run.organization_id, organizations::AUTOMATIONS).await?;

    if run.status == "running" {
        inertia::flash("toast", "That run is executing right now.")?;
    } else if runs::replay(&user, &mut run, input.force).await? {
        RunAutomation { run_id: run.id }.dispatch().await?;
        inertia::flash("toast", "Run queued for replay.")?;
    } else {
        inertia::flash(
            "toast",
            "That run already succeeded. Choose “Force replay” to send it again.",
        )?;
    }

    Ok(Redirect::to(format!(
        "/dashboard/automations?organization={}",
        run.organization_id
    )))
}
