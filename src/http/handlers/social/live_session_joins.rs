use laravel::prelude::*;

use super::{participant, session_in};
use crate::actions::community;
use crate::http::handlers::social::learner_live_sessions::visible_sessions;
use crate::models::{Course, LiveSession, User};

/// Records the learner's attendance, then sends them on to the provider's meeting link.
/// Records the learner's attendance, then sends them on to the provider's meeting link. A plain
/// link (not an Inertia visit) so it can open in a new tab and work from emails and calendars...
pub async fn show(
    Authenticated(user): Authenticated<User>,
    course: Course,
    live_session: LiveSession,
) -> laravel::Result<Redirect> {
    let membership = participant(&user, &course).await?;
    session_in(&live_session, &course)?;
    let visible = visible_sessions(course.id, user.id, membership.manager)
        .await?
        .iter()
        .any(|session| session.id == live_session.id);
    laravel::abort_unless(visible && live_session.status != "cancelled", 404)?;

    if membership.learner && !membership.manager {
        community::record_join(&live_session, user.id).await?;
    }

    Ok(Redirect::to(live_session.provider_url.as_str()))
}
