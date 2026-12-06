use laravel::auth::Authenticate;
use laravel::prelude::*;

use crate::http::handlers::learning::{
    activity_completions, activity_links, activity_pages, certificates, course_completions, courses,
    lesson_completions, lesson_media, lessons, my_courses,
};

/// Routes owned by the `learning` slice. Registered on the `web` group in `src/app.rs`.
pub fn routes(route: &mut Router) {
    route.get("/learn/{course}/lessons/{lesson}", lessons::show);
    route.get("/learn/{course}/lessons/{lesson}/video", lesson_media::video);
    route.get(
        "/learn/{course}/lessons/{lesson}/resources/{lesson_resource}",
        lesson_media::resource,
    );

    route.middleware(Authenticate).group(|route| {
        route.get("/dashboard/my-courses", my_courses::index);
        route.get("/learn/{course}", courses::show);
        route.post("/learn/{course}/lessons/{lesson}/completion", lesson_completions::store);
        route.get("/learn/{course}/pages/{page}", activity_pages::show);
        route.get("/learn/{course}/links/{link}", activity_links::show);
        route.post(
            "/learn/{course}/activities/{course_module}/completion",
            activity_completions::store,
        );
        route.delete(
            "/learn/{course}/activities/{course_module}/completion",
            activity_completions::destroy,
        );
        route.post("/learn/{course}/completion", course_completions::store);
        route.get("/learn/{course}/certificate", certificates::show);
        route.get("/learn/{course}/certificate/pdf", certificates::download);
    });
}
