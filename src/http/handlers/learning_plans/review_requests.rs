use laravel::inertia;
use laravel::prelude::*;

use crate::actions::learning_plans;
use crate::models::{LearningPlan, User};

/// The learner asks a reviewer to look at their draft plan.
pub async fn store(Authenticated(user): Authenticated<User>, mut plan: LearningPlan) -> laravel::Result<Redirect> {
    if plan.user_id != user.id {
        return Err(laravel::abort(404));
    }

    if learning_plans::request_review(&mut plan).await? {
        inertia::flash("toast", "Review requested.")?;
    } else {
        inertia::flash("toast", "Only draft plans can be sent for review.")?;
    }

    Ok(Redirect::back())
}
