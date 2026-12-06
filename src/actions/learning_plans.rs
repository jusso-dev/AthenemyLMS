use laravel::db;
use laravel::model::{create, update};
use serde::Serialize;
use serde_json::json;

use crate::actions::events::{self, NewEvent};
use crate::models::{
    CohortMembership, Competency, LearningPlan, LearningPlanCompetency, LearningPlanTemplate,
    LearningPlanTemplateCohort, LearningPlanTemplateCompetency, NotificationDelivery, OrganizationMembership,
    PlanStatus, User, UserCompetency,
};

/// Creates (or keeps) the template's plan for each user, copying its competencies; returns how many were new.
pub async fn assign(template: &LearningPlanTemplate, user_ids: &[i64], actor: Option<&User>) -> laravel::Result<usize> {
    let competency_ids = template_competencies(template.id).await?;
    let members: Vec<i64> = OrganizationMembership::query()
        .filter(OrganizationMembership::organization_id.eq(template.organization_id))
        .filter(OrganizationMembership::user_id.is_in(user_ids.to_vec()))
        .pluck(OrganizationMembership::user_id)
        .await?;

    let mut created = 0;
    for user_id in members {
        let (template_id, organization_id, now) = (template.id, template.organization_id, laravel::now().timestamp());
        let (name, description, due_at, actor_id) = (
            template.name.as_str(),
            template.description.as_deref(),
            template.due_at,
            actor.map(|actor| actor.id),
        );
        let inserted = db::query!(
            "INSERT INTO learning_plans
                (organization_id, user_id, template_id, name, description, status, due_at, created_by_id, created_at, updated_at)
             VALUES ({organization_id}, {user_id}, {template_id}, {name}, {description}, 'active', {due_at}, {actor_id}, {now}, {now})
             ON CONFLICT (template_id, user_id) DO NOTHING
             RETURNING id"
        )
        .insert_returning_id()
        .await?;
        let Some(plan_id) = inserted else {
            continue;
        };
        for (position, competency_id) in competency_ids.iter().enumerate() {
            create!(LearningPlanCompetency {
                plan_id,
                competency_id: *competency_id,
                position: position as i32,
            })
            .await?;
        }
        notify_assigned(plan_id, user_id, organization_id, name).await?;
        refresh(&mut LearningPlan::find_or_fail(plan_id).await?).await?;
        created += 1;
    }

    Ok(created)
}

/// Assigns the template to everyone in its linked cohorts, including people who joined since.
pub async fn sync_cohorts(template: &LearningPlanTemplate) -> laravel::Result<usize> {
    let cohort_ids: Vec<i64> = LearningPlanTemplateCohort::query()
        .filter(LearningPlanTemplateCohort::template_id.eq(template.id))
        .pluck(LearningPlanTemplateCohort::cohort_id)
        .await?;
    if cohort_ids.is_empty() {
        return Ok(0);
    }
    let user_ids: Vec<i64> = CohortMembership::query()
        .filter(CohortMembership::cohort_id.is_in(cohort_ids))
        .pluck(CohortMembership::user_id)
        .await?;

    assign(template, &user_ids, None).await
}

/// Picks up cohort-linked templates for a learner who joined a cohort after the plan was assigned.
pub async fn sync_user_cohorts(user_id: i64) -> laravel::Result<()> {
    let cohort_ids: Vec<i64> = CohortMembership::query()
        .filter(CohortMembership::user_id.eq(user_id))
        .pluck(CohortMembership::cohort_id)
        .await?;
    if cohort_ids.is_empty() {
        return Ok(());
    }
    let template_ids: Vec<i64> = LearningPlanTemplateCohort::query()
        .filter(LearningPlanTemplateCohort::cohort_id.is_in(cohort_ids))
        .pluck(LearningPlanTemplateCohort::template_id)
        .await?;
    for template in LearningPlanTemplate::query()
        .filter(LearningPlanTemplate::id.is_in(template_ids))
        .get()
        .await?
    {
        assign(&template, &[user_id], None).await?;
    }

    Ok(())
}

pub async fn template_competencies(template_id: i64) -> laravel::Result<Vec<i64>> {
    LearningPlanTemplateCompetency::query()
        .filter(LearningPlanTemplateCompetency::template_id.eq(template_id))
        .order_by(LearningPlanTemplateCompetency::position)
        .order_by(LearningPlanTemplateCompetency::id)
        .pluck(LearningPlanTemplateCompetency::competency_id)
        .await
}

