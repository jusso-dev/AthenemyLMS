pub mod course_competencies;
pub mod exports;
pub mod framework_competencies;
pub mod frameworks;
pub mod imports;
pub mod ratings;

use crate::models::{Competency, CompetencyFramework, Organization, OrganizationPolicy, User};

/// Frameworks belong to one organisation; managing them needs `competencies.manage` there.
pub async fn authorize_framework(user: &User, framework: &CompetencyFramework) -> laravel::Result<Organization> {
    let organization = Organization::find_or_fail(framework.organization_id).await?;
    OrganizationPolicy::require(user, &organization, "competencies.manage").await?;

    Ok(organization)
}

pub fn competency_in(competency: &Competency, framework: &CompetencyFramework) -> laravel::Result<()> {
    if competency.framework_id == framework.id {
        Ok(())
    } else {
        Err(laravel::abort(404))
    }
}
