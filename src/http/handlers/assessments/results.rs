use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use super::{authorize_learner, ensure, learner_assessments};
use crate::actions::assessments::{attempts, scoring};
use crate::models::{
    Assessment, AssessmentAttempt, AssessmentSubmission, Course, RubricCriterion, SubmissionStatus, User,
};

/// A learner's result. Scores wait for the feedback policy, and the answer key and explanations
/// are only sent once that policy releases them.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment: Assessment,
    assessment_submission: AssessmentSubmission,
) -> laravel::Result<Page> {
    let submission = assessment_submission;
    authorize_learner(&user, &course).await?;
    ensure(
        assessment.course_id == course.id && submission.assessment_id == assessment.id && submission.user_id == user.id,
    )?;

    let graded = submission.status != SubmissionStatus::Submitted;
    let result_visible =
        graded && scoring::can_show_result(assessment.feedback_mode, submission.passed, assessment.closes_at);
    let answers_visible =
        graded && scoring::can_show_answers(assessment.feedback_mode, submission.passed, assessment.closes_at);

    let questions = match submission.attempt_id {
        Some(id) => match AssessmentAttempt::find(id).await? {
            Some(attempt) => attempts::questions_for(&attempt).await?,
            None => Vec::new(),
        },
        None => Vec::new(),
    };
    let review: Vec<Value> = questions
        .iter()
        .map(|question| {
            let key = question.id.to_string();
            let mut item = json!({
                "id": question.id,
                "type": question.kind,
                "prompt": question.prompt,
                "options": question.options,
                "points": question.points,
                "answer": submission.answers.get(&key),
            });
            if result_visible {
                item["earned"] = submission.question_scores.get(&key).cloned().unwrap_or(Value::Null);
            }
            if answers_visible {
                item["correct_answers"] = question.correct_answers.clone();
                item["explanation"] = json!(question.explanation);
            }
            item
        })
        .collect();

    let rubric = if result_visible {
        RubricCriterion::query()
            .filter(RubricCriterion::assessment_id.eq(assessment.id))
            .order_by(RubricCriterion::position.asc())
            .get()
            .await?
            .into_iter()
            .map(|criterion| {
                json!({
                    "id": criterion.id,
                    "title": criterion.title,
                    "points": criterion.points,
                    "awarded": submission.rubric_scores.as_ref().and_then(|scores| scores.get(criterion.id.to_string())),
                })
            })
            .collect()
    } else {
        Vec::new()
    };

    Ok(inertia::render(
        "assessments/Result",
        props! {
            course => json!({ "id": course.id, "title": course.title, "slug": course.slug }),
            assessment => json!({
                "id": assessment.id,
                "title": assessment.title,
                "type": assessment.kind,
                "passing_score": assessment.passing_score,
                "feedback_mode": assessment.feedback_mode,
                "closes_at": assessment.closes_at,
            }),
            submission => json!({
                "summary": learner_assessments::summary(&assessment, &submission),
                "response_text": submission.response_text,
                "has_file": submission.file_url.is_some(),
                "feedback": result_visible.then_some(submission.feedback.clone()).flatten(),
                "graded_at": submission.graded_at,
            }),
            answers_visible,
            review,
            rubric,
        },
    ))
}
