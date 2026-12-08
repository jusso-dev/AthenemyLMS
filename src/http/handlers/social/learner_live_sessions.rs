use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use super::{course_summary, participant};
use crate::models::{Course, User};

#[derive(Serialize, db::FromRow)]
pub(crate) struct SessionRow {
    pub id: i64,
    pub title: String,
    pub provider_url: String,
    pub recording_url: Option<String>,
    pub starts_at: Timestamp,
    pub duration_minutes: i32,
    pub status: String,
    pub cohort_name: Option<String>,
}

pub async fn index(Authenticated(user): Authenticated<User>, course: Course) -> laravel::Result<Page> {
    let membership = participant(&user, &course).await?;
    let sessions = visible_sessions(course.id, user.id, membership.manager).await?;

    Ok(inertia::render(
        "social/LearnerLiveSessions",
        props! { course => course_summary(&course), sessions, now => laravel::now().timestamp() },
    ))
}

/// Sessions a member may see: course-wide ones and those for cohorts they belong to.
pub(crate) async fn visible_sessions(course_id: i64, user_id: i64, manager: bool) -> laravel::Result<Vec<SessionRow>> {
    db::query!(
        "SELECT ls.id, ls.title, ls.provider_url, ls.recording_url, ls.starts_at, ls.duration_minutes, ls.status, c.name AS cohort_name
         FROM live_sessions ls
         LEFT JOIN cohorts c ON c.id = ls.cohort_id
         WHERE ls.course_id = {course_id}
           AND ({manager} OR ls.cohort_id IS NULL
                OR EXISTS (SELECT 1 FROM cohort_memberships m WHERE m.cohort_id = ls.cohort_id AND m.user_id = {user_id}))
         ORDER BY ls.starts_at, ls.id"
    )
    .select_as::<SessionRow>()
    .await
}
