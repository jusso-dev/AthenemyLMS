use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use super::{authorize, course_summary};
use crate::actions::activities::completion::{self, Rule};
use crate::actions::activities::criteria::Criteria;
use crate::actions::activities::outline;
use crate::actions::groups::{self, GroupMode};
use crate::models::{Course, User};

#[laravel::query]
#[derive(Serialize)]
pub struct ReportFilters {
    pub group: Option<i64>,
}

#[derive(Serialize)]
struct Column {
    id: i64,
    title: String,
    kind: String,
    expected_at: Option<laravel::time::Timestamp>,
}

#[derive(Serialize)]
struct Row {
    user_id: i64,
    name: String,
    email: String,
    status: String,
    completed: Vec<Option<bool>>,
    done: usize,
}

/// Learners × activities with each learner's completion state, filterable by group. In
/// separate-groups mode, teachers without organisation-wide course rights see only their groups.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Query(filters): Query<ReportFilters>,
) -> laravel::Result<Page> {
    authorize(&user, &course).await?;

    let modules: Vec<_> = outline::modules(course.id)
        .await?
        .into_iter()
        .filter(|module| module.visible && Rule::of(module).is_tracked())
        .collect();
    let summaries = outline::summaries(course.id, &modules).await?;

    let visible = groups::visible_groups(&user, &course, GroupMode::parse(&course.group_mode)).await?;
    let directory = groups::Directory::load(course.id).await?;
    let group_choices: Vec<serde_json::Value> = directory
        .groups
        .iter()
        .filter(|group| visible.as_ref().is_none_or(|ids| ids.contains(&group.id)))
        .map(|group| serde_json::json!({ "id": group.id, "name": group.name }))
        .collect();
    let selected = filters
        .group
        .filter(|id| group_choices.iter().any(|group| group["id"] == *id));
    let restrict_to: Option<Vec<i64>> = match (selected, &visible) {
        (Some(group), _) => Some(directory.members_of(group)),
        (None, Some(ids)) => Some(groups::members_in(ids).await?),
        (None, None) => None,
    };

    let course_id = course.id;
    let learners = db::query!(
        "SELECT e.user_id, u.name, u.email, e.status FROM enrollments e JOIN users u ON u.id = e.user_id
         WHERE e.course_id = {course_id} AND e.status IN ('active', 'completed') AND e.role = 'student'
         ORDER BY lower(u.name), u.id
         LIMIT 500"
    )
    .select()
    .await?
    .into_iter()
    .map(|row| -> laravel::Result<(i64, String, String, String)> {
        Ok((
            row.try_get("user_id")?,
            row.try_get("name")?,
            row.try_get("email")?,
            row.try_get("status")?,
        ))
    })
    .collect::<laravel::Result<Vec<_>>>()?
    .into_iter()
    .filter(|(id, ..)| restrict_to.as_ref().is_none_or(|ids| ids.contains(id)))
    .collect::<Vec<_>>();

    let user_ids: Vec<i64> = learners.iter().map(|(id, ..)| *id).collect();
    let states = completion::states(course.id, &modules, &user_ids).await?;

    let columns: Vec<Column> = modules
        .iter()
        .map(|module| Column {
            id: module.id,
            title: summaries
                .get(&module.id)
                .map_or_else(|| module.kind.clone(), |summary| summary.title.clone()),
            kind: module.kind.clone(),
            expected_at: module.completion_expected_at,
        })
        .collect();
    let rows: Vec<Row> = learners
        .into_iter()
        .map(|(user_id, name, email, status)| {
            let completed: Vec<Option<bool>> = modules
                .iter()
                .map(|module| states.get(&(module.id, user_id)).map(|state| state.complete))
                .collect();
            Row {
                done: completed.iter().filter(|done| **done == Some(true)).count(),
                user_id,
                name,
                email,
                status,
                completed,
            }
        })
        .collect();

    Ok(inertia::render(
        "course_structure/CompletionReport",
        props! {
            course => course_summary(&course),
            columns,
            rows,
            groups => group_choices,
            filters,
            teacher_mark => Criteria::of(&course).is_some_and(|criteria| criteria.teacher_mark),
        },
    ))
}
