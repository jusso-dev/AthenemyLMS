pub mod attempts;
pub mod cloze;
pub mod gradebook;
pub mod grading;
pub mod overrides;
pub mod questions;
pub mod review;
pub mod scoring;
pub mod statistics;
pub mod teams;
pub mod workflow;

use serde_json::json;

use crate::actions::completion_hook;
use crate::actions::events::{self, NewEvent};
use crate::models::{Assessment, AssessmentSubmission, Course, SubmissionStatus};

/// Follow-up once a submission has a grade: tell the learning slice when a required assessment
/// was passed so it can re-evaluate course completion.
pub async fn after_graded(submission: &AssessmentSubmission, assessment: &Assessment) -> laravel::Result<()> {
    if submission.passed
        && !submission.is_preview
        && assessment.required_for_completion
        && submission.status != SubmissionStatus::Submitted
    {
        completion_hook::course_progress_changed(submission.user_id, assessment.course_id).await?;
    }

    Ok(())
}

pub(crate) async fn record_event(
    kind: &str,
    course: &Course,
    assessment: &Assessment,
    submission: &AssessmentSubmission,
) -> laravel::Result<()> {
    events::record(NewEvent {
        kind,
        organization_id: course.organization_id,
        user_id: Some(submission.user_id),
        course_id: Some(course.id),
        payload: json!({
            "assessment": { "id": assessment.id, "title": assessment.title, "type": assessment.kind },
            "submission": {
                "id": submission.id,
                "attempt_number": submission.attempt_number,
                "score": submission.score,
                "passed": submission.passed,
                "status": submission.status,
            },
        }),
        idempotency_key: Some(format!("{kind}:{}:{}", submission.id, submission.updated_at)),
    })
    .await
}
