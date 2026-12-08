// Handlers for the `social` slice.
pub mod calendar;
pub mod calendar_feed_tokens;
pub mod calendar_feeds;
pub mod cohort_members;
pub mod cohorts;
pub mod discussion_answers;
pub mod discussion_moderation;
pub mod discussion_posts;
pub mod discussion_subscriptions;
pub mod discussions;
pub mod learner_live_sessions;
pub mod live_session_attendances;
pub mod live_session_ics;
pub mod live_session_joins;
pub mod live_sessions;

use laravel::prelude::*;

use crate::actions::social::Membership;
use crate::models::{Cohort, Course, CoursePolicy, DiscussionThread, LiveSession, User};

async fn authorize_manage(user: &User, course: &Course) -> laravel::Result<()> {
    laravel::abort_unless(user.can(CoursePolicy::manage, course).await?, 404)
}

async fn participant(user: &User, course: &Course) -> laravel::Result<Membership> {
    let membership = Membership::of(user, course).await?;
    laravel::abort_unless(membership.can_participate(), 404)?;

    Ok(membership)
}

fn course_summary(course: &Course) -> serde_json::Value {
    serde_json::json!({ "id": course.id, "title": course.title, "slug": course.slug })
}

fn thread_in(thread: &DiscussionThread, course: &Course) -> laravel::Result<()> {
    laravel::abort_unless(thread.course_id == course.id, 404)
}

fn cohort_in(cohort: &Cohort, course: &Course) -> laravel::Result<()> {
    laravel::abort_unless(cohort.course_id == course.id, 404)
}

fn session_in(session: &LiveSession, course: &Course) -> laravel::Result<()> {
    laravel::abort_unless(session.course_id == course.id, 404)
}
