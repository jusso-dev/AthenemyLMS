use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Deserialize;

use crate::actions::activities::outline::{self as activities, Viewer};
use crate::http::handlers::learning::outline;
use crate::models::{Course, CoursePolicy, Enrollment, PageActivity, User};
use crate::support::lesson_content;

#[derive(Deserialize)]
pub struct PageParams {
    pub page: i64,
}

/// A rich-text page activity. Restrict access is checked on the server before any content is sent.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Params(params): Params<PageParams>,
) -> laravel::Result<Page> {
    let page = PageActivity::query()
        .filter(PageActivity::id.eq(params.page) & PageActivity::course_id.eq(course.id))
        .first()
        .await?
        .or_abort(404)?;
    let learner = Enrollment::has_access(user.id, course.id).await?;
    laravel::abort_unless(learner || user.can(CoursePolicy::manage, &course).await?, 404)?;

    let gate = activities::authorize(&user, &course, "page", Some(page.id)).await?;
    laravel::abort_unless(gate.module.is_some(), 404)?;
    activities::visited(&user, &course, &gate).await?;

    let viewer = if learner { Viewer::Learner(&user) } else { Viewer::Staff };
    let sections = outline::for_viewer(&course, viewer).await?;
    let html =
        crate::actions::collaboration::glossary::link_course_html(&course, lesson_content::render_markdown(&page.body))
            .await?;
    let module_id = gate.module.as_ref().map(|module| module.id);
    let activity = outline::activities(&sections)
        .find(|activity| Some(activity.id) == module_id)
        .cloned();

    Ok(inertia::render(
        "learning/Page",
        props! {
            course => serde_json::json!({ "id": course.id, "title": course.title, "slug": course.slug }),
            page => serde_json::json!({
                "id": page.id,
                "title": page.title,
                "intro": page.intro,
                "html": html,
            }),
            activity,
            sections,
            learner,
        },
    ))
}