pub async fn plan_competencies(plan_id: i64) -> laravel::Result<Vec<i64>> {
    LearningPlanCompetency::query()
        .filter(LearningPlanCompetency::plan_id.eq(plan_id))
        .order_by(LearningPlanCompetency::position)
        .order_by(LearningPlanCompetency::id)
        .pluck(LearningPlanCompetency::competency_id)
        .await
}

/// Proficient and total competencies on a plan.
pub async fn progress(plan: &LearningPlan) -> laravel::Result<(u64, u64)> {
    let ids = plan_competencies(plan.id).await?;
    let total = ids.len() as u64;
    let proficient = UserCompetency::query()
        .filter(UserCompetency::user_id.eq(plan.user_id) & UserCompetency::competency_id.is_in(ids))
        .filter(UserCompetency::proficient.eq(true))
        .count()
        .await?;

    Ok((proficient, total))
}

/// Completes an active plan once every competency on it is proficient.
pub async fn refresh(plan: &mut LearningPlan) -> laravel::Result<()> {
    if plan.status != PlanStatus::Active {
        return Ok(());
    }
    let (proficient, total) = progress(plan).await?;
    if total == 0 || proficient < total {
        return Ok(());
    }

    complete(plan).await
}

pub async fn refresh_for_user(user_id: i64) -> laravel::Result<()> {
    let plans = LearningPlan::query()
        .filter(LearningPlan::user_id.eq(user_id) & LearningPlan::status.eq(PlanStatus::Active))
        .get()
        .await?;
    for mut plan in plans {
        refresh(&mut plan).await?;
    }

    Ok(())
}

pub async fn complete(plan: &mut LearningPlan) -> laravel::Result<()> {
    update!(plan {
        status: PlanStatus::Complete,
        completed_at: laravel::now(),
    })
    .await?;
    let (proficient, total) = progress(plan).await?;
    let user = User::find_or_fail(plan.user_id).await?;

    events::record(NewEvent {
        kind: "learning_plan.completed",
        organization_id: Some(plan.organization_id),
        user_id: Some(plan.user_id),
        course_id: None,
        payload: json!({
            "plan": { "id": plan.id, "name": plan.name, "template_id": plan.template_id },
            "competencies": { "proficient": proficient, "total": total },
            "user": { "id": user.id, "name": user.name, "email": user.email },
        }),
        idempotency_key: Some(format!(
            "learning_plan.completed:{}:{}",
            plan.id,
            plan.completed_at.map(|at| at.as_second()).unwrap_or_default()
        )),
    })
    .await
}

/// Applies a manager's status change, keeping the timestamps that go with each status.
pub async fn transition(plan: &mut LearningPlan, next: PlanStatus, actor: &User) -> laravel::Result<bool> {
    if !plan.status.can_become(next) {
        return Ok(false);
    }

    match next {
        PlanStatus::Complete => complete(plan).await?,
        PlanStatus::Active => {
            update!(plan {
                status: next,
                completed_at: None,
                review_requested_at: None,
                reviewer_id: actor.id,
            })
            .await?;
            refresh(plan).await?;
        }
        PlanStatus::Draft | PlanStatus::InReview => {
            update!(plan {
                status: next,
                completed_at: None,
                review_requested_at: (next == PlanStatus::InReview).then(laravel::now),
            })
            .await?;
        }
    }

    Ok(true)
}

/// A learner asks for their draft plan to be reviewed (Moodle's "request review").
pub async fn request_review(plan: &mut LearningPlan) -> laravel::Result<bool> {
    if plan.status != PlanStatus::Draft {
        return Ok(false);
    }
    update!(plan {
        status: PlanStatus::InReview,
        review_requested_at: laravel::now(),
    })
    .await?;

    Ok(true)
}

async fn notify_assigned(plan_id: i64, user_id: i64, organization_id: i64, name: &str) -> laravel::Result<()> {
    create!(NotificationDelivery {
        organization_id,
        user_id,
        channel: "in_app",
        recipient: format!("user:{user_id}"),
        template: "learning_plan_assigned",
        subject: format!("You have a new learning plan: {name}"),
        status: "sent",
        metadata: json!({ "url": format!("/dashboard/learning-plans/{plan_id}"), "event_type": "learning_plan.assigned" }),
        idempotency_key: format!("learning_plan.assigned:{plan_id}:in_app"),
        sent_at: laravel::now(),
    })
    .await?;

    Ok(())
}

