use laravel::auth::Authenticate;
use laravel::prelude::*;

use crate::http::handlers::catalog::{categories, certificates, courses, enrollments};

/// Routes owned by the `catalog` slice. Registered on the `web` group in `src/app.rs`.
pub fn routes(route: &mut Router) {
    route.get("/courses", courses::index);
    route.get("/courses/{course}", courses::show);
    route.inertia("/about", "catalog/About");
    route.inertia("/pricing", "catalog/Pricing");
    route.get("/certificates/verify", certificates::index);
    route.get("/certificates/{number}", certificates::show);

    route.middleware(Authenticate).group(|route| {
        route.post("/courses/{course}/enrollment", enrollments::store);

        route.get("/dashboard/courses/categories", categories::index);
        route.post("/dashboard/courses/categories", categories::store);
        route.put("/dashboard/courses/categories/{course_category}", categories::update);
        route.delete("/dashboard/courses/categories/{course_category}", categories::destroy);
    });
}
