use laravel::http::Download;
use laravel::prelude::*;
use laravel::stream::try_stream;
use laravel::time::Timestamp;

use super::authorize_manage;
use crate::actions::analytics::{self, LearnerProgress};
use crate::models::{Course, User};

const CHUNK: i64 = 500;
const HEADERS: &[&str] = &[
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
];

/// Streams the learner progress report as CSV, a chunk of learners at a time, with no row cap.
pub async fn show(Authenticated(user): Authenticated<User>, course: Course) -> laravel::Result<Download> {
    authorize_manage(&user, &course).await?;

    let now = laravel::now().timestamp();
    let course_id = course.id;
    let chunks = try_stream! {
        yield analytics::csv(HEADERS, &[]);
        let mut offset = 0;
        loop {
            let learners = analytics::learner_progress(course_id, false, now, CHUNK, offset).await?;
            let rows: Vec<Vec<String>> = learners.iter().map(|learner| row(learner, now)).collect();
            if !rows.is_empty() {
                let csv = analytics::csv(&[], &rows);
                yield csv;
            }
            if (learners.len() as i64) < CHUNK {
                break;
            }
            offset += CHUNK;
        }
    };

    Ok(
        Download::try_stream::<_, String, laravel::Error>(format!("{}-report.csv", course.slug), chunks)
            .content_type("text/csv; charset=utf-8"),
    )
}

fn row(learner: &LearnerProgress, now: Timestamp) -> Vec<String> {
    let time = |value: Option<Timestamp>| value.map(|value| value.to_string()).unwrap_or_default();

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
}
