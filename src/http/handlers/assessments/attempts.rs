use laravel::inertia::{self, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use super::{authorize_activity, authorize_learner, ensure, learner_assessments, results};
use crate::actions::assessments::attempts::{self as actions, effective_deadline};
use crate::actions::assessments::overrides;
use crate::actions::assessments::questions::LearnerQuestion;
use crate::models::{Assessment, AssessmentAttempt, AssessmentFile, AssessmentSubmission, Course, FileRole, User};

#[laravel::input]
#[validate(authenticated)]
pub struct Autosave {
    #[serde(default)]
    pub answers: Value,
}

/// Starts a new attempt or resumes the open one; the server sets and keeps the deadline.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment: Assessment,
) -> laravel::Result<Redirect> {
    authorize_learner(&user, &course).await?;
    ensure(assessment.course_id == course.id)?;
    authorize_activity(&user, &course, &assessment).await?;

    match actions::start(&course, &assessment, &user).await? {
        Ok(attempt) => Ok(redirect!(show, &course, &assessment, &attempt)),
        Err(blocked) => {
            inertia::flash("toast", blocked.message())?;
            Ok(redirect!(learner_assessments::show, &course, &assessment))
        }
    }
}

/// The take page. Refreshing resumes the same questions, saved answers, and deadline.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment: Assessment,
    attempt: AssessmentAttempt,
) -> laravel::Result<Response> {
    authorize_learner(&user, &course).await?;
    ensure(assessment.course_id == course.id && attempt.assessment_id == assessment.id && attempt.user_id == user.id)?;
    authorize_activity(&user, &course, &assessment).await?;

    actions::finalize_expired(&course, &assessment, &user).await?;
    if let Some(submission) = submission_for(&attempt).await? {
        return Ok(redirect!(results::show, &course, &assessment, &submission).into_response());
    }
    let personal = overrides::for_learner(&assessment, user.id).await?;
    let draft_files: Vec<Value> = AssessmentFile::query()
        .filter(AssessmentFile::attempt_id.eq(attempt.id) & AssessmentFile::role.eq(FileRole::Draft))
        .order_by(AssessmentFile::id.asc())
        .get()
        .await?
        .iter()
        .map(|file| json!({ "id": file.id, "name": file.name, "size": file.size }))
        .collect();

    let questions: Vec<LearnerQuestion> = actions::questions_for(&attempt)
        .await?
        .iter()
        .map(LearnerQuestion::from)
        .collect();

    Ok(inertia::render(
        "assessments/Take",
        props! {
            course => json!({ "id": course.id, "title": course.title, "slug": course.slug }),
            assessment => json!({
                "id": assessment.id,
                "title": assessment.title,
                "description": assessment.description,
                "type": assessment.kind,
                "questions_per_page": assessment.questions_per_page,
                "submission_statement": assessment.submission_statement,
                "word_limit": assessment.word_limit,
                "accepted_file_types": assessment.accepted_file_types,
                "max_files": assessment.max_files,
                "drafts_enabled": assessment.drafts_enabled,
                "due_at": personal.due_at,
                "team_submission": assessment.team_submission,
            }),
            attempt => json!({
                "id": attempt.id,
                "attempt_number": attempt.attempt_number,
                "started_at": attempt.started_at,
                "deadline_at": effective_deadline(&personal, &attempt),
                "answers": attempt.answers,
                "is_preview": attempt.is_preview,
                "draft_text": attempt.draft_text,
            }),
            draft_files,
            server_now => laravel::now().timestamp(),
            questions,
        },
    )
    .into_response())
}

/// Autosaves in-progress answers. Returns 409 once the attempt can no longer change.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment: Assessment,
    mut attempt: AssessmentAttempt,
    Valid(form): Valid<Autosave>,
) -> laravel::Result<Json<Value>> {
    authorize_learner(&user, &course).await?;
    ensure(assessment.course_id == course.id && attempt.assessment_id == assessment.id && attempt.user_id == user.id)?;
    authorize_activity(&user, &course, &assessment).await?;

    let personal = overrides::for_learner(&assessment, user.id).await?;
    let saved = actions::autosave(&personal, &mut attempt, &form.answers).await?;
    laravel::abort_if(!saved, 409)?;

    Ok(Json(json!({ "saved_at": laravel::now().timestamp() })))
}

pub(crate) async fn submission_for(attempt: &AssessmentAttempt) -> laravel::Result<Option<AssessmentSubmission>> {
    AssessmentSubmission::query()
        .filter(AssessmentSubmission::attempt_id.eq(attempt.id))
        .first()
        .await
}
