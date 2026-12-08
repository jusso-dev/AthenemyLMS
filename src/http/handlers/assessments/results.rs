use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use super::{authorize_learner, ensure, learner_assessments};
use crate::actions::assessments::{attempts, overrides, review};
use crate::models::{
    Assessment, AssessmentAttempt, AssessmentSubmission, Course, FileRole, GradeScale, RubricCriterion,
    SubmissionStatus, User,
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

    let closes_at = overrides::effective(&assessment, user.id).await?.closes_at;
    let visibility = review::for_submission(&assessment, &submission, closes_at);
    let result_visible = visibility.marks;
    let answers_visible = visibility.answer;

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
                "prompt": question.learner_prompt(),
                "options": question.learner_options(),
                "points": question.points,
                "answer": submission.answers.get(&key),
            });
            let earned = submission.question_scores.get(&key).cloned().unwrap_or(Value::Null);
            if visibility.marks {
                item["earned"] = earned.clone();
            }
            if visibility.correctness {
                item["correct"] = json!(earned.as_i64().map(|earned| earned >= i64::from(question.points)));
            }
            if visibility.answer {
                item["correct_answers"] = question.learner_correct_answers();
            }
            if visibility.feedback {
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

    let lead_id = submission.team_submission_id.unwrap_or(submission.id);
    let files = if visibility.feedback {
        super::grading::submission_files(lead_id).await?
    } else {
        super::grading::submission_files(lead_id)
            .await?
            .into_iter()
            .map(|mut file| {
                file["annotations"] = json!({});
                file["annotated"] = json!(false);
                file
            })
            .collect()
    };
    let feedback_files = if visibility.feedback {
        super::grading::files_with_role(submission.id, FileRole::Feedback).await?
    } else {
        Vec::new()
    };
    let scale_label = match (assessment.scale_id, submission.scale_value, visibility.marks) {
        (Some(scale_id), Some(value), true) => GradeScale::find(scale_id).await?.and_then(|scale| scale.label(value)),
        _ => None,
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
                "feedback": visibility.feedback.then_some(submission.feedback.clone()).flatten(),
                "graded_at": visibility.marks.then_some(submission.graded_at).flatten(),
                "released": submission.status != SubmissionStatus::Submitted,
                "workflow_state": submission.workflow_state,
                "late_minutes": submission.late_minutes,
                "late_penalty": visibility.marks.then_some(submission.late_penalty),
                "scale_label": scale_label,
            }),
            files,
            feedback_files,
            visibility,
            answers_visible,
            review,
            rubric,
        },
    ))
}
