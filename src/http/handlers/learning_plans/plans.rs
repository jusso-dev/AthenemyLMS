use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::Serialize;

use super::{authorize_review, can_review};
use crate::actions::learning_plans;
use crate::http::handlers::learning_plans::templates::competency_choices;
use crate::models::{LearningPlan, LearningPlanCompetency, OrganizationMembership, User};

/// The learner's own plans.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let plans = learning_plans::summaries_for(user.id).await?;

    Ok(inertia::render("learning_plans/MyPlans", props! { plans }))
}

#[derive(Serialize, db::FromRow)]
struct CommentRow {
    id: i64,
    author: String,
    body: String,
    created_at: Timestamp,
}

/// A plan, for its learner (read and request review) or a reviewer (rate, change status, comment).
pub async fn show(Authenticated(user): Authenticated<User>, plan: LearningPlan) -> laravel::Result<Page> {
    let reviewer = can_review(&user, &plan).await?;
    if plan.user_id != user.id && !reviewer {
        return Err(laravel::abort(404));
    }

    let learner = User::find_or_fail(plan.user_id).await?;
    let learner = serde_json::json!({ "id": learner.id, "name": learner.name, "email": learner.email });
    let rows = learning_plans::rows(&plan).await?;
    let (proficient, total) = learning_plans::progress(&plan).await?;
    let plan_id = plan.id;
    let comments = db::query!(
        "SELECT c.id, u.name AS author, c.body, c.created_at
         FROM learning_plan_comments c JOIN users u ON u.id = c.author_id
         WHERE c.plan_id = {plan_id}
         ORDER BY c.created_at, c.id"
    )
    .select_as::<CommentRow>()
    .await?;
    let competencies = if reviewer {
        competency_choices(plan.organization_id).await?
    } else {
        Vec::new()
    };

    Ok(inertia::render(
        "learning_plans/Plan",
        props! { plan, learner, rows, proficient, total, comments, reviewer, competencies },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewPlan {
    #[validate(required)]
    pub user_id: i64,
    #[validate(required, max_length(255))]
    pub name: String,
    #[validate(max_length(4000))]
    pub description: Option<String>,
    pub due_at: Option<Timestamp>,
    #[validate(required, min_items(1), max_items(200))]
    pub competency_ids: Vec<i64>,
    pub organization_id: i64,
}

/// A one-off plan for a single learner, started as a draft (Moodle's individual learning plan).
pub async fn store(Authenticated(user): Authenticated<User>, Valid(form): Valid<NewPlan>) -> laravel::Result<Redirect> {
    let organization =
        crate::http::handlers::organizations::managed(&user, Some(form.organization_id), "competencies.manage").await?;
    if OrganizationMembership::find_for(organization.id, form.user_id)
        .await?
        .is_none()
    {
        invalid!(user_id => "Choose a member of this organisation.");
    }
    let allowed: Vec<i64> = competency_choices(organization.id)
        .await?
        .into_iter()
        .map(|choice| choice.id)
        .collect();
    if form.competency_ids.iter().any(|id| !allowed.contains(id)) {
        invalid!(competency_ids => "Choose competencies from this organisation's frameworks.");
    }

    let plan = create!(LearningPlan {
        organization_id: organization.id,
        user_id: form.user_id,
        name: &form.name,
        description: form.description.as_deref(),
        due_at: form.due_at,
        created_by_id: user.id,
    })
    .await?;
    let mut seen = Vec::new();
    for (position, id) in form.competency_ids.iter().enumerate() {
        if seen.contains(id) {
            continue;
        }
        seen.push(*id);
        create!(LearningPlanCompetency {
            plan_id: plan.id,
            competency_id: *id,
            position: position as i32,
        })
        .await?;
    }

    inertia::flash("toast", "Draft plan created.")?;
    Ok(Redirect::to(format!("/dashboard/learning-plans/{}", plan.id)))
}

#[laravel::input]
#[validate(authenticated)]
pub struct PlanCompetencies {
    #[validate(required, min_items(1), max_items(200))]
    pub competency_ids: Vec<i64>,
}

/// Reviewers can adjust the competencies on a plan that isn't complete.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut plan: LearningPlan,
    Valid(form): Valid<PlanCompetencies>,
) -> laravel::Result<Redirect> {
    authorize_review(&user, &plan).await?;
    let allowed: Vec<i64> = competency_choices(plan.organization_id)
        .await?
        .into_iter()
        .map(|choice| choice.id)
        .collect();
    if form.competency_ids.iter().any(|id| !allowed.contains(id)) {
        invalid!(competency_ids => "Choose competencies from this organisation's frameworks.");
    }

    LearningPlanCompetency::query()
        .filter(LearningPlanCompetency::plan_id.eq(plan.id))
        .delete()
        .await?;
    let mut seen = Vec::new();
    for (position, id) in form.competency_ids.iter().enumerate() {
        if seen.contains(id) {
            continue;
        }
        seen.push(*id);
        create!(LearningPlanCompetency {
            plan_id: plan.id,
            competency_id: *id,
            position: position as i32,
        })
        .await?;
    }
    learning_plans::refresh(&mut plan).await?;

    inertia::flash("toast", "Plan competencies saved.")?;
    Ok(Redirect::back())
}
