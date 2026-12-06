use laravel::prelude::*;

use super::{discussions, participant, thread_in};
use crate::actions::social;
use crate::models::{Course, DiscussionPost, DiscussionThread, User};

pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    discussion_thread: DiscussionThread,
    discussion_post: DiscussionPost,
) -> laravel::Result<Redirect> {
    mark(user, course, discussion_thread, discussion_post, true).await
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    course: Course,
    discussion_thread: DiscussionThread,
    discussion_post: DiscussionPost,
) -> laravel::Result<Redirect> {
    mark(user, course, discussion_thread, discussion_post, false).await
}

async fn mark(
    user: User,
    course: Course,
    thread: DiscussionThread,
    mut post: DiscussionPost,
    accepted: bool,
) -> laravel::Result<Redirect> {
    let membership = participant(&user, &course).await?;
    thread_in(&thread, &course)?;
    laravel::abort_unless(
        crate::actions::community::can_see(&thread, &user, membership).await?,
        404,
    )?;
    laravel::abort_unless(post.discussion_thread_id == thread.id, 404)?;
    laravel::abort_unless(social::can_mark_answer(&thread, &user, membership), 403)?;
    laravel::abort_if(post.status != social::POST_VISIBLE, 422)?;

    social::mark_answer(&mut post, accepted).await?;

    Ok(redirect!(discussions::show, &course, &thread))
}
