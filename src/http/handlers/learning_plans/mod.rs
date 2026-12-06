pub mod comments;
pub mod plan_statuses;
pub mod plans;
pub mod review_requests;
pub mod template_assignments;
pub mod templates;

use crate::models::{LearningPlan, LearningPlanTemplate, Organization, OrganizationPolicy, User};

/// Plan reviewers are the organisation's `competencies.manage` holders; the learner only reads.
pub async fn authorize_review(user: &User, plan: &LearningPlan) -> laravel::Result<Organization> {
    let organization = Organization::find_or_fail(plan.organization_id).await?;
    OrganizationPolicy::require(user, &organization, "competencies.manage").await?;

    Ok(organization)
}

pub async fn can_review(user: &User, plan: &LearningPlan) -> laravel::Result<bool> {
    Ok(
        OrganizationPolicy::capable(user, plan.organization_id, "competencies.manage")
            .await?
            .allowed(),
    )
}

pub async fn authorize_template(user: &User, template: &LearningPlanTemplate) -> laravel::Result<Organization> {
    let organization = Organization::find_or_fail(template.organization_id).await?;
    OrganizationPolicy::require(user, &organization, "competencies.manage").await?;

    Ok(organization)
}
