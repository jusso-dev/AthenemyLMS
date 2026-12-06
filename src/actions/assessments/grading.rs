use std::collections::BTreeMap;

use laravel::model::update;
use laravel::validation::invalid;
use serde_json::{Value, json};

use super::{after_graded, attempts, record_event, scoring};
use crate::models::{Assessment, AssessmentSubmission, Course, RubricCriterion, SubmissionStatus, User};

pub struct Grade {
    pub score: Option<i32>,
    pub rubric_scores: BTreeMap<i64, i32>,
    pub question_scores: BTreeMap<i64, i32>,
    pub feedback: Option<String>,
    pub returned: bool,
}

/// Records a teacher's grade. The score comes from manually graded question points when the
/// attempt had any, otherwise from the rubric, otherwise from the score the teacher typed.
pub async fn grade(
    course: &Course,
    assessment: &Assessment,
    mut submission: AssessmentSubmission,
    grader: &User,
    grade: Grade,
) -> laravel::Result<AssessmentSubmission> {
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

    let mut question_scores = submission.question_scores.as_object().cloned().unwrap_or_default();
    let mut rubric_scores = None;

    let score = if scoring::needs_manual_grading(&questions) {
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
    } else {
        let Some(score) = grade.score else {
            invalid!(score => "Enter a score between 0 and 100.");
        };
        score.clamp(0, 100)
    };

    let status = if grade.returned {
        SubmissionStatus::Returned
    } else {
        SubmissionStatus::Graded
    };

    update!(submission {
        score,
        passed: score >= assessment.passing_score,
        status,
        feedback: grade.feedback,
        rubric_scores,
        question_scores: Value::Object(question_scores),
        graded_by_id: grader.id,
        graded_at: laravel::now(),
    })
    .await?;

    if !submission.is_preview {
        record_event("assessment.graded", course, assessment, &submission).await?;
        after_graded(&submission, assessment).await?;
    }

    Ok(submission)
}
