use laravel::inertia;
use laravel::prelude::*;

use crate::actions::activities::criteria::Criteria;
use crate::actions::learning;
use crate::http::handlers::learning::courses::{self, enrollment_for};
use crate::models::{Course, CourseCompletionMark, User};

/// Manual self-completion: the learner declares the course done when the course allows it.
pub async fn store(Authenticated(user): Authenticated<User>, course: Course) -> laravel::Result<Redirect> {
    enrollment_for(&user, &course).await?;
    let allowed = Criteria::of(&course).is_some_and(|criteria| criteria.self_completion);
    laravel::abort_unless(allowed, 404)?;

    CourseCompletionMark::first_or_create(
        CourseCompletionMark::course_id.eq(course.id)
            & CourseCompletionMark::user_id.eq(user.id)
            & CourseCompletionMark::kind.eq("self"),
        laravel::model::create!(CourseCompletionMark {
            course_id: course.id,
            user_id: user.id,
            kind: "self",
            marked_by_id: Some(user.id),
        }),
    )
    .await?;
    learning::evaluate_completion(&user, &course).await?;
    inertia::flash("toast", "Thanks — you've marked this course complete.")?;

    Ok(redirect!(courses::show, &course))
}
