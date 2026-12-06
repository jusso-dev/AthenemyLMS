/// Called when a learner's course progress changes outside the lesson player (for example, a SCORM package
/// reporting completion). The learning slice reconciles course completion here.
pub async fn course_progress_changed(_user_id: i64, _course_id: i64) -> laravel::Result<()> {
    Ok(())
}
