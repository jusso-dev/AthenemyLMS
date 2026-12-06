use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;

use super::{authorize_manage, course_summary, session_in};
use crate::actions::community;
use crate::models::{Cohort, Course, LiveSession, User};

#[laravel::input(fills = LiveSession)]
#[validate(authenticated)]
pub struct LiveSessionForm {
    #[validate(required, max_length(200))]
    title: String,
    #[validate(required, url("https"), max_length(2048))]
    provider_url: String,
    #[validate(required)]
    starts_at: Timestamp,
    #[validate(required, min_value(5), max_value(1440))]
    duration_minutes: i32,
    #[validate(url("https"), max_length(2048))]
    recording_url: Option<String>,
    #[validate(required, one_of("scheduled", "cancelled", "completed"))]
    status: String,
    cohort_id: Option<i64>,
}

pub async fn index(Authenticated(user): Authenticated<User>, course: Course) -> laravel::Result<Page> {
    authorize_manage(&user, &course).await?;

    let sessions = LiveSession::query()
        .filter(LiveSession::course_id.eq(course.id))
        .order_by(LiveSession::starts_at.desc())
        .order_by(LiveSession::id.desc())
        .get()
        .await?;
    let cohorts = Cohort::query()
        .filter(Cohort::course_id.eq(course.id))
        .order_by(Cohort::name)
        .get()
        .await?;

    Ok(inertia::render(
        "social/LiveSessions",
        props! { course => course_summary(&course), sessions, cohorts },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Valid(form): Valid<LiveSessionForm>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    ensure_cohort(&course, form.cohort_id).await?;

    let session = create!(LiveSession {
        course_id: course.id,
        instructor_id: user.id,
        ..form
    })
    .await?;
    if session.recording_url.is_some() {
        community::notify_recording(&course, &session).await?;
    }
    crate::actions::lifecycle::live_session_scheduled(&session, &course).await?;

    inertia::flash("toast", "Live session scheduled.")?;

    Ok(redirect!(index, &course))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    course: Course,
    mut live_session: LiveSession,
    Valid(form): Valid<LiveSessionForm>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    session_in(&live_session, &course)?;
    ensure_cohort(&course, form.cohort_id).await?;

    let had_recording = live_session.recording_url.is_some();
    update!(live_session { ..form }).await?;
    if !had_recording && live_session.recording_url.is_some() {
        community::notify_recording(&course, &live_session).await?;
    }
    inertia::flash("toast", "Live session updated.")?;

    Ok(redirect!(index, &course))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    course: Course,
    live_session: LiveSession,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    session_in(&live_session, &course)?;

    live_session.delete().await?;
    inertia::flash("toast", "Live session deleted.")?;

    Ok(redirect!(index, &course))
}

async fn ensure_cohort(course: &Course, cohort_id: Option<i64>) -> laravel::Result<()> {
    let Some(cohort_id) = cohort_id else {
        return Ok(());
    };

    let belongs = Cohort::query()
        .filter(Cohort::id.eq(cohort_id) & Cohort::course_id.eq(course.id))
        .exists()
        .await?;

    if !belongs {
        invalid!(cohort_id => "Choose a cohort from this course.");
    }

    Ok(())
}
