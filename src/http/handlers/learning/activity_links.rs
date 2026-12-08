use laravel::inertia::{self, HttpResponse};
use laravel::prelude::*;
use serde::Deserialize;

use crate::actions::activities::outline as activities;
use crate::models::{Course, CoursePolicy, Enrollment, UrlActivity, User};

#[derive(Deserialize)]
pub struct LinkParams {
    pub link: i64,
}

/// Opens an external link activity: checks restrict access, records the view, then leaves the app.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Params(params): Params<LinkParams>,
) -> laravel::Result<HttpResponse> {
    let link = UrlActivity::query()
        .filter(UrlActivity::id.eq(params.link) & UrlActivity::course_id.eq(course.id))
        .first()
        .await?
        .or_abort(404)?;
    let learner = Enrollment::has_access(user.id, course.id).await?;
    laravel::abort_unless(learner || user.can(CoursePolicy::manage, &course).await?, 404)?;

    let gate = activities::authorize(&user, &course, "url", Some(link.id)).await?;
    laravel::abort_unless(gate.module.is_some(), 404)?;
    activities::visited(&user, &course, &gate).await?;

    inertia::location(link.url.as_str())
}
