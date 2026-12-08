use laravel::inertia::{self, Page, props};

use crate::models::{Course, CourseStatus, CourseVisibility};

pub async fn show() -> laravel::Result<Page> {
    let featured = Course::query()
        .filter(Course::status.eq(CourseStatus::Published) & Course::visibility.eq(CourseVisibility::Public))
        .with(Course::instructor)
        .latest(Course::published_at)
        .limit(6)
        .get()
        .await?;

    Ok(inertia::render("Home", props! { featured }))
}
