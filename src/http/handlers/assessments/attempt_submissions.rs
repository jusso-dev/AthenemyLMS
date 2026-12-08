use laravel::http::UploadedFile;
use laravel::inertia;
use laravel::prelude::*;
use serde_json::Value;

use super::assessment_files::safe_name;
use super::{authorize_activity, authorize_learner, ensure, invalid, results};
use crate::actions::assessments::attempts::{self as actions, NewFile, Work};
use crate::actions::assessments::overrides;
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
    #[serde(default)]
    #[validate(
        max_items(20),
        each(
            mimes("pdf", "doc", "docx", "txt", "zip", "png", "jpg", "odt", "pptx", "xlsx"),
            max_kilobytes(15360)
        )
    )]
    pub files: Vec<UploadedFile>,
    #[serde(default)]
    pub statement_accepted: bool,
}

/// Hands in an attempt. Idempotent: a second submit of the same attempt returns the first result.
/// Assignments check the submission statement, word limit, file types and file count first.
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

    let personal = overrides::for_learner(&assessment, user.id).await?;
    let accepts_work = attempt.submitted_at.is_none() && !actions::is_expired(&personal, &attempt);
    let uploads: Vec<&UploadedFile> = form.file.iter().chain(form.files.iter()).collect();
    if accepts_work && !attempt.is_preview {
        check_rules(&assessment, &attempt, &form, &uploads).await?;
    }

    let mut files = Vec::new();
    if accepts_work {
        for upload in &uploads {
            let path = upload
                .store(format!("assessment-submissions/{}", assessment.id))
                .disk(storage::private())
                .await?;
            files.push(NewFile {
                path,
                name: safe_name(upload.client_name()),
                size: upload.size() as i64,
            });
        }
    }
    let work = Work {
        answers: form.answers,
        response_text: form.response_text,
        file_url: None,
        files,
    };

    let submission = actions::submit(&course, &assessment, &user, attempt.id, work).await?;

    let message = match submission.status {
        SubmissionStatus::Submitted => "Submitted. Your teacher will grade it soon.",
        _ => "Submitted.",
    };
    inertia::flash("toast", message)?;
    Ok(redirect!(results::show, &course, &assessment, &submission))
}

async fn check_rules(
    assessment: &Assessment,
    attempt: &AssessmentAttempt,
    form: &Submission,
    uploads: &[&UploadedFile],
) -> laravel::Result<()> {
    if assessment
        .submission_statement
        .as_deref()
        .is_some_and(|text| !text.trim().is_empty())
        && !form.statement_accepted
    {
        return Err(invalid(
            "statement_accepted",
            "Confirm the submission statement to hand in.",
        ));
    }

    let text = form
        .response_text
        .clone()
        .or_else(|| attempt.draft_text.clone())
        .unwrap_or_default();
    if let Some(limit) = assessment.word_limit.filter(|limit| *limit > 0) {
        let words = overrides::word_count(&text);
        if words > limit as usize {
            return Err(invalid(
                "response_text",
                &format!("Your response has {words} words; the limit is {limit}."),
            ));
        }
    }

    let accepted = accepted_types(assessment);
    if !accepted.is_empty() {
        for upload in uploads {
            let extension = upload
                .client_name()
                .rsplit_once('.')
                .map(|(_, ext)| ext.to_lowercase())
                .unwrap_or_default();
            if !accepted.contains(&extension) {
                return Err(invalid(
                    "files",
                    &format!("Only these file types are accepted: {}.", accepted.join(", ")),
                ));
            }
        }
    }

    let drafts = crate::models::AssessmentFile::query()
        .filter(crate::models::AssessmentFile::attempt_id.eq(attempt.id))
        .count()
        .await? as usize;
    let max = assessment.max_files.max(1) as usize;
    if uploads.len() + drafts > max {
        return Err(invalid("files", &format!("Upload at most {max} file(s).")));
    }

    Ok(())
}

pub(crate) fn accepted_types(assessment: &Assessment) -> Vec<String> {
    assessment
        .accepted_file_types
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|value| value.as_str().map(|ext| ext.trim_start_matches('.').to_lowercase()))
        .filter(|ext| !ext.is_empty())
        .collect()
}
