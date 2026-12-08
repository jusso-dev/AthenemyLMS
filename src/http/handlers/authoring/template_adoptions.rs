use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::ValidatesRequest;

use super::courses;
use crate::actions::authoring::targeting::{self, Target};
use crate::actions::authoring::{self, templates};
use crate::models::{CourseAuthoringPolicy, CourseTemplate, Organization, OrganizationRole, User};

#[laravel::input]
pub struct AdoptTemplate {
    #[validate(exists(Organization::id))]
    pub organization_id: Option<i64>,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub auto_enroll_members: bool,
    #[serde(default)]
    pub auto_enroll_future_members: bool,
    #[serde(default)]
    pub target_roles: Vec<OrganizationRole>,
    #[serde(default)]
    pub target_cohort_ids: Vec<i64>,
    #[validate(min_value(1), max_value(365))]
    pub due_days: Option<i32>,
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
    let cohort_ids = match input.organization_id {
        Some(organization_id) => targeting::organization_cohorts(organization_id, &input.target_cohort_ids).await?,
        None => Vec::new(),
    };

    let course = templates::adopt(
        &course_template,
        &user,
        templates::Adoption {
            organization_id: input.organization_id,
            required: input.required,
            auto_enroll_members: input.auto_enroll_members,
            auto_enroll_future_members: input.auto_enroll_future_members,
            target: Target {
                roles: input.target_roles.clone(),
                cohort_ids,
            },
            due_days: input.due_days,
        },
    )
    .await?;
    let enrolled = crate::models::Enrollment::query()
        .filter(crate::models::Enrollment::course_id.eq(course.id))
        .count()
        .await?;
    inertia::flash(
        "toast",
        if enrolled > 0 {
            format!(
                "Template copied into a new draft course and {enrolled} member(s) enrolled. Customise placeholders before publishing."
            )
        } else {
            "Template copied into a new draft course. Customise placeholders before publishing.".to_owned()
        },
    )?;

    Ok(redirect!(courses::edit, &course))
}
