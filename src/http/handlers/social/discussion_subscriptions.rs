use laravel::inertia;
use laravel::prelude::*;

use super::{discussions, participant, thread_in};
use crate::actions::community;
use crate::models::{Course, DiscussionThread, User};

/// Follows a thread so replies arrive as notifications.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    discussion_thread: DiscussionThread,
) -> laravel::Result<Redirect> {
    let membership = participant(&user, &course).await?;
    thread_in(&discussion_thread, &course)?;
    laravel::abort_unless(community::can_see(&discussion_thread, &user, membership).await?, 404)?;

    community::follow(&discussion_thread, user.id).await?;

    inertia::flash("toast", "You'll be notified about new replies.")?;
    Ok(redirect!(discussions::show, &course, &discussion_thread))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    course: Course,
    discussion_thread: DiscussionThread,
) -> laravel::Result<Redirect> {
    participant(&user, &course).await?;
    thread_in(&discussion_thread, &course)?;

    community::unfollow(&discussion_thread, user.id).await?;

    inertia::flash("toast", "You've unfollowed this thread.")?;
    Ok(redirect!(discussions::show, &course, &discussion_thread))
}
