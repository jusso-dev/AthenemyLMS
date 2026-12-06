use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use super::authorize_manage;
use super::course_assessments::course_summary;
use crate::actions::assessments::gradebook::{self, Weighting};
use crate::models::{Course, User};

#[laravel::query]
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

    let gradebook = gradebook::for_course(&course, filters.weighting, None).await?;

    Ok(inertia::render(
        "assessments/Gradebook",
        props! {
            course => course_summary(&course),
            weighting => filters.weighting,
            columns => gradebook.columns,
            rows => gradebook.rows,
        },
    ))
}
