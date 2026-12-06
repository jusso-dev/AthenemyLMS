use laravel::http::Download;
use laravel::prelude::*;

use crate::actions::authoring::transfer;
use crate::models::{Course, CourseAuthoringPolicy, User};

pub async fn show(Authenticated(user): Authenticated<User>, course: Course) -> laravel::Result<Download> {
    user.authorize(CourseAuthoringPolicy::manage, &course).await?;

    let export = transfer::export(&course).await?;
    let body = serde_json::to_string_pretty(&export)?;

    Ok(Download::new(format!("{}.athenemy-course.json", course.slug), body))
}