/// One row of a plan's progress view: the competency, the learner's rating, and courses that teach it.
#[derive(Serialize)]
pub struct PlanCompetencyRow {
    pub id: i64,
    pub short_name: String,
    pub id_number: String,
    pub description: Option<String>,
    pub framework: String,
    pub rating: Option<i32>,
    pub rating_label: Option<String>,
    pub proficient: bool,
    pub levels: Vec<crate::models::ScaleLevel>,
    pub courses: Vec<LinkedCourse>,
    pub evidence: Vec<EvidenceRow>,
}

#[derive(Serialize, db::FromRow)]
pub struct LinkedCourse {
    pub id: i64,
    pub title: String,
    pub slug: String,
    pub enrolled: bool,
    pub completed: bool,
}

#[derive(Serialize, db::FromRow)]
pub struct EvidenceRow {
    pub id: i64,
    pub kind: String,
    pub rating: Option<i32>,
    pub note: Option<String>,
    pub actor: Option<String>,
    pub created_at: laravel::time::Timestamp,
}

pub async fn rows(plan: &LearningPlan) -> laravel::Result<Vec<PlanCompetencyRow>> {
    let ids = plan_competencies(plan.id).await?;
    let competencies = Competency::query()
        .filter(Competency::id.is_in(ids.clone()))
        .get()
        .await?;
    let user_id = plan.user_id;
    let mut rows = Vec::with_capacity(ids.len());

    for id in ids {
        let Some(competency) = competencies.iter().find(|competency| competency.id == id) else {
            continue;
        };
        let framework = crate::models::CompetencyFramework::find_or_fail(competency.framework_id).await?;
        let scale = crate::actions::competencies::scale_for(competency).await?;
        let rating = UserCompetency::query()
            .filter(UserCompetency::user_id.eq(user_id) & UserCompetency::competency_id.eq(id))
            .first()
            .await?;
        let courses = db::query!(
            "SELECT c.id, c.title, c.slug,
                    EXISTS (SELECT 1 FROM enrollments e WHERE e.course_id = c.id AND e.user_id = {user_id}
                            AND e.status IN ('active', 'completed')) AS enrolled,
                    EXISTS (SELECT 1 FROM enrollments e WHERE e.course_id = c.id AND e.user_id = {user_id}
                            AND e.completed_at IS NOT NULL) AS completed
             FROM course_competencies cc JOIN courses c ON c.id = cc.course_id
             WHERE cc.competency_id = {id} AND c.status = 'published'
             ORDER BY c.title, c.id"
        )
        .select_as::<LinkedCourse>()
        .await?;
        let evidence = db::query!(
            "SELECT e.id, e.kind, e.rating, e.note, u.name AS actor, e.created_at
             FROM competency_evidence e LEFT JOIN users u ON u.id = e.actor_id
             WHERE e.user_id = {user_id} AND e.competency_id = {id}
             ORDER BY e.created_at DESC, e.id DESC
             LIMIT 10"
        )
        .select_as::<EvidenceRow>()
        .await?;

        rows.push(PlanCompetencyRow {
            id,
            short_name: competency.short_name.clone(),
            id_number: competency.id_number.clone(),
            description: competency.description.clone(),
            framework: framework.name,
            rating: rating.as_ref().and_then(|rating| rating.rating),
            rating_label: rating
                .as_ref()
                .and_then(|rating| rating.rating)
                .and_then(|value| scale.level(value))
                .map(|level| level.name),
            proficient: rating.is_some_and(|rating| rating.proficient),
            levels: scale.scale_levels(),
            courses,
            evidence,
        });
    }

    Ok(rows)
}

/// A learner's plans with progress, for the dashboard and plan list.
#[derive(Serialize)]
pub struct PlanSummary {
    pub id: i64,
    pub name: String,
    pub status: PlanStatus,
    pub due_at: Option<laravel::time::Timestamp>,
    pub proficient: u64,
    pub total: u64,
}

pub async fn summaries_for(user_id: i64) -> laravel::Result<Vec<PlanSummary>> {
    let plans = LearningPlan::query()
        .filter(LearningPlan::user_id.eq(user_id))
        .order_by(LearningPlan::created_at.desc())
        .order_by(LearningPlan::id.desc())
        .get()
        .await?;
    let mut summaries = Vec::with_capacity(plans.len());
    for plan in plans {
        let (proficient, total) = progress(&plan).await?;
        summaries.push(PlanSummary {
            id: plan.id,
            name: plan.name,
            status: plan.status,
            due_at: plan.due_at,
            proficient,
            total,
        });
    }

    Ok(summaries)
}
