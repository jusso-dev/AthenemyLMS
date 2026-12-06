use laravel::http::UploadedFile;
use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;

use super::assessment_files::safe_name;
use super::attempt_submissions::accepted_types;
use super::{attempts, authorize_learner, ensure, invalid};
use crate::actions::assessments::attempts as actions;
use crate::models::{Assessment, AssessmentAttempt, AssessmentFile, Course, FileRole, User};
use crate::support::storage;

#[laravel::input]
#[validate(authenticated)]
pub struct Draft {
    #[validate(max_length(50000))]
    pub response_text: Option<String>,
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
    #[validate(max_items(20))]
    pub remove_file_ids: Vec<i64>,
}

/// Saves a draft of an assignment without handing it in. Markers never see drafts.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment: Assessment,
    mut attempt: AssessmentAttempt,
    Valid(form): Valid<Draft>,
) -> laravel::Result<Redirect> {
    authorize_learner(&user, &course).await?;
    ensure(assessment.course_id == course.id && attempt.assessment_id == assessment.id && attempt.user_id == user.id)?;
    if !assessment.drafts_enabled {
        return Err(invalid("response_text", "Drafts aren't enabled for this assignment."));
    }
    let personal = crate::actions::assessments::overrides::for_learner(&assessment, user.id).await?;
    laravel::abort_if(
        attempt.submitted_at.is_some() || actions::is_expired(&personal, &attempt),
        409,
    )?;

    AssessmentFile::query()
        .filter(AssessmentFile::attempt_id.eq(attempt.id) & AssessmentFile::role.eq(FileRole::Draft))
        .filter(AssessmentFile::id.is_in(form.remove_file_ids.clone()))
        .delete()
        .await?;

    let existing = AssessmentFile::query()
        .filter(AssessmentFile::attempt_id.eq(attempt.id) & AssessmentFile::role.eq(FileRole::Draft))
        .count()
        .await? as usize;
    let max = assessment.max_files.max(1) as usize;
    if existing + form.files.len() > max {
        return Err(invalid("files", &format!("Upload at most {max} file(s).")));
    }
    let accepted = accepted_types(&assessment);
    for file in &form.files {
        let extension = file
            .client_name()
            .rsplit_once('.')
            .map(|(_, ext)| ext.to_lowercase())
            .unwrap_or_default();
        if !accepted.is_empty() && !accepted.contains(&extension) {
            return Err(invalid(
                "files",
                &format!("Only these file types are accepted: {}.", accepted.join(", ")),
            ));
        }
    }

    for file in &form.files {
        let path = file
            .store(format!("assessment-submissions/{}", assessment.id))
            .disk(storage::private())
            .await?;
        create!(AssessmentFile {
            assessment_id: assessment.id,
            attempt_id: attempt.id,
            uploaded_by_id: user.id,
            role: FileRole::Draft,
            path,
            name: safe_name(file.client_name()),
            size: file.size() as i64,
        })
        .await?;
    }
    update!(attempt {
        draft_text: form.response_text
    })
    .await?;

    inertia::flash("toast", "Draft saved. Submit when you're ready.")?;
    Ok(redirect!(attempts::show, &course, &assessment, &attempt))
}
