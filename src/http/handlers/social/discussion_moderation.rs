use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;

use super::{authorize_manage, discussions, thread_in};
use crate::actions::social::{POST_HIDDEN, POST_VISIBLE};
use crate::models::{Course, DiscussionPost, DiscussionThread, User};

/// Hides a post from learners (moderation); the content stays for teachers to review.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    discussion_thread: DiscussionThread,
    discussion_post: DiscussionPost,
) -> laravel::Result<Redirect> {
    moderate(user, course, discussion_thread, discussion_post, POST_HIDDEN).await
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    course: Course,
    discussion_thread: DiscussionThread,
    discussion_post: DiscussionPost,
) -> laravel::Result<Redirect> {
    moderate(user, course, discussion_thread, discussion_post, POST_VISIBLE).await
}

async fn moderate(
    user: User,
    course: Course,
    thread: DiscussionThread,
    mut post: DiscussionPost,
    status: &str,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    thread_in(&thread, &course)?;
    laravel::abort_unless(post.discussion_thread_id == thread.id, 404)?;

    let is_answer = post.is_answer && status == POST_VISIBLE;
    update!(post { status, is_answer }).await?;

    crate::actions::audit::log(
        course.organization_id,
        Some(user.id),
        if status == POST_HIDDEN {
            "discussion.post_hidden"
        } else {
            "discussion.post_restored"
        },
        "discussion_post",
        post.id,
        serde_json::json!({ "thread_id": thread.id }),
    )
    .await?;

    inertia::flash(
        "toast",
        if status == POST_HIDDEN {
            "Post hidden."
        } else {
            "Post restored."
        },
    )?;

    Ok(redirect!(discussions::show, &course, &thread))
}
