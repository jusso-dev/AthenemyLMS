use laravel::http::Download;
use laravel::prelude::*;
use laravel::time::Timestamp;

use super::authorize_manage;
use crate::actions::analytics;
use crate::models::{Course, User};

/// Exports the learner progress report as CSV.
pub async fn show(Authenticated(user): Authenticated<User>, course: Course) -> laravel::Result<Download> {
    authorize_manage(&user, &course).await?;

    let learners = analytics::learner_progress(course.id, 50_000, 0).await?;
    let now = laravel::now().timestamp();
    let time = |value: Option<Timestamp>| value.map(|value| value.to_string()).unwrap_or_default();

    let rows: Vec<Vec<String>> = learners
        .iter()
        .map(|learner| {
            vec![
                learner.name.clone(),
                learner.email.clone(),
                learner.status.clone(),
                learner.progress.to_string(),
                format!("{}/{}", learner.lessons_done, learner.lessons_total),
                learner
                    .assessment_avg
                    .map(|avg| format!("{avg:.1}"))
                    .unwrap_or_default(),
                time(learner.last_active_at),
                learner.enrolled_at.to_string(),
                time(learner.due_at),
                time(learner.completed_at),
                serde_json::to_value(learner.risk(now))
                    .ok()
                    .and_then(|value| value.as_str().map(str::to_string))
                    .unwrap_or_default(),
            ]
        })
        .collect();

    let csv = analytics::csv(
        &[
            "Learner",
            "Email",
            "Status",
            "Progress %",
            "Lessons completed",
            "Assessment average",
            "Last active",
            "Enrolled",
            "Due",
            "Completed",
            "Risk",
        ],
        &rows,
    );

    Ok(Download::new(format!("{}-report.csv", course.slug), csv).content_type("text/csv; charset=utf-8"))
}
