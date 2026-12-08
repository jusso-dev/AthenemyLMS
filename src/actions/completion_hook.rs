use crate::actions::learning;
use crate::models::{Course, User};

/// Re-evaluates course completion after progress changes outside the lesson player,
/// such as passing a required assessment or finishing a SCORM package.
pub async fn course_progress_changed(user_id: i64, course_id: i64) -> laravel::Result<()> {
    let (Some(user), Some(course)) = (User::find(user_id).await?, Course::find(course_id).await?) else {
        return Ok(());
    };

    learning::evaluate_completion(&user, &course).await?;

    Ok(())
}
