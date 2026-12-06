use laravel::inertia;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use super::authorize_template;
use super::templates::cohort_in_organization;
use crate::actions::{audit, learning_plans};
use crate::models::{LearningPlanTemplate, LearningPlanTemplateCohort, User};

#[laravel::input]
#[validate(authenticated)]
pub struct Assignment {
    #[serde(default)]
    #[validate(max_items(1000))]
    pub user_ids: Vec<i64>,
    pub cohort_id: Option<i64>,
}

/// Assigns the template to chosen members, or links a cohort so its current and future members get a plan.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    template: LearningPlanTemplate,
    Valid(form): Valid<Assignment>,
) -> laravel::Result<Redirect> {
    authorize_template(&user, &template).await?;
    if form.user_ids.is_empty() && form.cohort_id.is_none() {
        invalid!(user_ids => "Choose learners or a cohort.");
    }

    let mut created = learning_plans::assign(&template, &form.user_ids, Some(&user)).await?;
    if let Some(cohort_id) = form.cohort_id {
        if !cohort_in_organization(cohort_id, template.organization_id).await? {
            invalid!(cohort_id => "Choose a cohort from this organisation.");
        }
        if !LearningPlanTemplateCohort::query()
            .filter(LearningPlanTemplateCohort::template_id.eq(template.id))
            .filter(LearningPlanTemplateCohort::cohort_id.eq(cohort_id))
            .exists()
            .await?
        {
            create!(LearningPlanTemplateCohort {
                template_id: template.id,
                cohort_id
            })
            .await?;
        }
        created += learning_plans::sync_cohorts(&template).await?;
    }
    audit::log(
        Some(template.organization_id),
        Some(user.id),
        "learning_plan_template.assigned",
        "learning_plan_template",
        template.id,
        json!({ "user_ids": form.user_ids, "cohort_id": form.cohort_id, "created": created }),
    )
    .await?;

    inertia::flash(
        "toast",
        match created {
            0 => "Everyone chosen already has this plan.".to_owned(),
            1 => "Assigned 1 plan.".to_owned(),
            n => format!("Assigned {n} plans."),
        },
    )?;
    Ok(Redirect::back())
}
