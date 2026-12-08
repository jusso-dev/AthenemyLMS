use laravel::inertia;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::invalid;

use crate::actions;
use crate::http::handlers::learning;
use crate::models::{Course, Enrollment, User};

#[laravel::input]
#[validate(authenticated)]
pub struct NewEnrollment {
    #[validate(max_length(255))]
    enrollment_key: Option<String>,
}

/// Self-enrols the learner in a free course, checking the course's enrolment key when it has one.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Valid(input): Valid<NewEnrollment>,
) -> laravel::Result<Redirect> {
    if !course.is_listed_for(Some(&user)).await? {
        laravel::abort!(404);
    }

    if Enrollment::has_access(user.id, course.id).await? {
        return Ok(redirect!(learning::courses::show, &course));
    }

    if !course.is_free() {
        return Ok(Redirect::to(format!("/courses/{}/checkout", course.slug)));
    }

    if !course.self_enrollment {
        invalid!(enrollment_key => "Self-enrolment is closed for this course. Ask your instructor to enrol you.");
    }

    if course.has_enrollment_key() {
        check_key(&user, &course, input.enrollment_key.as_deref()).await?;
    }

    actions::enrollments::enroll(&user, &course, "self").await?;
    inertia::flash("toast", format!("You're enrolled in {}.", course.title))?;

    Ok(redirect!(learning::courses::show, &course))
}

async fn check_key(user: &User, course: &Course, given: Option<&str>) -> laravel::Result<()> {
    let limit = Limit::per_minute(5);
    let throttle = format!("enrollment-key:{}:{}", user.id, course.id);

    rate_limit::check(&throttle, limit).await??;

    let expected = course.enrollment_key.as_deref().unwrap_or_default();
    match given.map(str::trim) {
        None | Some("") => invalid!(enrollment_key => "This course needs an enrolment key."),
        Some(key) if !constant_time_eq(key.as_bytes(), expected.as_bytes()) => {
            rate_limit::hit(&throttle, limit).await?;
            invalid!(enrollment_key => "That enrolment key is not correct.");
        }
        Some(_) => rate_limit::clear(&throttle).await?,
    }

    Ok(())
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    left.len() == right.len() && left.iter().zip(right).fold(0u8, |acc, (a, b)| acc | (a ^ b)) == 0
}
