use laravel::db;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, serde::Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Window {
    #[default]
    Next7,
    Next30,
    Overdue,
}

#[derive(Debug, Serialize, laravel::db::FromRow)]
pub struct TimelineItem {
    pub kind: String,
    pub title: String,
    pub course_title: String,
    pub course_slug: String,
    pub due_at: Timestamp,
    pub url: String,
}

/// Upcoming (or overdue) deadlines across the learner's active enrolments: assessment closing
/// times, required-course due dates, and live sessions. Finished work drops off.
pub async fn for_user(user_id: i64, window: Window) -> laravel::Result<Vec<TimelineItem>> {
    let now: Timestamp = laravel::now().timestamp();
    let overdue = window == Window::Overdue;
    let (from, until) = match window {
        Window::Next7 => (now, (laravel::now() + 7.days()).timestamp()),
        Window::Next30 => (now, (laravel::now() + 30.days()).timestamp()),
        Window::Overdue => ((laravel::now() - 90.days()).timestamp(), now),
    };

    db::query!(
        "SELECT * FROM (
           SELECT 'assessment' AS kind, a.title, c.title AS course_title, c.slug AS course_slug,
                  a.closes_at AS due_at, '/learn/' || c.slug || '/assessments/' || a.id AS url
             FROM assessments a
             JOIN courses c ON c.id = a.course_id
             JOIN enrollments e ON e.course_id = c.id AND e.user_id = {user_id} AND e.status = 'active'
            WHERE a.closes_at IS NOT NULL AND a.closes_at >= {from} AND a.closes_at < {until}
              AND NOT EXISTS (SELECT 1 FROM assessment_submissions s
                               WHERE s.assessment_id = a.id AND s.user_id = {user_id} AND NOT s.is_preview)
           UNION ALL
           SELECT 'course_due', c.title, c.title, c.slug, e.due_at, '/learn/' || c.slug
             FROM enrollments e JOIN courses c ON c.id = e.course_id
            WHERE e.user_id = {user_id} AND e.status = 'active' AND e.completed_at IS NULL
              AND e.due_at IS NOT NULL AND e.due_at >= {from} AND e.due_at < {until}
           UNION ALL
           SELECT 'live_session', l.title, c.title, c.slug, l.starts_at, '/learn/' || c.slug || '/live-sessions'
             FROM live_sessions l
             JOIN courses c ON c.id = l.course_id
             JOIN enrollments e ON e.course_id = c.id AND e.user_id = {user_id} AND e.status IN ('active', 'completed')
            WHERE l.status <> 'cancelled' AND l.starts_at >= {from} AND l.starts_at < {until}
              AND NOT {overdue}
              AND (l.cohort_id IS NULL OR EXISTS (SELECT 1 FROM cohort_memberships m
                                                   WHERE m.cohort_id = l.cohort_id AND m.user_id = {user_id}))
         ) items
         ORDER BY due_at, title
         LIMIT 50"
    )
    .select_as::<TimelineItem>()
    .await
}
