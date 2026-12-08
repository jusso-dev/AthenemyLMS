use laravel::inertia;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::ValidatesRequest;

use super::{authorize_request, completion_report};
use crate::actions::{audit, learning};
use crate::models::{Course, CourseCompletionMark, Enrollment, User};

#[laravel::input]
pub struct TeacherMark {
    #[validate(required)]
    pub user_id: i64,
}

impl ValidatesRequest for TeacherMark {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        authorize_request(request).await
    }
}

/// Course staff mark a learner as having completed the course ("completion by role").
pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Valid(input): Valid<TeacherMark>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(Enrollment::has_access(input.user_id, course.id).await?, 404)?;
    let learner = User::find_or_fail(input.user_id).await?;

    CourseCompletionMark::first_or_create(
        CourseCompletionMark::course_id.eq(course.id)
            & CourseCompletionMark::user_id.eq(learner.id)
            & CourseCompletionMark::kind.eq("teacher"),
        create!(CourseCompletionMark {
            course_id: course.id,
            user_id: learner.id,
            kind: "teacher",
            marked_by_id: Some(user.id),
        }),
    )
    .await?;
    learning::evaluate_completion(&learner, &course).await?;
    audit::log(
        course.organization_id,
        Some(user.id),
        "course.completion_marked",
        "user",
        learner.id,
        serde_json::json!({ "course_id": course.id }),
    )
    .await?;
    inertia::flash("toast", format!("{} marked complete.", learner.name))?;

    Ok(redirect!(completion_report::index, &course))
}
