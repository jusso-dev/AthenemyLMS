use laravel::http::Download;
use laravel::prelude::*;

use super::{participant, session_in};
use crate::http::handlers::social::learner_live_sessions::visible_sessions;
use crate::models::{Course, LiveSession, User};
use crate::support::social::{CalendarEvent, end_of, ics};

/// Downloads a single live session as an iCalendar file.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    course: Course,
    live_session: LiveSession,
) -> laravel::Result<Download> {
    let membership = participant(&user, &course).await?;
    session_in(&live_session, &course)?;

    let visible = visible_sessions(course.id, user.id, membership.manager)
        .await?
        .iter()
        .any(|session| session.id == live_session.id);
    laravel::abort_unless(visible, 404)?;

    let event = CalendarEvent {
        uid: format!("live-session-{}@athenemy", live_session.id),
        title: live_session.title.clone(),
        starts_at: live_session.starts_at,
        ends_at: end_of(live_session.starts_at, live_session.duration_minutes),
        url: Some(live_session.provider_url.clone()),
        description: Some(format!("{} — join at {}", course.title, live_session.provider_url)),
    };

    Ok(Download::new(
        format!("live-session-{}.ics", live_session.id),
        ics(&course.title, &[event]),
    )
    .content_type("text/calendar; charset=utf-8"))
}
