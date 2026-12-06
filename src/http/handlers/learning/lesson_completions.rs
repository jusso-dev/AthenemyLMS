use laravel::inertia;
use laravel::prelude::*;

use crate::actions::learning;
use crate::http::handlers::learning::courses::enrollment_for;
use crate::http::handlers::learning::lessons::{self, LessonParams};
use crate::http::handlers::learning::outline;
use crate::models::{Certificate, Course, User};

pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Params(params): Params<LessonParams>,
) -> laravel::Result<Redirect> {
    enrollment_for(&user, &course).await?;
    let lesson = outline::course_lesson(&course, params.lesson).await?;

    if lesson
        .available_from
        .is_some_and(|from| from > laravel::now().timestamp())
    {
        laravel::abort!(403, "This lesson isn't available yet.");
    }
    crate::actions::activities::outline::authorize(&user, &course, "lesson", Some(lesson.id)).await?;

    let had_certificate = Certificate::find_for(user.id, course.id).await?.is_some();
    learning::complete_lesson(&user, &course, &lesson).await?;

    let message = match Certificate::find_for(user.id, course.id).await? {
        Some(_) if !had_certificate => "Course complete — your certificate is ready.",
        _ => "Lesson marked complete.",
    };
    inertia::flash("toast", message)?;

    Ok(redirect!(lessons::show, &course, lesson.id))
}
