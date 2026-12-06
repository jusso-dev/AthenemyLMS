use laravel::auth::Authenticate;
use laravel::http::middleware::ValidateSignature;
use laravel::prelude::*;

use crate::http::handlers::social::{
    calendar, calendar_feeds, cohort_members, cohorts, discussion_answers, discussion_moderation, discussion_posts,
    discussions, learner_live_sessions, live_session_ics, live_sessions,
};

/// Routes owned by the `social` slice. Registered on the `web` group in `src/app.rs`.
pub fn routes(route: &mut Router) {
    route.middleware(Authenticate).group(|route| {
        route.prefix("/learn/{course}").group(|route| {
            route.get("/discussions", discussions::index);
            route.post("/discussions", discussions::store);
            route.get("/discussions/{discussion_thread}", discussions::show);
            route.put("/discussions/{discussion_thread}", discussions::update);
            route.delete("/discussions/{discussion_thread}", discussions::destroy);
            route.post("/discussions/{discussion_thread}/posts", discussion_posts::store);
            route.put(
                "/discussions/{discussion_thread}/posts/{discussion_post}",
                discussion_posts::update,
            );
            route.post(
                "/discussions/{discussion_thread}/posts/{discussion_post}/answer",
                discussion_answers::store,
            );
            route.delete(
                "/discussions/{discussion_thread}/posts/{discussion_post}/answer",
                discussion_answers::destroy,
            );
            route.post(
                "/discussions/{discussion_thread}/posts/{discussion_post}/hidden",
                discussion_moderation::store,
            );
            route.delete(
                "/discussions/{discussion_thread}/posts/{discussion_post}/hidden",
                discussion_moderation::destroy,
            );

            route.get("/live-sessions", learner_live_sessions::index);
            route.get("/live-sessions/{live_session}/ics", live_session_ics::show);
        });

        route.prefix("/dashboard/courses/{course}").group(|route| {
            route.get("/cohorts", cohorts::index);
            route.post("/cohorts", cohorts::store);
            route.put("/cohorts/{cohort}", cohorts::update);
            route.delete("/cohorts/{cohort}", cohorts::destroy);
            route.post("/cohorts/{cohort}/members", cohort_members::store);
            route.delete("/cohorts/{cohort}/members/{member}", cohort_members::destroy);

            route.get("/live-sessions", live_sessions::index);
            route.post("/live-sessions", live_sessions::store);
            route.put("/live-sessions/{live_session}", live_sessions::update);
            route.delete("/live-sessions/{live_session}", live_sessions::destroy);
        });

        route.get("/dashboard/calendar", calendar::show);
    });

    route
        .get("/calendar/{user}/feed.ics", calendar_feeds::show)
        .middleware(ValidateSignature);
}
