//! Teacher tools for a workshop: criteria, phases, allocation, examples and grade overrides.

use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Deserialize;
use serde_json::{Value, json};

use super::activities::managed;
use super::toast;
use crate::actions::collaboration::{self, teacher_url, workshop};
use crate::models::{CollaborativeActivity, Course, User, WorkshopAssessment, WorkshopCriterion, WorkshopSubmission};

/// Everything the setup page shows: criteria, submissions with their allocations and grades.
pub async fn overview(
    course: &Course,
    activity: &CollaborativeActivity,
    criteria: Vec<WorkshopCriterion>,
) -> laravel::Result<Value> {
    let submissions = workshop::real_submissions(activity.id).await?;
    let examples = workshop::examples(activity.id).await?;
    let assessments = workshop::assessments_for(&submissions).await?;
    let learners = collaboration::learners(course.id).await?;
    let names: std::collections::HashMap<i64, String> =
        learners.iter().map(|user| (user.id, user.name.clone())).collect();

    let rows: Vec<Value> = submissions
        .iter()
        .map(|submission| {
            let given: Vec<Value> = assessments
                .iter()
                .filter(|assessment| assessment.submission_id == submission.id)
                .map(|assessment| {
                    json!({
                        "id": assessment.id,
                        "reviewer": names.get(&assessment.reviewer_id),
                        "reviewer_id": assessment.reviewer_id,
                        "grade": assessment.grade,
                        "grading_grade": assessment.grading_grade,
                        "grading_grade_override": assessment.grading_grade_override,
                        "assessed": assessment.assessed_at.is_some(),
                        "weight": assessment.weight,
                    })
                })
                .collect();
            json!({
                "id": submission.id,
                "title": submission.title,
                "author": names.get(&submission.author_id),
                "author_id": submission.author_id,
                "grade": submission.grade,
                "grade_override": submission.grade_override,
                "feedback": submission.feedback,
                "assessments": given,
            })
        })
        .collect();

    Ok(json!({
        "criteria": criteria.iter().map(|criterion| json!({
            "id": criterion.id,
            "description": criterion.description,
            "max_score": criterion.max_score,
            "weight": criterion.weight,
            "levels": workshop::levels(criterion),
        })).collect::<Vec<_>>(),
        "phases": workshop::PHASES.iter().map(|phase| json!({ "key": phase, "label": workshop::phase_label(phase) })).collect::<Vec<_>>(),
        "submissions": rows,
        "examples": examples.iter().map(|example| json!({ "id": example.id, "title": example.title })).collect::<Vec<_>>(),
        "learners": learners.iter().map(|user| json!({ "id": user.id, "name": user.name })).collect::<Vec<_>>(),
        "without_submission": learners.iter().filter(|user| !submissions.iter().any(|submission| submission.author_id == user.id)).count(),
    }))
}

