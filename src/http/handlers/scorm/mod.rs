// Handlers for the `scorm` slice.
pub mod content;
pub mod learner_packages;
pub mod packages;
pub mod session_commits;
pub mod sessions;

use laravel::prelude::*;

use crate::models::{Course, CoursePolicy, ExternalPackage, User};

async fn authorize_manage(user: &User, course: &Course) -> laravel::Result<()> {
    laravel::abort_unless(user.can(CoursePolicy::manage, course).await?, 404)
}

fn ensure_belongs(package: &ExternalPackage, course: &Course) -> laravel::Result<()> {
    laravel::abort_unless(package.course_id == course.id, 404)
}
