use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;

use super::{discussions, participant, thread_in};
use crate::actions::{community, social};
use crate::models::{Course, DiscussionPost, DiscussionThread, User};

#[laravel::input]
#[validate(authenticated)]
pub struct NewReply {
    #[validate(required, max_length(20000))]
    body: String,
    parent_id: Option<i64>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct EditPost {
    #[validate(required, max_length(20000))]
    body: String,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    mut discussion_thread: DiscussionThread,
    Valid(form): Valid<NewReply>,
) -> laravel::Result<Redirect> {
    let membership = participant(&user, &course).await?;
    thread_in(&discussion_thread, &course)?;
    laravel::abort_unless(community::can_see(&discussion_thread, &user, membership).await?, 404)?;
    laravel::abort_unless(social::can_post_in(&discussion_thread, membership), 403)?;
    let scope = crate::actions::groups::discussion_scope(&user, &course, membership.manager).await?;
    laravel::abort_unless(scope.can_read(discussion_thread.group_id), 404)?;
    laravel::abort_unless(scope.can_post(discussion_thread.group_id), 403)?;

    let parent = match form.parent_id {
        Some(id) => Some(
            DiscussionPost::query()
                .filter(DiscussionPost::id.eq(id) & DiscussionPost::discussion_thread_id.eq(discussion_thread.id))
                .first()
                .await?
                .or_abort(404)?,
        ),
        None => None,
    };

    let post = social::reply(&mut discussion_thread, &user, &form.body, parent.as_ref()).await?;
    community::notify_post(&course, &discussion_thread, &post, &user).await?;
    community::follow(&discussion_thread, user.id).await?;
    community::mark_read(&discussion_thread, user.id).await?;

    Ok(redirect!(discussions::show, &course, &discussion_thread))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    course: Course,
    discussion_thread: DiscussionThread,
    mut discussion_post: DiscussionPost,
    Valid(form): Valid<EditPost>,
) -> laravel::Result<Redirect> {
    let membership = participant(&user, &course).await?;
    thread_in(&discussion_thread, &course)?;
    laravel::abort_unless(community::can_see(&discussion_thread, &user, membership).await?, 404)?;
    laravel::abort_unless(discussion_post.discussion_thread_id == discussion_thread.id, 404)?;
    laravel::abort_unless(social::can_edit(&discussion_post, &discussion_thread, &user), 403)?;

    update!(discussion_post { body: form.body }).await?;
    inertia::flash("toast", "Post updated.")?;

    Ok(redirect!(discussions::show, &course, &discussion_thread))
}
