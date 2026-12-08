use laravel::auth::Authenticate;
use laravel::http::middleware::LimitUploads;
use laravel::prelude::*;

use crate::http::handlers::authoring::{
    course_archives, course_assignments, course_duplicates, course_exports, course_imports, course_publications,
    courses, curriculum, lesson_previews, lesson_resources, lesson_video_uploads, lesson_videos, lessons, library,
    participants, presentation_imports, progress_resets, sections, template_adoptions, template_resets,
};

/// Routes owned by the `authoring` slice. Registered on the `web` group in `src/app.rs`.
pub fn routes(route: &mut Router) {
    route.prefix("/dashboard").middleware(Authenticate).group(|route| {
        route.get("/library", library::index);
        route.post("/library/{course_template}/adoptions", template_adoptions::store);

        route.get("/courses", courses::index);
        route.get("/courses/create", courses::create);
        route.post("/courses", courses::store);
        route.get("/courses/import", course_imports::create);
        route.post("/courses/import", course_imports::store);
        route
            .post("/courses/import/presentation", presentation_imports::store)
            .middleware(LimitUploads::megabytes(
                presentation_imports::MAX_PRESENTATION_MEGABYTES + 1,
            ));
        route.get("/courses/{course}/edit", courses::edit);
        route.put("/courses/{course}", courses::update);
        route.delete("/courses/{course}", courses::destroy);

        route.post("/courses/{course}/publication", course_publications::store);
        route.delete("/courses/{course}/publication", course_publications::destroy);
        route.post("/courses/{course}/archive", course_archives::store);
        route.delete("/courses/{course}/archive", course_archives::destroy);
        route.post("/courses/{course}/duplicates", course_duplicates::store);
        route.get("/courses/{course}/export", course_exports::show);

        route.get("/courses/{course}/curriculum", curriculum::show);
        route.put("/courses/{course}/curriculum", curriculum::update);
        route.post("/courses/{course}/sections", sections::store);
        route.put("/courses/{course}/sections/{course_section}", sections::update);
        route.delete("/courses/{course}/sections/{course_section}", sections::destroy);

        route.post("/courses/{course}/lessons", lessons::store);
        route.get("/courses/{course}/lessons/{lesson}/edit", lessons::edit);
        route.put("/courses/{course}/lessons/{lesson}", lessons::update);
        route.delete("/courses/{course}/lessons/{lesson}", lessons::destroy);
        route
            .post("/courses/{course}/lessons/{lesson}/video", lesson_videos::update)
            .middleware(LimitUploads::megabytes(lesson_videos::MAX_VIDEO_MEGABYTES + 1));
        route.delete("/courses/{course}/lessons/{lesson}/video", lesson_videos::destroy);
        route.post(
            "/courses/{course}/lessons/{lesson}/video/uploads",
            lesson_video_uploads::store,
        );
        route.post("/courses/{course}/lesson-previews", lesson_previews::store);
        route
            .post("/courses/{course}/lessons/{lesson}/resources", lesson_resources::store)
            .middleware(LimitUploads::megabytes(51));
        route.delete(
            "/courses/{course}/lessons/{lesson}/resources/{lesson_resource}",
            lesson_resources::destroy,
        );

        route.get("/courses/{course}/participants", participants::index);
        route.post("/courses/{course}/participants", participants::store);
        route.put("/courses/{course}/participants/{enrollment}", participants::update);
        route.post(
            "/courses/{course}/participants/{enrollment}/progress-reset",
            progress_resets::store,
        );

        route.put("/courses/{course}/assignment", course_assignments::update);
        route.get("/courses/{course}/template-reset", template_resets::show);
        route.post("/courses/{course}/template-reset", template_resets::store);
    });
}
