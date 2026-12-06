use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::json;

use super::authorize_template;
use crate::actions::{audit, learning_plans};
use crate::http::handlers::organizations::{OrganizationScope, managed};
use crate::models::{
    Cohort, Competency, CompetencyFramework, Course, LearningPlanTemplate, LearningPlanTemplateCohort,
    LearningPlanTemplateCompetency, User,
};

#[laravel::input]
#[validate(authenticated)]
pub struct TemplateForm {
    #[validate(required, max_length(255))]
    pub name: String,
    #[validate(max_length(4000))]
    pub description: Option<String>,
    pub due_at: Option<Timestamp>,
    #[validate(required, min_items(1), max_items(200))]
    pub competency_ids: Vec<i64>,
}

#[derive(Serialize, db::FromRow)]
struct TemplateRow {
    id: i64,
    name: String,
    description: Option<String>,
    due_at: Option<Timestamp>,
    competencies: i64,
    plans: i64,
    complete: i64,
}

#[derive(Serialize, db::FromRow)]
pub struct Choice {
    pub id: i64,
    pub label: String,
}

pub async fn competency_choices(organization_id: i64) -> laravel::Result<Vec<Choice>> {
    db::query!(
        "SELECT c.id, f.name || ' — ' || c.id_number || ' ' || c.short_name AS label
         FROM competencies c JOIN competency_frameworks f ON f.id = c.framework_id
         WHERE f.organization_id = {organization_id}
         ORDER BY f.name, c.position, c.id LIMIT 1000"
    )
    .select_as::<Choice>()
    .await
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(scope): Query<OrganizationScope>,
) -> laravel::Result<Page> {
    let organization = managed(&user, scope.organization, "competencies.manage").await?;
    let organization_id = organization.id;
    let templates = db::query!(
        "SELECT t.id, t.name, t.description, t.due_at,
                (SELECT COUNT(*) FROM learning_plan_template_competencies tc WHERE tc.template_id = t.id) AS competencies,
                (SELECT COUNT(*) FROM learning_plans p WHERE p.template_id = t.id) AS plans,
                (SELECT COUNT(*) FROM learning_plans p WHERE p.template_id = t.id AND p.status = 'complete') AS complete
         FROM learning_plan_templates t
         WHERE t.organization_id = {organization_id}
         ORDER BY t.name, t.id"
    )
    .select_as::<TemplateRow>()
    .await?;
    let competencies = competency_choices(organization.id).await?;
    let reviews = review_queue(organization.id).await?;

    Ok(inertia::render(
        "learning_plans/Templates",
        props! { organization, templates, competencies, reviews },
    ))
}

#[derive(Serialize, db::FromRow)]
struct ReviewRow {
    id: i64,
    name: String,
    status: String,
    learner: String,
    review_requested_at: Option<Timestamp>,
    due_at: Option<Timestamp>,
}

/// Plans waiting on a reviewer, oldest request first.
async fn review_queue(organization_id: i64) -> laravel::Result<Vec<ReviewRow>> {
    db::query!(
        "SELECT p.id, p.name, p.status, u.name AS learner, p.review_requested_at, p.due_at
         FROM learning_plans p JOIN users u ON u.id = p.user_id
         WHERE p.organization_id = {organization_id} AND p.status IN ('in_review', 'draft')
         ORDER BY p.status = 'in_review' DESC, p.review_requested_at NULLS LAST, p.id
         LIMIT 200"
    )
    .select_as::<ReviewRow>()
    .await
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Query(scope): Query<OrganizationScope>,
    Valid(form): Valid<TemplateForm>,
) -> laravel::Result<Redirect> {
    let organization = managed(&user, scope.organization, "competencies.manage").await?;
    check_competencies(organization.id, &form.competency_ids).await?;

    let template = create!(LearningPlanTemplate {
        organization_id: organization.id,
        name: &form.name,
        description: form.description.as_deref(),
        due_at: form.due_at,
        created_by_id: user.id,
    })
    .await?;
    replace_competencies(template.id, &form.competency_ids).await?;
    audit::log(
        Some(organization.id),
        Some(user.id),
        "learning_plan_template.created",
        "learning_plan_template",
        template.id,
        json!({ "name": template.name }),
    )
    .await?;

    inertia::flash("toast", "Plan template created. Assign it to learners or cohorts next.")?;
    Ok(Redirect::to(format!(
        "/dashboard/learning-plans/templates/{}",
        template.id
    )))
}

#[derive(Serialize, db::FromRow)]
struct PlanRow {
    id: i64,
    user_id: i64,
    learner: String,
    email: String,
    status: String,
    due_at: Option<Timestamp>,
    proficient: i64,
}

