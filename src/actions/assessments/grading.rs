use std::collections::BTreeMap;

use laravel::model::update;
use laravel::validation::invalid;
use serde_json::{Value, json};

use super::workflow::Change;
use super::{after_graded, attempts, overrides, record_event, scoring, workflow};
use crate::models::{
    Assessment, AssessmentSubmission, Course, GradeOverride, GradeScale, RubricCriterion, SubmissionStatus, User,
    WorkflowState,
};

pub struct Grade {
    pub score: Option<i32>,
    pub rubric_scores: BTreeMap<i64, i32>,
    pub question_scores: BTreeMap<i64, i32>,
    pub feedback: Option<String>,
    pub returned: bool,
    pub scale_value: Option<i32>,
    /// The workflow state to leave the submission in; ignored without the marking workflow.
    pub workflow_state: Option<WorkflowState>,
}

/// Records a teacher's grade. The score comes from manually graded question points when the
/// attempt had any, otherwise from the rubric, otherwise from the scale or the score the teacher
/// typed. Late penalties come off afterwards. With the marking workflow on, the grade stays
/// hidden from the learner until it is released.
pub async fn grade(
    course: &Course,
    assessment: &Assessment,
    mut submission: AssessmentSubmission,
    grader: &User,
    grade: Grade,
) -> laravel::Result<AssessmentSubmission> {
    if is_locked(course.id, assessment.id, submission.user_id).await? {
        invalid!(score => "This grade is locked in the gradebook. Unlock it there to change it.");
    }

    let questions = match submission.attempt_id {
        Some(attempt_id) => match crate::models::AssessmentAttempt::find(attempt_id).await? {
            Some(attempt) => attempts::questions_for(&attempt).await?,
            None => Vec::new(),
        },
        None => Vec::new(),
    };
    let criteria = RubricCriterion::query()
        .filter(RubricCriterion::assessment_id.eq(assessment.id))
        .get()
        .await?;
    let scale = match assessment.scale_id {
        Some(id) => GradeScale::find(id).await?,
        None => None,
    };

    let mut question_scores = submission.question_scores.as_object().cloned().unwrap_or_default();
    let mut rubric_scores = None;
    let mut scale_value = None;

    let raw = if scoring::needs_manual_grading(&questions) {
        for question in questions.iter().filter(|question| !question.kind.is_auto_graded()) {
            let Some(points) = grade.question_scores.get(&question.id) else {
                invalid!(format!("question_scores.{}", question.id) => "Award points for every written answer.");
            };
            question_scores.insert(question.id.to_string(), json!(points.clamp(&0, &question.points)));
        }
        scoring::percentage(&questions, &Value::Object(question_scores.clone()))
    } else if !criteria.is_empty() {
        let mut awarded = serde_json::Map::new();
        let (mut earned, mut available) = (0_i64, 0_i64);
        for criterion in &criteria {
            let Some(points) = grade.rubric_scores.get(&criterion.id) else {
                invalid!(format!("rubric_scores.{}", criterion.id) => "Score every rubric criterion.");
            };
            let points = (*points).clamp(0, criterion.points.max(0));
            awarded.insert(criterion.id.to_string(), json!(points));
            earned += i64::from(points);
            available += i64::from(criterion.points.max(0));
        }
        rubric_scores = Some(Value::Object(awarded));
        if available == 0 {
            0
        } else {
            ((earned * 100 + available / 2) / available) as i32
        }
    } else if let Some(scale) = &scale {
        let steps = scale.labels().len() as i32;
        let Some(value) = grade.scale_value.filter(|value| (0..steps).contains(value)) else {
            invalid!(scale_value => "Choose a grade on the scale.");
        };
        scale_value = Some(value);
        scale.percent(value)
    } else {
        let Some(score) = grade.score else {
            invalid!(score => "Enter a score between 0 and 100.");
        };
        score.clamp(0, 100)
    };

    let score = overrides::apply_penalty(raw, submission.late_penalty);
    let old = submission.graded_at.map(|_| submission.score);

    if assessment.marking_workflow {
        let state = grade
            .workflow_state
            .filter(|state| *state != WorkflowState::Released)
            .unwrap_or(WorkflowState::ReadyForReview)
            .max(WorkflowState::InMarking);
        let released = submission.released_at.is_some();
        update!(submission {
            score,
            raw_score: raw,
            scale_value,
            passed: released && score >= assessment.passing_score,
            feedback: grade.feedback,
            rubric_scores,
            question_scores: Value::Object(question_scores),
            graded_by_id: grader.id,
            graded_at: laravel::now(),
            team_override: submission.team_override || submission.team_submission_id.is_some(),
            workflow_state: if released { WorkflowState::Released } else { state },
        })
        .await?;
        record_history(course, assessment, &submission, grader, old).await?;
        workflow::propagate_to_team(&submission).await?;

        if !released && grade.workflow_state == Some(WorkflowState::Released) {
            workflow::release(course, assessment, vec![submission.clone()], grader).await?;
            return AssessmentSubmission::find_or_fail(submission.id).await;
        }
        return Ok(submission);
    }

    let status = if grade.returned {
        SubmissionStatus::Returned
    } else {
        SubmissionStatus::Graded
    };

    update!(submission {
        score,
        raw_score: raw,
        scale_value,
        passed: score >= assessment.passing_score,
        status,
        feedback: grade.feedback,
        rubric_scores,
        question_scores: Value::Object(question_scores),
        graded_by_id: grader.id,
        graded_at: laravel::now(),
        workflow_state: WorkflowState::Released,
        released_at: laravel::now(),
        team_override: submission.team_override || submission.team_submission_id.is_some(),
    })
    .await?;
    record_history(course, assessment, &submission, grader, old).await?;
    let teammates = workflow::propagate_to_team(&submission).await?;

    for graded in std::iter::once(&submission).chain(teammates.iter()) {
        if !graded.is_preview {
            record_event("assessment.graded", course, assessment, graded).await?;
            after_graded(graded, assessment).await?;
        }
    }

    Ok(submission)
}

async fn record_history(
    course: &Course,
    assessment: &Assessment,
    submission: &AssessmentSubmission,
    grader: &User,
    old: Option<i32>,
) -> laravel::Result<()> {
    if submission.is_preview {
        return Ok(());
    }
    workflow::history(Change {
        course_id: course.id,
        assessment_id: Some(assessment.id),
        user_id: submission.user_id,
        submission_id: Some(submission.id),
        action: if old.is_some() { "regraded" } else { "graded" },
        old_score: old,
        new_score: Some(submission.score),
        actor_id: Some(grader.id),
        note: (submission.late_penalty > 0)
            .then(|| format!("Late penalty of {} points applied", submission.late_penalty)),
    })
    .await
}

/// Whether the gradebook has locked this learner's grade for the assessment.
pub async fn is_locked(course_id: i64, assessment_id: i64, user_id: i64) -> laravel::Result<bool> {
    GradeOverride::query()
        .filter(GradeOverride::course_id.eq(course_id) & GradeOverride::user_id.eq(user_id))
        .filter(GradeOverride::item_key.eq(GradeOverride::key_for(Some(assessment_id))))
        .filter(GradeOverride::locked.eq(true))
        .exists()
        .await
}
