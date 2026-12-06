use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::ValidatesRequest;

use super::courses;
use crate::actions::authoring::{self, templates};
use crate::models::{CourseAuthoringPolicy, CourseTemplate, Organization, User};

#[laravel::input]
pub struct AdoptTemplate {
    #[validate(exists(Organization::id))]
    pub organization_id: Option<i64>,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub auto_enroll_future_members: bool,
}

impl ValidatesRequest for AdoptTemplate {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        let Some(user) = request.user::<User>().await? else {
            return Ok(false);
        };

        user.can(CourseAuthoringPolicy::create, ()).await
    }
}

/// "Use template": creates an editable draft course from a library template.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    course_template: CourseTemplate,
    Valid(input): Valid<AdoptTemplate>,
) -> laravel::Result<Redirect> {
    authoring::ensure_can_author_for(&user, input.organization_id).await?;

    let course = templates::adopt(
        &course_template,
        &user,
        templates::Adoption {
            organization_id: input.organization_id,
            required: input.required,
            auto_enroll_future_members: input.auto_enroll_future_members,
        },
    )
    .await?;
    inertia::flash(
        "toast",
        "Template copied into a new draft course. Customise placeholders before publishing.",
    )?;

    Ok(redirect!(courses::edit, &course))
}
