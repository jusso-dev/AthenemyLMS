use serde_json::Value;

use crate::actions::enrollments;
use crate::models::{Cohort, CohortMembership, Course, OrganizationMembership, OrganizationRole, User};

/// Who a required/auto-enrol course targets inside its organisation: every member (no roles and
/// no cohorts), or members holding one of the roles or belonging to one of the cohorts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Target {
    pub roles: Vec<OrganizationRole>,
    pub cohort_ids: Vec<i64>,
}

impl Target {
    pub fn of(course: &Course) -> Self {
        Self {
            roles: serde_json::from_value(course.target_roles.clone()).unwrap_or_default(),
            cohort_ids: ids(&course.target_cohort_ids),
        }
    }

    pub fn is_everyone(&self) -> bool {
        self.roles.is_empty() && self.cohort_ids.is_empty()
    }

    /// Whether a member matches; `cohorts` are the cohort ids the member belongs to.
    pub fn matches(&self, role: OrganizationRole, cohorts: &[i64]) -> bool {
        self.is_everyone()
            || self.roles.contains(&role)
            || self.cohort_ids.iter().any(|cohort| cohorts.contains(cohort))
    }

    pub fn roles_json(&self) -> Value {
        serde_json::to_value(&self.roles).unwrap_or_else(|_| Value::Array(Vec::new()))
    }

    pub fn cohorts_json(&self) -> Value {
        Value::from(self.cohort_ids.clone())
    }
}

/// Keeps only cohorts that belong to the organisation.
pub async fn organization_cohorts(organization_id: i64, cohort_ids: &[i64]) -> laravel::Result<Vec<i64>> {
    if cohort_ids.is_empty() {
        return Ok(Vec::new());
    }

    Cohort::query()
        .filter(Cohort::id.is_in(cohort_ids.to_vec()))
        .filter(
            Cohort::organization_id.eq(organization_id)
                | Cohort::course_id.is_in(
                    Course::query()
                        .filter(Course::organization_id.eq(organization_id))
                        .select_column(Course::id),
                ),
        )
        .pluck(Cohort::id)
        .await
}

/// Enrols every current organisation member the course targets. Returns how many were enrolled.
pub async fn enroll_members(course: &Course) -> laravel::Result<usize> {
    let Some(organization_id) = course.organization_id else {
        return Ok(0);
    };
    let target = Target::of(course);
    let memberships = OrganizationMembership::query()
        .filter(OrganizationMembership::organization_id.eq(organization_id))
        .with(OrganizationMembership::user)
        .get()
        .await?;

    let mut enrolled = 0;
    for membership in memberships {
        let cohorts = member_cohorts(membership.user_id).await?;
        if !target.matches(membership.role, &cohorts) {
            continue;
        }
        let user: &User = &membership.user;
        enrollments::enroll(user, course, "organization").await?;
        enrolled += 1;
    }

    Ok(enrolled)
}

/// Whether a joining member should be auto-enrolled into the course.
pub async fn applies_to(course: &Course, role: OrganizationRole, user_id: i64) -> laravel::Result<bool> {
    let target = Target::of(course);
    if target.is_everyone() || target.roles.contains(&role) {
        return Ok(true);
    }

    Ok(target.matches(role, &member_cohorts(user_id).await?))
}

async fn member_cohorts(user_id: i64) -> laravel::Result<Vec<i64>> {
    CohortMembership::query()
        .filter(CohortMembership::user_id.eq(user_id))
        .pluck(CohortMembership::cohort_id)
        .await
}

fn ids(value: &Value) -> Vec<i64> {
    value
        .as_array()
        .map(|items| items.iter().filter_map(Value::as_i64).collect())
        .unwrap_or_default()
}
