use laravel::prelude::*;
use laravel::storage::{self, FileResponse};

use super::{authorize_manage, ensure};
use crate::models::{Assessment, AssessmentSubmission, Course, User};
use crate::support::storage as private_storage;

/// Streams an assignment upload to its author or to course staff.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment_submission: AssessmentSubmission,
) -> laravel::Result<FileResponse> {
    let submission = assessment_submission;
    let assessment = Assessment::find_or_fail(submission.assessment_id).await?;
    ensure(assessment.course_id == course.id)?;
    if submission.user_id != user.id {
        authorize_manage(&user, &course).await?;
    }

    let path = submission.file_url.or_abort(404)?;
    let name = format!(
        "submission-{}-attempt-{}.{}",
        submission.id,
        submission.attempt_number,
        path.rsplit('.').next().unwrap_or("bin")
    );

    Ok(storage::disk(&private_storage::private())?.download(&path)?.name(name))
}
