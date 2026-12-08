use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::ValidatesRequest;

use super::{curriculum, ensure_section_in};
use crate::actions::authoring::curriculum::next_section_position;
use crate::actions::authoring::media;
use crate::models::{Course, CourseAuthoringPolicy, CourseSection, User};

#[laravel::input]
pub struct SectionDetails {
    #[validate(required, min_length(2), max_length(255))]
    pub title: String,
    #[validate(max_length(5000))]
    pub summary: Option<String>,
    #[serde(default)]
    pub visible: bool,
}

impl ValidatesRequest for SectionDetails {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        authorize_course(request).await
    }
}

pub async fn store(course: Course, Valid(input): Valid<SectionDetails>) -> laravel::Result<Redirect> {
    let position = next_section_position(course.id).await?;

    create!(CourseSection {
        course_id: course.id,
        title: input.title.trim(),
        summary: input.summary,
        visible: input.visible,
        position,
    })
    .await?;
    inertia::flash("toast", "Section added.")?;

    Ok(redirect!(curriculum::show, &course))
}

pub async fn update(
    course: Course,
    mut section: CourseSection,
    Valid(input): Valid<SectionDetails>,
) -> laravel::Result<Redirect> {
    ensure_section_in(&course, &section)?;

    update!(section {
        title: input.title.trim(),
        summary: input.summary,
        visible: input.visible,
    })
    .await?;
    inertia::flash("toast", "Section updated.")?;

    Ok(redirect!(curriculum::show, &course))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    course: Course,
    section: CourseSection,
) -> laravel::Result<Redirect> {
    user.authorize(CourseAuthoringPolicy::manage, &course).await?;
    ensure_section_in(&course, &section)?;

    let stored = media::keys_for_sections(vec![section.id]).await?;
    section.delete().await?;
    media::delete_all(&stored).await?;
    inertia::flash("toast", "Section and its lessons deleted.")?;

    Ok(redirect!(curriculum::show, &course))
}

pub(super) async fn authorize_course(request: &Request) -> laravel::Result<bool> {
    let Some(user) = request.user::<User>().await? else {
        return Ok(false);
    };
    let course: Course = request.model("course").await?;
    user.authorize(CourseAuthoringPolicy::manage, &course).await?;

    Ok(true)
}
