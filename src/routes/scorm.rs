use laravel::auth::Authenticate;
use laravel::http::middleware::LimitUploads;
use laravel::prelude::*;

use crate::http::handlers::scorm::{content, learner_packages, packages, session_commits, sessions};

/// Routes owned by the `scorm` slice. Registered on the `web` group in `src/app.rs`.
pub fn routes(route: &mut Router) {
    route.middleware(Authenticate).group(|route| {
        route.get("/dashboard/courses/{course}/packages", packages::index);
        route
            .post("/dashboard/courses/{course}/packages", packages::store)
            .middleware(LimitUploads::megabytes(21));
        route.put(
            "/dashboard/courses/{course}/packages/{external_package}",
            packages::update,
        );
        route.delete(
            "/dashboard/courses/{course}/packages/{external_package}",
            packages::destroy,
        );

        route.get("/learn/{course}/packages", learner_packages::index);
        route.get("/learn/{course}/packages/{external_package}", learner_packages::show);
        route.post("/learn/{course}/packages/{external_package}/sessions", sessions::store);

        route.post("/scorm/sessions/{token}/commit", session_commits::store);
    });
}

/// Package assets load inside an opaque-origin sandbox without cookies, so they run outside the
/// `web` group and authenticate with the launch token alone.
pub fn content_routes(route: &mut Router) {
    route.get("/scorm/content/{token}/{*path}", content::show);
}
