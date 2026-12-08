use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::Serialize;

use super::{course_summary, participant, thread_in};
use crate::actions::social::{self, POST_HIDDEN};
use crate::actions::{community, groups};
use crate::http::handlers::scorm::packages::course_lessons;
use crate::models::{Cohort, CohortMembership, Course, DiscussionThread, User};
use crate::support::social::markdown;

#[laravel::input]
#[validate(authenticated)]
pub struct NewThread {
    #[validate(required, max_length(200))]
    title: String,
    #[validate(required, max_length(20000))]
    body: String,
    lesson_id: Option<i64>,
    cohort_id: Option<i64>,
    group_id: Option<i64>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct ThreadSettings {
    #[serde(default)]
    pinned: bool,
    #[serde(default)]
    locked: bool,
}

#[laravel::query]
pub struct ThreadFilters {
    lesson: Option<i64>,
    cohort: Option<i64>,
    group: Option<i64>,
    #[validate(max_length(200))]
    q: Option<String>,
}

#[derive(Serialize, db::FromRow)]
struct ThreadRow {
    id: i64,
    title: String,
    pinned: bool,
    locked: bool,
    lesson_id: Option<i64>,
    lesson_title: Option<String>,
    cohort_id: Option<i64>,
    cohort_name: Option<String>,
    group_id: Option<i64>,
    group_name: Option<String>,
    author_name: String,
    replies: i64,
    answered: bool,
    unread: i64,
    following: bool,
    last_post_at: Option<Timestamp>,
    created_at: Timestamp,
}

#[derive(db::FromRow)]
struct PostRow {
    id: i64,
    parent_id: Option<i64>,
    author_id: i64,
    author_name: String,
    body: String,
    status: String,
    is_answer: bool,
    created_at: Timestamp,
    updated_at: Timestamp,
}

#[derive(Serialize)]
struct PostView {
    id: i64,
    parent_id: Option<i64>,
    author_id: i64,
    author_name: String,
    html: Option<String>,
    body: Option<String>,
    hidden: bool,
    is_answer: bool,
    unread: bool,
    created_at: Timestamp,
    edited: bool,
    can_edit: bool,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Query(filters): Query<ThreadFilters>,
) -> laravel::Result<Page> {
    let membership = participant(&user, &course).await?;
    let scope = groups::discussion_scope(&user, &course, membership.manager).await?;
    let course_id = course.id;
    let user_id = user.id;
    let manager = membership.manager;
    let lesson = filters.lesson;
    let cohort = filters.cohort;
    let group = filters.group.filter(|id| scope.can_read(Some(*id)));
    let all_groups = scope.readable.is_none();
    let readable_groups = scope.readable_ids();
    let search = filters
        .q
        .as_deref()
        .map(str::trim)
        .filter(|q| !q.is_empty())
        .map(|q| format!("%{}%", q.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")));

    let threads = db::query!(
        "SELECT t.id, t.title, t.pinned, t.locked, t.lesson_id, l.title AS lesson_title,
                t.cohort_id, co.name AS cohort_name, t.group_id, cg.name AS group_name, u.name AS author_name,
                GREATEST(COUNT(p.id) - 1, 0) AS replies,
                COALESCE(BOOL_OR(p.is_answer), false) AS answered,
                COUNT(p.id) FILTER (WHERE p.author_id <> {user_id} AND (r.last_read_at IS NULL OR p.created_at > r.last_read_at)) AS unread,
                EXISTS (SELECT 1 FROM discussion_subscriptions ds WHERE ds.discussion_thread_id = t.id AND ds.user_id = {user_id}) AS following,
                t.last_post_at, t.created_at
         FROM discussion_threads t
         JOIN users u ON u.id = t.author_id
         LEFT JOIN lessons l ON l.id = t.lesson_id
         LEFT JOIN cohorts co ON co.id = t.cohort_id
         LEFT JOIN course_groups cg ON cg.id = t.group_id
         LEFT JOIN discussion_reads r ON r.discussion_thread_id = t.id AND r.user_id = {user_id}
         LEFT JOIN discussion_posts p ON p.discussion_thread_id = t.id AND p.status = 'visible'
         WHERE t.course_id = {course_id}
           AND ({lesson}::bigint IS NULL OR t.lesson_id = {lesson})
           AND ({cohort}::bigint IS NULL OR t.cohort_id = {cohort})
           AND ({group}::bigint IS NULL OR t.group_id = {group})
           AND ({all_groups} OR t.group_id IS NULL OR t.group_id IN ({...readable_groups}))
           AND (t.cohort_id IS NULL OR {manager}
                OR EXISTS (SELECT 1 FROM cohort_memberships m WHERE m.cohort_id = t.cohort_id AND m.user_id = {user_id}))
           AND ({search}::text IS NULL OR t.title ILIKE {search} OR EXISTS (
                SELECT 1 FROM discussion_posts sp WHERE sp.discussion_thread_id = t.id AND sp.status = 'visible' AND sp.body ILIKE {search}))
         GROUP BY t.id, l.title, co.name, cg.name, u.name, r.last_read_at
         ORDER BY t.pinned DESC, COALESCE(t.last_post_at, t.created_at) DESC, t.id DESC
         LIMIT 100"
    )
    .select_as::<ThreadRow>()
    .await?;

    Ok(inertia::render(
        "social/Discussions",
        props! {
            course => course_summary(&course),
            threads,
            lessons => course_lessons(course.id).await?,
            cohorts => postable_cohorts(&course, &user, membership.manager).await?,
            lesson_filter => lesson,
            cohort_filter => cohort,
            group_filter => group,
            group_scope => &scope,
            search => filters.q.clone().unwrap_or_default(),
            membership,
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Valid(form): Valid<NewThread>,
) -> laravel::Result<Redirect> {
    let membership = participant(&user, &course).await?;

    if let Some(lesson_id) = form.lesson_id {
        let course_id = course.id;
        let belongs = db::query!(
            "SELECT COUNT(*) FROM lessons l JOIN course_sections s ON s.id = l.section_id
             WHERE l.id = {lesson_id} AND s.course_id = {course_id}"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0)
            > 0;

        if !belongs {
            invalid!(lesson_id => "Choose a lesson from this course.");
        }
    }

    if let Some(cohort_id) = form.cohort_id {
        let allowed = postable_cohorts(&course, &user, membership.manager)
            .await?
            .iter()
            .any(|cohort| cohort["id"] == cohort_id);
        if !allowed {
            invalid!(cohort_id => "Choose a cohort you belong to.");
        }
    }

    let scope = groups::discussion_scope(&user, &course, membership.manager).await?;
    let group_id = match form.group_id {
        Some(id) if scope.can_post(Some(id)) && scope.choices.iter().any(|group| group["id"] == id) => Some(id),
        Some(_) => invalid!(group_id => "Choose a group you belong to."),
        None if scope.can_post(None) => None,
        None => match scope.postable.as_deref() {
            Some([only]) => Some(*only),
            Some([]) => invalid!(group_id => "You need to be in a group to start a discussion here."),
            _ => invalid!(group_id => "Choose which of your groups to post in."),
        },
    };

    let thread = social::start_thread(&course, &user, &form.title, &form.body, form.lesson_id, form.cohort_id).await?;
    let thread = if group_id.is_some() {
        let mut thread = thread;
        laravel::model::update!(thread { group_id }).await?;
        thread
    } else {
        thread
    };
    community::follow(&thread, user.id).await?;
    let opening = crate::models::DiscussionPost::query()
        .filter(crate::models::DiscussionPost::discussion_thread_id.eq(thread.id))
        .first_or_fail()
        .await?;
    community::notify_post(&course, &thread, &opening, &user).await?;

    Ok(redirect!(show, &course, &thread))
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    course: Course,
    discussion_thread: DiscussionThread,
) -> laravel::Result<Page> {
    let membership = participant(&user, &course).await?;
    thread_in(&discussion_thread, &course)?;
    laravel::abort_unless(community::can_see(&discussion_thread, &user, membership).await?, 404)?;
    let scope = groups::discussion_scope(&user, &course, membership.manager).await?;
    laravel::abort_unless(scope.can_read(discussion_thread.group_id), 404)?;

    let last_read = community::last_read(&discussion_thread, user.id).await?;
    community::mark_read(&discussion_thread, user.id).await?;
    let following = community::is_following(&discussion_thread, user.id).await?;
    let thread_id = discussion_thread.id;
    let rows = db::query!(
        "SELECT p.id, p.parent_id, p.author_id, u.name AS author_name, p.body, p.status, p.is_answer, p.created_at, p.updated_at
         FROM discussion_posts p JOIN users u ON u.id = p.author_id
         WHERE p.discussion_thread_id = {thread_id}
         ORDER BY p.created_at, p.id"
    )
    .select_as::<PostRow>()
    .await?;

    let posts: Vec<PostView> = rows
        .into_iter()
        .map(|row| {
            let hidden = row.status == POST_HIDDEN;
            let visible = !hidden || membership.manager;

            PostView {
                id: row.id,
                parent_id: row.parent_id,
                author_id: row.author_id,
                author_name: row.author_name,
                html: visible.then(|| markdown(&row.body)),
                can_edit: social::is_editable(row.author_id, &row.status, row.created_at, &discussion_thread, &user),
                body: (row.author_id == user.id && !hidden).then_some(row.body),
                hidden,
                is_answer: row.is_answer,
                unread: row.author_id != user.id && last_read.is_none_or(|read| row.created_at > read),
                created_at: row.created_at,
                edited: row.updated_at > row.created_at,
            }
        })
        .collect();

    Ok(inertia::render(
        "social/Thread",
        props! {
            course => course_summary(&course),
            thread => &discussion_thread,
            posts,
            membership,
            can_reply => social::can_post_in(&discussion_thread, membership) && scope.can_post(discussion_thread.group_id),
            group_name => match discussion_thread.group_id {
                Some(id) => crate::models::CourseGroup::find(id).await?.map(|group| group.name),
                None => None,
            },
            can_mark_answer => social::can_mark_answer(&discussion_thread, &user, membership),
            current_user_id => user.id,
            following,
            cohort_name => match discussion_thread.cohort_id {
                Some(id) => Cohort::find(id).await?.map(|cohort| cohort.name),
                None => None,
            },
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    course: Course,
    mut discussion_thread: DiscussionThread,
    Valid(form): Valid<ThreadSettings>,
) -> laravel::Result<Redirect> {
    super::authorize_manage(&user, &course).await?;
    thread_in(&discussion_thread, &course)?;

    update!(discussion_thread {
        pinned: form.pinned,
        locked: form.locked,
    })
    .await?;

    inertia::flash("toast", "Thread settings saved.")?;

    Ok(redirect!(show, &course, &discussion_thread))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    course: Course,
    discussion_thread: DiscussionThread,
) -> laravel::Result<Redirect> {
    super::authorize_manage(&user, &course).await?;
    thread_in(&discussion_thread, &course)?;

    discussion_thread.delete().await?;
    inertia::flash("toast", "Thread deleted.")?;

    Ok(redirect!(index, &course))
}

/// Cohorts the user may start a thread in: every course cohort for staff, their own for learners.
async fn postable_cohorts(course: &Course, user: &User, manager: bool) -> laravel::Result<Vec<serde_json::Value>> {
    let mut cohorts = Cohort::query().filter(Cohort::course_id.eq(course.id));
    if !manager {
        let mine = CohortMembership::query()
            .filter(CohortMembership::user_id.eq(user.id))
            .pluck(CohortMembership::cohort_id)
            .await?;
        cohorts = cohorts.filter(Cohort::id.is_in(mine));
    }

    Ok(cohorts
        .order_by(Cohort::name.asc())
        .get()
        .await?
        .into_iter()
        .map(|cohort| serde_json::json!({ "id": cohort.id, "name": cohort.name }))
        .collect())
}
