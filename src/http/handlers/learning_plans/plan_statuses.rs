use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use super::authorize_review;
use crate::actions::{audit, learning_plans};
use crate::models::{LearningPlan, PlanStatus, User};

#[laravel::input]
#[validate(authenticated)]
pub struct StatusChange {
    #[validate(required)]
    pub status: PlanStatus,
}

/// Reviewers move plans through draft → in review → active → complete (and back where it makes sense).
pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut plan: LearningPlan,
    Valid(form): Valid<StatusChange>,
) -> laravel::Result<Redirect> {
    authorize_review(&user, &plan).await?;
    let before = plan.status;
    if !learning_plans::transition(&mut plan, form.status, &user).await? {
        invalid!(status => "That status change isn't allowed from the plan's current status.");
    }
    audit::log(
        Some(plan.organization_id),
        Some(user.id),
        "learning_plan.status_changed",
        "learning_plan",
        plan.id,
        json!({ "from": before, "to": plan.status }),
    )
    .await?;

    inertia::flash("toast", "Plan status updated.")?;
    Ok(Redirect::back())
}
