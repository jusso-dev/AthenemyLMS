use laravel::inertia::{self, Page, props};
use laravel::pagination::{self, Paginator};
use laravel::prelude::*;
use serde::Serialize;

use super::authorize_manage;
use super::course_assessments::course_summary;
use crate::actions::assessments::gradebook::{self, Learners, Weighting};
use crate::models::{Course, GradeCategory, User};

pub const PER_PAGE: u64 = 50;

#[laravel::query]
#[derive(Serialize)]
pub struct GradebookFilters {
    #[default]
    pub weighting: Weighting,
    pub group: Option<i64>,
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Query(filters): Query<GradebookFilters>,
) -> laravel::Result<Page> {
    authorize_manage(&user, &course).await?;

    let page = pagination::current_page();
    let mode = crate::actions::groups::GroupMode::parse(&course.group_mode);
    let visible_groups = crate::actions::groups::visible_groups(&user, &course, mode).await?;
    let directory = crate::actions::groups::Directory::load(course.id).await?;
    let group_choices: Vec<serde_json::Value> = directory
        .groups
        .iter()
        .filter(|group| visible_groups.as_ref().is_none_or(|ids| ids.contains(&group.id)))
        .map(|group| serde_json::json!({ "id": group.id, "name": group.name }))
        .collect();
    let selected: Option<Vec<i64>> = match (filters.group, &visible_groups) {
        (Some(group), Some(ids)) if !ids.contains(&group) => Some(Vec::new()),
        (Some(group), _) => Some(vec![group]),
        (None, ids) => ids.clone(),
    };
    let book = gradebook::for_course_in_groups(
        &course,
        filters.weighting,
        Learners::Page {
            offset: (page - 1) * PER_PAGE,
            limit: PER_PAGE,
        },
        selected.as_deref(),
    )
    .await?;
    let defined_categories = GradeCategory::query()
        .filter(GradeCategory::course_id.eq(course.id))
        .order_by(GradeCategory::position.asc())
        .order_by(GradeCategory::id.asc())
        .get()
        .await?;

    let history_count = crate::models::GradeHistory::query()
        .filter(crate::models::GradeHistory::course_id.eq(course.id))
        .count()
        .await?;

    Ok(inertia::render(
        "assessments/Gradebook",
        props! {
            course => course_summary(&course),
            history_count,
            weighting => filters.weighting,
            columns => book.columns,
            categories => book.categories,
            letters => book.letters,
            defined_categories,
            groups => group_choices,
            group_filter => filters.group,
            rows => Paginator::new(book.rows, book.total, PER_PAGE, page).appends(&filters),
        },
    ))
}
