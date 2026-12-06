use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::{ValidatesRequest, invalid};
use serde_json::json;

use super::courses;
use super::sections::authorize_course;
use crate::actions::audit;
use crate::actions::authoring::targeting::{self, Target};
use crate::models::{Course, OrganizationRole, User};

/// Required-course assignment for an organisation course: who it targets, whether current and
/// future members are auto-enrolled, and the relative due date applied at enrolment.
#[laravel::input]
pub struct CourseAssignment {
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

impl ValidatesRequest for CourseAssignment {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        authorize_course(request).await
    }
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut course: Course,
    Valid(input): Valid<CourseAssignment>,
) -> laravel::Result<Redirect> {
    let Some(organization_id) = course.organization_id else {
        invalid!(required => "Only organisation courses can be assigned to members.");
    };
    let target = Target {
        roles: input.target_roles.clone(),
        cohort_ids: targeting::organization_cohorts(organization_id, &input.target_cohort_ids).await?,
    };

    update!(course {
        required_for_members: input.required,
        auto_enroll_members: input.auto_enroll_members,
        auto_enroll_future_members: input.auto_enroll_future_members,
        required_due_days: input.due_days,
        target_roles: target.roles_json(),
        target_cohort_ids: target.cohorts_json(),
    })
    .await?;

    let enrolled = if input.auto_enroll_members || input.required {
        targeting::enroll_members(&course).await?
    } else {
        0
    };
    audit::log(
        Some(organization_id),
        Some(user.id),
        "course.assignment.updated",
        "course",
        course.id,
        json!({
            "required": input.required,
            "roles": target.roles_json(),
            "cohorts": target.cohorts_json(),
            "due_days": input.due_days,
            "enrolled": enrolled,
        }),
    )
    .await?;
    inertia::flash("toast", "Assignment saved.")?;

    Ok(redirect!(courses::edit, &course))
}