#[derive(Deserialize, Default)]
struct LevelInput {
    score: i32,
    definition: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct CriterionForm {
    #[validate(required, min_length(2), max_length(2000))]
    pub description: String,
    #[validate(min_value(1), max_value(100))]
    pub max_score: Option<i32>,
    #[validate(min_value(0), max_value(100))]
    pub weight: Option<i32>,
    /// Rubric levels as JSON: `[{ "score": 0, "definition": "…" }, …]`.
    #[validate(max_length(10000))]
    pub levels: Option<String>,
}

pub async fn store_criterion(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    Valid(input): Valid<CriterionForm>,
) -> laravel::Result<Redirect> {
    let activity = workshop_of(&user, &course, collaborative_activity).await?;
    let levels = parse_levels(input.levels.as_deref())?;
    let position = workshop::criteria(activity.id).await?.len() as i32;
    create!(WorkshopCriterion {
        activity_id: activity.id,
        description: input.description.trim(),
        max_score: input.max_score.unwrap_or(10),
        weight: input.weight.unwrap_or(1),
        levels,
        position,
    })
    .await?;
    toast("Criterion added.")?;
    Ok(Redirect::to(teacher_url(&course, &activity)))
}

pub async fn destroy_criterion(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    workshop_criterion: WorkshopCriterion,
) -> laravel::Result<Redirect> {
    let activity = workshop_of(&user, &course, collaborative_activity).await?;
    laravel::abort_unless(workshop_criterion.activity_id == activity.id, 404)?;
    workshop_criterion.delete().await?;
    toast("Criterion removed.")?;
    Ok(Redirect::to(teacher_url(&course, &activity)))
}

fn parse_levels(raw: Option<&str>) -> laravel::Result<Value> {
    let Some(raw) = raw.map(str::trim).filter(|raw| !raw.is_empty()) else {
        return Ok(json!([]));
    };
    let Ok(levels) = serde_json::from_str::<Vec<LevelInput>>(raw) else {
        invalid!(levels => "Rubric levels couldn't be read.");
    };
    let levels: Vec<Value> = levels
        .into_iter()
        .filter(|level| !level.definition.trim().is_empty())
        .take(10)
        .map(|level| json!({ "score": level.score.clamp(0, 100), "definition": level.definition.trim().chars().take(500).collect::<String>() }))
        .collect();
    Ok(json!(levels))
}

#[laravel::input]
#[validate(authenticated)]
pub struct PhaseForm {
    #[validate(required, one_of("setup", "submission", "assessment", "evaluation", "closed"))]
    pub phase: String,
}

pub async fn update_phase(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    Valid(input): Valid<PhaseForm>,
) -> laravel::Result<Redirect> {
    let mut activity = workshop_of(&user, &course, collaborative_activity).await?;
    if input.phase != "setup"
        && workshop::criteria(activity.id).await?.is_empty()
        && workshop::settings(&activity).strategy != "comments"
    {
        invalid!(phase => "Add at least one assessment criterion first.");
    }
    workshop::change_phase(&user, &course, &mut activity, &input.phase).await?;
    toast(format!(
        "Workshop moved to {}.",
        workshop::phase_label(&input.phase).to_lowercase()
    ))?;
    Ok(Redirect::to(teacher_url(&course, &activity)))
}

#[laravel::input]
#[validate(authenticated)]
pub struct AllocationForm {
    /// `random` to (re)allocate everyone, or `manual` with a submission and reviewer.
    #[validate(required, one_of("random", "manual", "remove"))]
    pub method: String,
    #[serde(default)]
    pub reset: bool,
    pub submission_id: Option<i64>,
    pub reviewer_id: Option<i64>,
    pub assessment_id: Option<i64>,
}

pub async fn store_allocation(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    Valid(input): Valid<AllocationForm>,
) -> laravel::Result<Redirect> {
    let activity = workshop_of(&user, &course, collaborative_activity).await?;
    match input.method.as_str() {
        "random" => {
            let created = workshop::allocate_random(&course, &activity, input.reset).await?;
            toast(format!("{created} reviews allocated."))?;
        }
        "remove" => {
            let assessment = WorkshopAssessment::find(input.assessment_id.unwrap_or_default())
                .await?
                .or_abort(404)?;
            let submission = WorkshopSubmission::find_or_fail(assessment.submission_id).await?;
            laravel::abort_unless(submission.activity_id == activity.id, 404)?;
            if assessment.assessed_at.is_some() {
                invalid!(method => "That review has already been done.");
            }
            assessment.delete().await?;
            toast("Allocation removed.")?;
        }
        _ => {
            let submission = WorkshopSubmission::find(input.submission_id.unwrap_or_default())
                .await?
                .or_abort(404)?;
            laravel::abort_unless(submission.activity_id == activity.id && !submission.example, 404)?;
            let reviewer_id = input.reviewer_id.unwrap_or_default();
            let learners = collaboration::learners(course.id).await?;
            if !learners.iter().any(|learner| learner.id == reviewer_id) {
                invalid!(reviewer_id => "Choose a learner in this course.");
            }
            if reviewer_id == submission.author_id && !workshop::settings(&activity).self_assessment {
                invalid!(reviewer_id => "Self-assessment is switched off for this workshop.");
            }
            workshop::create_allocation(submission.id, reviewer_id).await?;
            toast("Reviewer allocated.")?;
        }
    }
    Ok(Redirect::to(teacher_url(&course, &activity)))
}

#[laravel::input]
#[validate(authenticated)]
pub struct OverrideForm {
    pub submission_id: Option<i64>,
    pub assessment_id: Option<i64>,
    #[validate(min_value(0.0), max_value(100.0))]
    pub grade: Option<f64>,
    #[validate(max_length(10000))]
    pub feedback: Option<String>,
}

/// Teacher overrides: a submission's grade (and feedback to its author) or an assessment's grade.
pub async fn store_override(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    Valid(input): Valid<OverrideForm>,
) -> laravel::Result<Redirect> {
    let activity = workshop_of(&user, &course, collaborative_activity).await?;
    if let Some(submission_id) = input.submission_id {
        let mut submission = WorkshopSubmission::find(submission_id).await?.or_abort(404)?;
        laravel::abort_unless(submission.activity_id == activity.id, 404)?;
        update!(submission {
            grade_override: input.grade,
            feedback: input.feedback.filter(|feedback| !feedback.trim().is_empty()),
        })
        .await?;
    } else if let Some(assessment_id) = input.assessment_id {
        let mut assessment = WorkshopAssessment::find(assessment_id).await?.or_abort(404)?;
        let submission = WorkshopSubmission::find_or_fail(assessment.submission_id).await?;
        laravel::abort_unless(submission.activity_id == activity.id, 404)?;
        update!(assessment {
            grading_grade_override: input.grade
        })
        .await?;
    } else {
        invalid!(grade => "Choose a submission or assessment.");
    }
    workshop::calculate(&course, &activity).await?;
    toast("Grade override saved.")?;
    Ok(Redirect::to(teacher_url(&course, &activity)))
}

#[laravel::input]
#[validate(authenticated)]
pub struct ExampleForm {
    #[validate(required, min_length(2), max_length(255))]
    pub title: String,
    #[validate(required, max_length(100000))]
    pub body: String,
}

pub async fn store_example(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    Valid(input): Valid<ExampleForm>,
) -> laravel::Result<Redirect> {
    let activity = workshop_of(&user, &course, collaborative_activity).await?;
    workshop::save_submission(&activity, &user, &input.title, &input.body, true).await?;
    toast("Example submission added.")?;
    Ok(Redirect::to(teacher_url(&course, &activity)))
}

/// Recalculates grades on demand (they are also recalculated entering evaluation and closing).
pub async fn store_grades(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
) -> laravel::Result<Redirect> {
    let activity = workshop_of(&user, &course, collaborative_activity).await?;
    workshop::calculate(&course, &activity).await?;
    toast("Grades recalculated and sent to the gradebook.")?;
    Ok(Redirect::to(teacher_url(&course, &activity)))
}

async fn workshop_of(
    user: &User,
    course: &Course,
    activity: CollaborativeActivity,
) -> laravel::Result<CollaborativeActivity> {
    let activity = managed(user, course, activity).await?;
    laravel::abort_unless(activity.kind == "workshop", 404)?;
    Ok(activity)
}
