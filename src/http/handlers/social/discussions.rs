use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::Serialize;

use super::{course_summary, participant, thread_in};
use crate::actions::social::{self, POST_HIDDEN};
use crate::http::handlers::scorm::packages::course_lessons;
use crate::models::{Course, DiscussionThread, User};
use crate::support::social::markdown;

#[laravel::input]
#[validate(authenticated)]
pub struct NewThread {
    #[validate(required, max_length(200))]
    title: String,
    #[validate(required, max_length(20000))]
    body: String,
    lesson_id: Option<i64>,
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
}

#[derive(Serialize, db::FromRow)]
struct ThreadRow {
    id: i64,
    title: String,
    pinned: bool,
    locked: bool,
    lesson_id: Option<i64>,
    lesson_title: Option<String>,
    author_name: String,
    replies: i64,
    answered: bool,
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
    let course_id = course.id;
    let lesson = filters.lesson;

    let threads = db::query!(
        "SELECT t.id, t.title, t.pinned, t.locked, t.lesson_id, l.title AS lesson_title, u.name AS author_name,
                GREATEST(COUNT(p.id) - 1, 0) AS replies,
                COALESCE(BOOL_OR(p.is_answer), false) AS answered,
                t.last_post_at, t.created_at
         FROM discussion_threads t
         JOIN users u ON u.id = t.author_id
         LEFT JOIN lessons l ON l.id = t.lesson_id
         LEFT JOIN discussion_posts p ON p.discussion_thread_id = t.id AND p.status = 'visible'
         WHERE t.course_id = {course_id} AND ({lesson}::bigint IS NULL OR t.lesson_id = {lesson})
         GROUP BY t.id, l.title, u.name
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
            lesson_filter => lesson,
            membership,
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Valid(form): Valid<NewThread>,
) -> laravel::Result<Redirect> {
    participant(&user, &course).await?;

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

    let thread = social::start_thread(&course, &user, &form.title, &form.body, form.lesson_id).await?;

    Ok(redirect!(show, &course, &thread))
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    course: Course,
    discussion_thread: DiscussionThread,
) -> laravel::Result<Page> {
    let membership = participant(&user, &course).await?;
    thread_in(&discussion_thread, &course)?;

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
            can_reply => social::can_post_in(&discussion_thread, membership),
            can_mark_answer => social::can_mark_answer(&discussion_thread, &user, membership),
            current_user_id => user.id,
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
