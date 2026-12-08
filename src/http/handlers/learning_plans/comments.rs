use laravel::inertia;
use laravel::model::create;
use laravel::prelude::*;

use super::can_review;
use crate::models::{LearningPlan, LearningPlanComment, User};

#[laravel::input]
#[validate(authenticated)]
pub struct NewComment {
    #[validate(required, max_length(4000))]
    pub body: String,
}

/// The learner and reviewers discuss a plan.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    plan: LearningPlan,
    Valid(form): Valid<NewComment>,
) -> laravel::Result<Redirect> {
    if plan.user_id != user.id && !can_review(&user, &plan).await? {
        return Err(laravel::abort(404));
    }

    create!(LearningPlanComment {
        plan_id: plan.id,
        author_id: user.id,
        body: form.body.trim(),
    })
    .await?;

    inertia::flash("toast", "Comment added.")?;
    Ok(Redirect::back())
}
