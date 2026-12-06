use laravel::http::UploadedFile;
use laravel::inertia;
use laravel::prelude::*;
use serde_json::Value;

use super::{authorize_activity, authorize_learner, ensure, results};
use crate::actions::assessments::attempts::{self as actions, Work};
use crate::models::{Assessment, AssessmentAttempt, Course, SubmissionStatus, User};
use crate::support::storage;

#[laravel::input]
#[validate(authenticated)]
pub struct Submission {
    #[serde(default)]
    pub answers: Value,
    #[validate(max_length(50000))]
    pub response_text: Option<String>,
    #[validate(
        mimes("pdf", "doc", "docx", "txt", "zip", "png", "jpg", "odt", "pptx", "xlsx"),
        max_kilobytes(15360)
    )]
    pub file: Option<UploadedFile>,
}

/// Hands in an attempt. Idempotent: a second submit of the same attempt returns the first result.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment: Assessment,
    attempt: AssessmentAttempt,
    Valid(form): Valid<Submission>,
) -> laravel::Result<Redirect> {
    authorize_learner(&user, &course).await?;
    ensure(assessment.course_id == course.id && attempt.assessment_id == assessment.id && attempt.user_id == user.id)?;
    authorize_activity(&user, &course, &assessment).await?;

    let accepts_work = attempt.submitted_at.is_none() && !actions::is_expired(&assessment, &attempt);
    let file_url = match &form.file {
        Some(file) if accepts_work => Some(
            file.store(format!("assessment-submissions/{}", assessment.id))
                .disk(storage::private())
                .await?,
        ),
        _ => None,
    };
    let work = Work {
        answers: form.answers,
        response_text: form.response_text,
        file_url,
    };

    let submission = actions::submit(&course, &assessment, &user, attempt.id, work).await?;

    let message = match submission.status {
        SubmissionStatus::Submitted => "Submitted. Your teacher will grade it soon.",
        _ => "Submitted.",
    };
    inertia::flash("toast", message)?;
    Ok(redirect!(results::show, &course, &assessment, &submission))
}
