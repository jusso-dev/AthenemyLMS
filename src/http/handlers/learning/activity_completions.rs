use laravel::inertia;
use laravel::prelude::*;

use crate::actions::activities::completion::{self, Mode, Rule};
use crate::actions::activities::outline as activities;
use crate::http::handlers::learning::courses::enrollment_for;
use crate::models::{Course, CourseModule, Lesson, User};

/// Ticks off a manually completed activity.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    course_module: CourseModule,
) -> laravel::Result<Redirect> {
    let module = manual_module(&user, &course, course_module).await?;

    if module.kind == "lesson"
        && let Some(lesson_id) = module.ref_id
    {
        let lesson = Lesson::find_or_fail(lesson_id).await?;
        crate::actions::learning::complete_lesson(&user, &course, &lesson).await?;
    }
    completion::set_manual(&user, &course, &module, true).await?;
    inertia::flash("toast", "Marked as done.")?;

    Ok(Redirect::back())
}

/// Un-ticks a manually completed activity.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    course: Course,
    course_module: CourseModule,
) -> laravel::Result<Redirect> {
    let module = manual_module(&user, &course, course_module).await?;
    if module.kind == "lesson" {
        laravel::abort!(422, "Lesson completion can't be undone.");
    }

    completion::set_manual(&user, &course, &module, false).await?;
    inertia::flash("toast", "Marked as not done.")?;

    Ok(Redirect::back())
}

async fn manual_module(user: &User, course: &Course, module: CourseModule) -> laravel::Result<CourseModule> {
    enrollment_for(user, course).await?;
    laravel::abort_unless(module.course_id == course.id, 404)?;
    activities::authorize(user, course, &module.kind, module.ref_id).await?;
    laravel::abort_unless(Rule::of(&module).mode == Mode::Manual, 422)?;

    Ok(module)
}
