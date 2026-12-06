use laravel::auth::Authenticate;
use laravel::prelude::*;

use crate::http::handlers::analytics::{course_report_exports, course_reports, overview};

/// Routes owned by the `analytics` slice. Registered on the `web` group in `src/app.rs`.
pub fn routes(route: &mut Router) {
    route.middleware(Authenticate).group(|route| {
        route.get("/dashboard/analytics", overview::show);
        route.get("/dashboard/courses/{course}/reports", course_reports::show);
        route.get(
            "/dashboard/courses/{course}/reports/export",
            course_report_exports::show,
        );
    });
}
