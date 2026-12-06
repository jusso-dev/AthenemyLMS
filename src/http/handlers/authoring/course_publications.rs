use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::invalid;

use super::courses;
use crate::actions::authoring::{lifecycle, readiness};
use crate::models::{Course, CourseAuthoringPolicy, CourseStatus, User};

pub async fn store(Authenticated(user): Authenticated<User>, mut course: Course) -> laravel::Result<Redirect> {
    user.authorize(CourseAuthoringPolicy::manage, &course).await?;

    if course.status == CourseStatus::Archived {
        invalid!(publish => "Restore this course before publishing it.");
    }
    if course.status == CourseStatus::Published {
        return Ok(redirect!(courses::edit, &course));
    }

    let readiness = readiness::evaluate(&course).await?;
    if !readiness.can_publish {
        let reasons: Vec<&str> = readiness.blockers().map(|check| check.message.as_str()).collect();
        invalid!(publish => format!("Not ready to publish: {}", reasons.join(" ")));
    }

    lifecycle::publish(&mut course, &user).await?;
    inertia::flash("toast", "Course published. Learners can now find it.")?;

    Ok(redirect!(courses::edit, &course))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, mut course: Course) -> laravel::Result<Redirect> {
    user.authorize(CourseAuthoringPolicy::manage, &course).await?;

    if course.status == CourseStatus::Published {
        lifecycle::unpublish(&mut course, &user).await?;
        inertia::flash("toast", "Course moved back to draft.")?;
    }

    Ok(redirect!(courses::edit, &course))
}
