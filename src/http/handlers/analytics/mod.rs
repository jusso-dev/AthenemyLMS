// Handlers for the `analytics` slice.
pub mod course_report_exports;
pub mod course_reports;
pub mod overview;

use laravel::prelude::*;

use crate::models::{Course, CoursePolicy, OrganizationMembership, User};

/// Course managers, plus organisation members whose role grants `reports.view`.
async fn authorize_manage(user: &User, course: &Course) -> laravel::Result<()> {
    if user.can(CoursePolicy::manage, course).await? {
        return Ok(());
    }
    let can_view_reports = match course.organization_id {
        Some(organization_id) => {
            OrganizationMembership::has_capability(organization_id, user.id, "reports.view").await?
        }
        None => false,
    };

    laravel::abort_unless(can_view_reports, 404)
}
