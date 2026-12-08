use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use super::{authorize_manage, course_summary, session_in};
use crate::actions::community;
use crate::models::{Course, Enrollment, LiveSession, User};

#[laravel::input]
#[validate(authenticated)]
pub struct AttendanceForm {
    #[validate(required)]
    user_id: i64,
    #[serde(default)]
    attended: bool,
}

#[derive(Serialize, db::FromRow)]
struct AttendeeRow {
    user_id: i64,
    name: String,
    email: String,
    joined_at: Option<Timestamp>,
    attended: bool,
    marked: bool,
}

/// The register for one session: every learner who may attend, with join time and attendance.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    course: Course,
    live_session: LiveSession,
) -> laravel::Result<Page> {
    authorize_manage(&user, &course).await?;
    session_in(&live_session, &course)?;

    let course_id = course.id;
    let session_id = live_session.id;
    let cohort_id = live_session.cohort_id;
    let attendees = db::query!(
        "SELECT u.id AS user_id, u.name, u.email, a.joined_at, COALESCE(a.attended, false) AS attended,
                a.marked_by_id IS NOT NULL AS marked
         FROM enrollments e
         JOIN users u ON u.id = e.user_id
         LEFT JOIN live_session_attendances a ON a.live_session_id = {session_id} AND a.user_id = u.id
         WHERE e.course_id = {course_id} AND e.status IN ('active', 'completed')
           AND ({cohort_id}::bigint IS NULL OR EXISTS (
               SELECT 1 FROM cohort_memberships m WHERE m.cohort_id = {cohort_id} AND m.user_id = u.id))
         ORDER BY lower(u.name), u.id"
    )
    .select_as::<AttendeeRow>()
    .await?;

    Ok(inertia::render(
        "social/Attendance",
        props! { course => course_summary(&course), session => live_session, attendees },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    live_session: LiveSession,
    Valid(form): Valid<AttendanceForm>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    session_in(&live_session, &course)?;
    laravel::abort_unless(Enrollment::has_access(form.user_id, course.id).await?, 404)?;

    community::mark_attendance(&live_session, form.user_id, form.attended, &user).await?;

    inertia::flash("toast", "Attendance saved.")?;
    Ok(redirect!(index, &course, &live_session))
}
