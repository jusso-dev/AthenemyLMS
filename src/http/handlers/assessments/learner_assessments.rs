use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use super::{authorize_activity, authorize_learner, ensure};
use crate::actions::assessments::{attempts, scoring};
use crate::models::{Assessment, AssessmentSubmission, Course, SubmissionStatus, User};

/// The intro page: rules, attempts remaining, the open attempt to resume, and past results.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment: Assessment,
) -> laravel::Result<Page> {
    authorize_learner(&user, &course).await?;
    ensure(assessment.course_id == course.id)?;
    let gate = authorize_activity(&user, &course, &assessment).await?;
    crate::actions::activities::outline::visited(&user, &course, &gate).await?;

    attempts::finalize_expired(&course, &assessment, &user).await?;

    let preview = attempts::is_preview_for(&user, &course).await?;
    let used = attempts::attempts_used(assessment.id, user.id).await?;
    let open = attempts::open_attempt(assessment.id, user.id).await?;
    let blocked = match open {
        Some(_) => None,
        None if preview => None,
        None => attempts::blocked_from_starting(&assessment, used).map(|blocked| blocked.message()),
    };

    let history: Vec<serde_json::Value> = AssessmentSubmission::query()
        .filter(AssessmentSubmission::assessment_id.eq(assessment.id) & AssessmentSubmission::user_id.eq(user.id))
        .order_by(AssessmentSubmission::attempt_number.desc())
        .get()
        .await?
        .iter()
        .map(|submission| summary(&assessment, submission))
        .collect();

    Ok(inertia::render(
        "assessments/Intro",
        props! {
            course => json!({ "id": course.id, "title": course.title, "slug": course.slug }),
            assessment => json!({
                "id": assessment.id,
                "title": assessment.title,
                "description": assessment.description,
                "type": assessment.kind,
                "passing_score": assessment.passing_score,
                "max_attempts": assessment.max_attempts,
                "time_limit_minutes": assessment.time_limit_minutes,
                "opens_at": assessment.opens_at,
                "closes_at": assessment.closes_at,
                "feedback_mode": assessment.feedback_mode,
                "grading_method": assessment.grading_method,
            }),
            attempts_used => used,
            open_attempt => open.map(|attempt| json!({
                "id": attempt.id,
                "attempt_number": attempt.attempt_number,
                "deadline_at": attempts::effective_deadline(&assessment, &attempt),
            })),
            blocked,
            history,
            preview,
        },
    ))
}

/// A past submission as the learner may see it, hiding the score until feedback is released.
pub(crate) fn summary(assessment: &Assessment, submission: &AssessmentSubmission) -> serde_json::Value {
    let graded = submission.status != SubmissionStatus::Submitted;
    let visible = graded && scoring::can_show_result(assessment.feedback_mode, submission.passed, assessment.closes_at);

    json!({
        "id": submission.id,
        "attempt_number": submission.attempt_number,
        "status": submission.status,
        "submitted_at": submission.created_at,
        "result_visible": visible,
        "score": visible.then_some(submission.score),
        "passed": visible.then_some(submission.passed),
    })
}
