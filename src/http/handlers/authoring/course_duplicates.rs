use laravel::inertia;
use laravel::prelude::*;
use serde_json::json;

use super::courses;
use crate::actions::authoring::{lifecycle, transfer};
use crate::models::{Course, CourseAuthoringPolicy, CourseStatus, User};

pub async fn store(Authenticated(user): Authenticated<User>, course: Course) -> laravel::Result<Redirect> {
    user.authorize(CourseAuthoringPolicy::manage, &course).await?;

    let mut export = transfer::export(&course).await?;
    export.course.title = format!("{} (copy)", course.title);
    let copy = transfer::import(export, &user, course.organization_id).await?;

    lifecycle::record(
        &copy,
        &user,
        "duplicated",
        None,
        Some(CourseStatus::Draft),
        json!({ "source_course_id": course.id }),
    )
    .await?;
    inertia::flash("toast", "Course duplicated as a draft.")?;

    Ok(redirect!(courses::edit, &copy))
}
