// Handlers for the `analytics` slice.
pub mod course_report_exports;
pub mod course_reports;
pub mod overview;

use laravel::prelude::*;

use crate::models::{Course, CoursePolicy, User};

async fn authorize_manage(user: &User, course: &Course) -> laravel::Result<()> {
    laravel::abort_unless(user.can(CoursePolicy::manage, course).await?, 404)
}
