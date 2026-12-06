use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::ValidatesRequest;

use super::activity_settings::parse_restrictions;
use super::{authorize_request, section_in};
use crate::http::handlers::authoring::curriculum;
use crate::models::{Course, CourseSection};

#[laravel::input]
pub struct SectionRestrictions {
    #[validate(max_length(20000))]
    pub restrictions: Option<String>,
}

impl ValidatesRequest for SectionRestrictions {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        authorize_request(request).await
    }
}

/// Saves the restrict-access rule for a whole section.
pub async fn update(
    course: Course,
    mut course_section: CourseSection,
    Valid(input): Valid<SectionRestrictions>,
) -> laravel::Result<Redirect> {
    section_in(&course_section, &course)?;

    let restrictions = parse_restrictions(&course, None, input.restrictions.as_deref()).await?;
    update!(course_section { restrictions }).await?;
    inertia::flash("toast", "Section access rules saved.")?;

    Ok(redirect!(curriculum::show, &course))
}
