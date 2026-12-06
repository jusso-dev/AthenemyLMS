use laravel::http::Download;
use laravel::prelude::*;

use super::authorize_manage;
use super::gradebook::GradebookFilters;
use crate::actions::assessments::gradebook;
use crate::models::{Course, User};

pub async fn show(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Query(filters): Query<GradebookFilters>,
) -> laravel::Result<Download> {
    authorize_manage(&user, &course).await?;

    let gradebook = gradebook::for_course(&course, filters.weighting, None).await?;

    Ok(Download::new(
        format!("{}-gradebook.csv", course.slug),
        gradebook::to_csv(&gradebook),
    ))
}
