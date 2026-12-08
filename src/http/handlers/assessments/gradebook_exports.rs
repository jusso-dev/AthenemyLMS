use laravel::http::Download;
use laravel::prelude::*;
use laravel::stream::try_stream;

use super::authorize_manage;
use super::gradebook::GradebookFilters;
use crate::actions::assessments::gradebook::{self, Learners};
use crate::models::{Course, User};

const CHUNK: u64 = 200;

/// Streams the gradebook as CSV a page of learners at a time, so large classes never load at once.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Query(filters): Query<GradebookFilters>,
) -> laravel::Result<Download> {
    authorize_manage(&user, &course).await?;

    let name = format!("{}-gradebook.csv", course.slug);
    let weighting = filters.weighting;
    let rows = try_stream! {
        let mut offset = 0;
        loop {
            let book = gradebook::for_course(&course, weighting, Learners::Page { offset, limit: CHUNK }).await?;
            if offset == 0 {
                yield gradebook::csv_header(&book);
            }
            yield gradebook::csv_rows(&book);
            offset += CHUNK;
            if offset >= book.total {
                break;
            }
        }
    };

    Ok(Download::try_stream::<_, String, laravel::Error>(name, rows).content_type("text/csv; charset=utf-8"))
}