pub async fn show(Authenticated(user): Authenticated<User>, template: LearningPlanTemplate) -> laravel::Result<Page> {
    let organization = authorize_template(&user, &template).await?;
    let template_id = template.id;
    let selected = learning_plans::template_competencies(template.id).await?;
    let competencies = competency_choices(organization.id).await?;
    let plans = db::query!(
        "SELECT p.id, p.user_id, u.name AS learner, u.email, p.status, p.due_at,
                (SELECT COUNT(*) FROM learning_plan_competencies pc
                   JOIN user_competencies uc ON uc.competency_id = pc.competency_id AND uc.user_id = p.user_id AND uc.proficient
                 WHERE pc.plan_id = p.id) AS proficient
         FROM learning_plans p JOIN users u ON u.id = p.user_id
         WHERE p.template_id = {template_id}
         ORDER BY u.name, p.id"
    )
    .select_as::<PlanRow>()
    .await?;
    let organization_id = organization.id;
    let members = db::query!(
        "SELECT u.id, u.name || ' (' || u.email || ')' AS label FROM organization_memberships m
         JOIN users u ON u.id = m.user_id
         WHERE m.organization_id = {organization_id}
         ORDER BY u.name, u.id LIMIT 1000"
    )
    .select_as::<Choice>()
    .await?;
    let cohorts = db::query!(
        "SELECT ch.id, c.title || ' — ' || ch.name AS label FROM cohorts ch JOIN courses c ON c.id = ch.course_id
         WHERE COALESCE(ch.organization_id, c.organization_id) = {organization_id}
         ORDER BY c.title, ch.name, ch.id"
    )
    .select_as::<Choice>()
    .await?;
    let linked_cohorts: Vec<i64> = LearningPlanTemplateCohort::query()
        .filter(LearningPlanTemplateCohort::template_id.eq(template.id))
        .pluck(LearningPlanTemplateCohort::cohort_id)
        .await?;

    Ok(inertia::render(
        "learning_plans/Template",
        props! { organization, template, selected, competencies, plans, members, cohorts, linked_cohorts },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut template: LearningPlanTemplate,
    Valid(form): Valid<TemplateForm>,
) -> laravel::Result<Redirect> {
    authorize_template(&user, &template).await?;
    check_competencies(template.organization_id, &form.competency_ids).await?;

    update!(template {
        name: &form.name,
        description: form.description.as_deref(),
        due_at: form.due_at,
    })
    .await?;
    replace_competencies(template.id, &form.competency_ids).await?;

    inertia::flash("toast", "Template saved. Existing plans keep their competencies.")?;
    Ok(Redirect::back())
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    template: LearningPlanTemplate,
) -> laravel::Result<Redirect> {
    authorize_template(&user, &template).await?;
    template.delete().await?;

    inertia::flash("toast", "Template deleted. Plans created from it remain.")?;
    Ok(Redirect::to("/dashboard/learning-plans/templates"))
}

async fn check_competencies(organization_id: i64, ids: &[i64]) -> laravel::Result<()> {
    let framework_ids: Vec<i64> = CompetencyFramework::query()
        .filter(CompetencyFramework::organization_id.eq(organization_id))
        .pluck(CompetencyFramework::id)
        .await?;
    let found = Competency::query()
        .filter(Competency::id.is_in(ids.to_vec()) & Competency::framework_id.is_in(framework_ids))
        .count()
        .await?;
    let mut unique = ids.to_vec();
    unique.sort_unstable();
    unique.dedup();
    if found != unique.len() as u64 {
        invalid!(competency_ids => "Choose competencies from this organisation's frameworks.");
    }

    Ok(())
}

async fn replace_competencies(template_id: i64, ids: &[i64]) -> laravel::Result<()> {
    LearningPlanTemplateCompetency::query()
        .filter(LearningPlanTemplateCompetency::template_id.eq(template_id))
        .delete()
        .await?;
    let mut seen = Vec::new();
    for (position, competency_id) in ids.iter().enumerate() {
        if seen.contains(competency_id) {
            continue;
        }
        seen.push(*competency_id);
        create!(LearningPlanTemplateCompetency {
            template_id,
            competency_id: *competency_id,
            position: position as i32,
        })
        .await?;
    }

    Ok(())
}

pub async fn cohort_in_organization(cohort_id: i64, organization_id: i64) -> laravel::Result<bool> {
    let Some(cohort) = Cohort::find(cohort_id).await? else {
        return Ok(false);
    };
    if cohort.organization_id == Some(organization_id) {
        return Ok(true);
    }

    Ok(Course::find(cohort.course_id)
        .await?
        .is_some_and(|course| course.organization_id == Some(organization_id)))
}
