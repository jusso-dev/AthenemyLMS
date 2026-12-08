use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::{ValidatesRequest, invalid};

use super::courses;
use super::sections::authorize_course;
use crate::actions::authoring::template_resets;
use crate::models::{Course, CourseAuthoringPolicy, CourseTemplate, User};

/// Preview of re-pulling template content into a course created from the library.
pub async fn show(Authenticated(user): Authenticated<User>, course: Course) -> laravel::Result<Page> {
    user.authorize(CourseAuthoringPolicy::manage, &course).await?;
    let template = source_template(&course).await?;
    let preview = template_resets::preview(&course, &template).await?;

    Ok(inertia::render(
        "authoring/Courses/TemplateReset",
        props! { course, preview },
    ))
}

#[laravel::input]
pub struct TemplateReset {
    #[serde(default)]
    pub lessons: Vec<usize>,
    #[serde(default)]
    pub confirmed: bool,
}

impl ValidatesRequest for TemplateReset {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        authorize_course(request).await
    }
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut course: Course,
    Valid(input): Valid<TemplateReset>,
) -> laravel::Result<Redirect> {
    let template = source_template(&course).await?;
    if !input.confirmed {
        invalid!(confirmed => "Confirm that the selected lessons will be overwritten.");
    }
    if input.lessons.is_empty() {
        invalid!(lessons => "Choose at least one lesson to reset.");
    }

    let applied = template_resets::apply(&mut course, &template, &user, &input.lessons).await?;
    inertia::flash(
        "toast",
        format!("Reset {applied} lesson(s) from the template. Enrolments and progress were kept."),
    )?;

    Ok(redirect!(courses::edit, &course))
}

async fn source_template(course: &Course) -> laravel::Result<CourseTemplate> {
    let id = course.source_template_id.as_deref().or_abort(404)?;

    CourseTemplate::find(id.to_owned()).await?.or_abort(404)
}
