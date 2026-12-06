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
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Query(filters): Query<GradebookFilters>,
) -> laravel::Result<Page> {
    authorize_manage(&user, &course).await?;

    let page = pagination::current_page();
    let book = gradebook::for_course(
        &course,
        filters.weighting,
        Learners::Page {
            offset: (page - 1) * PER_PAGE,
            limit: PER_PAGE,
        },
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
            rows => Paginator::new(book.rows, book.total, PER_PAGE, page).appends(&filters),
        },
    ))
}
