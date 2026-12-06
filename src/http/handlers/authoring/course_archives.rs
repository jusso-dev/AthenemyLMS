use laravel::inertia;
use laravel::prelude::*;

use super::courses;
use crate::actions::authoring::lifecycle;
use crate::models::{Course, CourseAuthoringPolicy, CourseStatus, User};

pub async fn store(Authenticated(user): Authenticated<User>, mut course: Course) -> laravel::Result<Redirect> {
    user.authorize(CourseAuthoringPolicy::manage, &course).await?;

    if course.status != CourseStatus::Archived {
        lifecycle::archive(&mut course, &user).await?;
        inertia::flash("toast", "Course archived. Learner records are preserved.")?;
    }

    Ok(redirect!(courses::edit, &course))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, mut course: Course) -> laravel::Result<Redirect> {
    user.authorize(CourseAuthoringPolicy::manage, &course).await?;

    if course.status == CourseStatus::Archived {
        lifecycle::restore(&mut course, &user).await?;
        inertia::flash("toast", "Course restored as a draft.")?;
    }

    Ok(redirect!(courses::edit, &course))
}
