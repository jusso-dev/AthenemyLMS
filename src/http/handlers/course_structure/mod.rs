//! Teacher tools for the course structure engine: the unified activity outline, activity
//! settings (completion, restrict access, group mode), course completion criteria, the activity
//! completion report, and groups.

pub mod activities;
pub mod activity_settings;
pub mod completion_criteria;
pub mod completion_marks;
pub mod completion_report;
pub mod group_imports;
pub mod group_members;
pub mod groupings;
pub mod groups;
pub mod section_restrictions;

use laravel::prelude::*;

use crate::models::{Course, CourseAuthoringPolicy, CourseModule, CourseSection, User};

pub(crate) async fn authorize(user: &User, course: &Course) -> laravel::Result<()> {
    user.authorize(CourseAuthoringPolicy::manage, course).await?;
    Ok(())
}

pub(crate) async fn authorize_request(request: &Request) -> laravel::Result<bool> {
    let Some(user) = request.user::<User>().await? else {
        return Ok(false);
    };
    let course: Course = request.model("course").await?;
    authorize(&user, &course).await?;

    Ok(true)
}

pub(crate) fn module_in(module: &CourseModule, course: &Course) -> laravel::Result<()> {
    laravel::abort_unless(module.course_id == course.id, 404)
}

pub(crate) fn section_in(section: &CourseSection, course: &Course) -> laravel::Result<()> {
    laravel::abort_unless(section.course_id == course.id, 404)
}

pub(crate) fn course_summary(course: &Course) -> serde_json::Value {
    serde_json::json!({
        "id": course.id,
        "title": course.title,
        "slug": course.slug,
        "status": course.status,
        "format": course.format,
        "group_mode": course.group_mode,
        "group_mode_forced": course.group_mode_forced,
        "starts_at": course.starts_at,
    })
}
