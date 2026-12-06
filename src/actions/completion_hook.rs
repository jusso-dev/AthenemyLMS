/// Called when a learner's course progress changes outside the learning slice, such as passing a
/// required assessment. The integrator wires this to `actions::learning::evaluate_completion`.
pub async fn course_progress_changed(_user_id: i64, _course_id: i64) -> laravel::Result<()> {
    Ok(())
}
