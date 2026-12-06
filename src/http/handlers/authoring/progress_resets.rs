use laravel::inertia;
use laravel::prelude::*;

use super::participants;
use crate::actions::learning;
use crate::models::{Course, CourseAuthoringPolicy, Enrollment, User};

/// Teacher/admin action: reset a learner's progress so they can re-take the course. Revokes the
/// certificate and is audit-logged.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    enrollment: Enrollment,
) -> laravel::Result<Redirect> {
    user.authorize(CourseAuthoringPolicy::manage, &course).await?;
    if enrollment.course_id != course.id {
        return Err(laravel::abort(404));
    }

    learning::reset_progress(&user, &enrollment, &course).await?;
    inertia::flash("toast", "Progress reset. The learner can re-take the course.")?;

    Ok(redirect!(participants::index, &course))
}
