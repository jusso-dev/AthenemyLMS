use laravel::auth::Authenticate;
use laravel::prelude::*;

use crate::http::handlers::learning::{certificates, courses, lesson_completions, lessons, my_courses};

/// Routes owned by the `learning` slice. Registered on the `web` group in `src/app.rs`.
pub fn routes(route: &mut Router) {
    route.get("/learn/{course}/lessons/{lesson}", lessons::show);

    route.middleware(Authenticate).group(|route| {
        route.get("/dashboard/my-courses", my_courses::index);
        route.get("/learn/{course}", courses::show);
        route.post("/learn/{course}/lessons/{lesson}/completion", lesson_completions::store);
        route.get("/learn/{course}/certificate", certificates::show);
        route.get("/learn/{course}/certificate/pdf", certificates::download);
    });
}
