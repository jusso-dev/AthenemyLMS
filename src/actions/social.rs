use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde::Serialize;
use serde_json::json;

use crate::actions::events::{self, NewEvent};
use crate::models::{
    Cohort, CohortMembership, Course, CoursePolicy, DiscussionPost, DiscussionThread, Enrollment, User,
};

pub const EDIT_WINDOW_MINUTES: i64 = 30;
pub const POST_VISIBLE: &str = "visible";
pub const POST_HIDDEN: &str = "hidden";

/// How the current user relates to a course's community spaces.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Membership {
    pub learner: bool,
    pub manager: bool,
}

impl Membership {
    pub async fn of(user: &User, course: &Course) -> laravel::Result<Self> {
        Ok(Self {
            learner: Enrollment::has_access(user.id, course.id).await?,
            manager: user.can(CoursePolicy::manage, course).await?,
        })
    }

    pub fn can_participate(self) -> bool {
        self.learner || self.manager
    }
}

pub fn can_post_in(thread: &DiscussionThread, membership: Membership) -> bool {
    membership.can_participate() && (!thread.locked || membership.manager)
}

pub fn can_edit(post: &DiscussionPost, thread: &DiscussionThread, user: &User) -> bool {
    is_editable(post.author_id, &post.status, post.created_at, thread, user)
}

pub fn is_editable(
    author_id: i64,
    status: &str,
    created_at: Timestamp,
    thread: &DiscussionThread,
    user: &User,
) -> bool {
    author_id == user.id
        && !thread.locked
        && status == POST_VISIBLE
        && created_at.plus(EDIT_WINDOW_MINUTES.minutes()) > laravel::now().timestamp()
}

pub fn can_mark_answer(thread: &DiscussionThread, user: &User, membership: Membership) -> bool {
    membership.manager || (thread.author_id == user.id && membership.learner)
}

pub async fn start_thread(
    course: &Course,
    author: &User,
    title: &str,
    body: &str,
    lesson_id: Option<i64>,
    cohort_id: Option<i64>,
) -> laravel::Result<DiscussionThread> {
    db::transaction(async |_| {
        let thread = create!(DiscussionThread {
            course_id: course.id,
            lesson_id,
            cohort_id,
            author_id: author.id,
            title,
            last_post_at: laravel::now(),
        })
        .await?;

        create!(DiscussionPost {
            discussion_thread_id: thread.id,
            author_id: author.id,
            body,
        })
        .await?;

        Ok(thread)
    })
    .await
}

/// Adds a reply. Replies nest one level: replying to a reply attaches to its top-level parent.
pub async fn reply(
    thread: &mut DiscussionThread,
    author: &User,
    body: &str,
    parent: Option<&DiscussionPost>,
) -> laravel::Result<DiscussionPost> {
    let parent_id = parent.map(|parent| parent.parent_id.unwrap_or(parent.id));

    let post = create!(DiscussionPost {
        discussion_thread_id: thread.id,
        author_id: author.id,
        parent_id,
        body,
    })
    .await?;

    update!(thread {
        last_post_at: laravel::now()
    })
    .await?;

    let recipient = match parent {
        Some(parent) => Some(parent.author_id),
        None => Some(thread.author_id),
    }
    .filter(|recipient| *recipient != author.id);
    if let Some(recipient) = recipient {
        let course = Course::find_or_fail(thread.course_id).await?;
        events::record(NewEvent {
            kind: "discussion.replied",
            organization_id: course.organization_id,
            user_id: Some(recipient),
            course_id: Some(course.id),
            payload: json!({
                "thread": { "id": thread.id, "title": thread.title },
                "post_id": post.id,
                "author": { "id": author.id, "name": author.name },
                "course": { "id": course.id, "title": course.title, "slug": course.slug },
            }),
            idempotency_key: Some(format!("discussion.replied:{}", post.id)),
        })
        .await?;
    }

    Ok(post)
}

/// Marks a single reply as the accepted answer, clearing any previous answer in the thread.
pub async fn mark_answer(post: &mut DiscussionPost, accepted: bool) -> laravel::Result<()> {
    let thread_id = post.discussion_thread_id;

    db::transaction(async |_| {
        if accepted {
            update!(DiscussionPost::query().filter(DiscussionPost::discussion_thread_id.eq(thread_id)) {
                is_answer: false,
            })
            .await?;
        }

        update!(post { is_answer: accepted }).await?;

        Ok(())
    })
    .await
}

pub enum MemberOutcome {
    Added,
    AlreadyMember,
    Full,
    NotEnrolled,
}

/// Adds an enrolled learner to a cohort, holding a row lock so concurrent adds can't overfill it.
pub async fn add_member(cohort: &Cohort, user_id: i64) -> laravel::Result<MemberOutcome> {
    if !Enrollment::has_access(user_id, cohort.course_id).await? {
        return Ok(MemberOutcome::NotEnrolled);
    }

    let cohort_id = cohort.id;

    db::transaction(async |tx| {
        let capacity: Option<i32> = db::query!(tx, "SELECT capacity FROM cohorts WHERE id = {cohort_id} FOR UPDATE")
            .scalar::<Option<i32>>()
            .await?
            .flatten();

        let exists = CohortMembership::query()
            .filter(CohortMembership::cohort_id.eq(cohort_id) & CohortMembership::user_id.eq(user_id))
            .exists()
            .await?;

        if exists {
            return Ok(MemberOutcome::AlreadyMember);
        }

        if let Some(capacity) = capacity {
            let members = CohortMembership::query()
                .filter(CohortMembership::cohort_id.eq(cohort_id))
                .count()
                .await?;

            if members >= capacity.max(0) as u64 {
                return Ok(MemberOutcome::Full);
            }
        }

        create!(CohortMembership { cohort_id, user_id }).await?;

        Ok(MemberOutcome::Added)
    })
    .await
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct CalendarItem {
    pub kind: String,
    pub id: i64,
    pub title: String,
    pub starts_at: Timestamp,
    pub ends_at: Timestamp,
    pub course_title: String,
    pub course_slug: String,
    pub url: Option<String>,
}

/// Everything on a user's calendar between two instants: live sessions they can attend or run,
/// assessment close dates, and enrolment due dates.
pub async fn calendar(user_id: i64, from: Timestamp, to: Timestamp) -> laravel::Result<Vec<CalendarItem>> {
    db::query!(
        "SELECT 'live_session' AS kind, ls.id, ls.title, ls.starts_at,
                ls.starts_at + make_interval(mins => ls.duration_minutes) AS ends_at,
                c.title AS course_title, c.slug AS course_slug, ls.provider_url AS url
         FROM live_sessions ls
         JOIN courses c ON c.id = ls.course_id
         WHERE ls.status <> 'cancelled' AND ls.starts_at >= {from} AND ls.starts_at < {to}
           AND (
             c.instructor_id = {user_id}
             OR ls.instructor_id = {user_id}
             OR (
               EXISTS (SELECT 1 FROM enrollments e WHERE e.course_id = c.id AND e.user_id = {user_id} AND e.status IN ('active', 'completed'))
               AND (ls.cohort_id IS NULL OR EXISTS (SELECT 1 FROM cohort_memberships cm WHERE cm.cohort_id = ls.cohort_id AND cm.user_id = {user_id}))
             )
           )
         UNION ALL
         SELECT 'assessment_due', a.id, a.title, a.closes_at, a.closes_at, c.title, c.slug, NULL
         FROM assessments a
         JOIN courses c ON c.id = a.course_id
         JOIN enrollments e ON e.course_id = c.id AND e.user_id = {user_id} AND e.status = 'active'
         WHERE a.closes_at >= {from} AND a.closes_at < {to}
         UNION ALL
         SELECT 'enrollment_due', e.id, c.title, e.due_at, e.due_at, c.title, c.slug, NULL
         FROM enrollments e
         JOIN courses c ON c.id = e.course_id
         WHERE e.user_id = {user_id} AND e.status = 'active' AND e.due_at >= {from} AND e.due_at < {to}
         ORDER BY starts_at, kind, id"
    )
    .select_as::<CalendarItem>()
    .await
}
