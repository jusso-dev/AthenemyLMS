use laravel::auth::Authenticate;
use laravel::http::middleware::LimitUploads;
use laravel::prelude::*;

use crate::http::handlers::collaboration::{
    activities, choices, database_entries, databases, feedback, glossaries, glossary_entries, h5p, wikis,
    workshop_setup, workshops,
};

/// Teacher setup and learner pages for the collaborative activities. Registered on the `web` group.
pub fn routes(route: &mut Router) {
    route.middleware(Authenticate).group(|route| {
        route
            .prefix("/dashboard/courses/{course}/collaboration")
            .group(|route| {
                route.get("/create", activities::create);
                route.post("/", activities::store);
                route.get("/{collaborative_activity}", activities::show);
                route.put("/{collaborative_activity}", activities::update);
                route.delete("/{collaborative_activity}", activities::destroy);
                route
                    .post("/{collaborative_activity}/package", activities::package)
                    .middleware(LimitUploads::megabytes(41));

                route.post("/{collaborative_activity}/criteria", workshop_setup::store_criterion);
                route.delete(
                    "/{collaborative_activity}/criteria/{workshop_criterion}",
                    workshop_setup::destroy_criterion,
                );
                route.put("/{collaborative_activity}/phase", workshop_setup::update_phase);
                route.post(
                    "/{collaborative_activity}/allocations",
                    workshop_setup::store_allocation,
                );
                route.post("/{collaborative_activity}/overrides", workshop_setup::store_override);
                route.post("/{collaborative_activity}/examples", workshop_setup::store_example);
                route.post("/{collaborative_activity}/grades", workshop_setup::store_grades);

                route.post("/{collaborative_activity}/categories", glossaries::store_category);
                route.get("/{collaborative_activity}/glossary-export", glossaries::export);
                route
                    .post("/{collaborative_activity}/glossary-import", glossaries::import)
                    .middleware(LimitUploads::megabytes(3));

                route.post("/{collaborative_activity}/options", choices::store_option);
                route.delete(
                    "/{collaborative_activity}/options/{choice_option}",
                    choices::destroy_option,
                );

                route.post("/{collaborative_activity}/questions", feedback::store_question);
                route.delete(
                    "/{collaborative_activity}/questions/{feedback_question}",
                    feedback::destroy_question,
                );
                route.get("/{collaborative_activity}/feedback-export", feedback::export);

                route.post("/{collaborative_activity}/fields", databases::store_field);
                route.delete(
                    "/{collaborative_activity}/fields/{database_field}",
                    databases::destroy_field,
                );
                route.get("/{collaborative_activity}/database-export", databases::export);
                route
                    .post("/{collaborative_activity}/database-import", databases::import)
                    .middleware(LimitUploads::megabytes(3));
            });

        route.prefix("/learn/{course}").group(|route| {
            route.get("/workshops/{collaborative_activity}", workshops::show);
            route.post(
                "/workshops/{collaborative_activity}/submission",
                workshops::store_submission,
            );
            route.get(
                "/workshops/{collaborative_activity}/assessments/{workshop_assessment}",
                workshops::edit_assessment,
            );
            route.put(
                "/workshops/{collaborative_activity}/assessments/{workshop_assessment}",
                workshops::update_assessment,
            );

            route.get("/glossaries/{collaborative_activity}", glossaries::show);
            route.post("/glossaries/{collaborative_activity}/entries", glossary_entries::store);
            route.put(
                "/glossaries/{collaborative_activity}/entries/{glossary_entry}",
                glossary_entries::update,
            );
            route.delete(
                "/glossaries/{collaborative_activity}/entries/{glossary_entry}",
                glossary_entries::destroy,
            );
            route.put(
                "/glossaries/{collaborative_activity}/entries/{glossary_entry}/approval",
                glossary_entries::approve,
            );
            route.post(
                "/glossaries/{collaborative_activity}/entries/{glossary_entry}/ratings",
                glossary_entries::rate,
            );
            route.post(
                "/glossaries/{collaborative_activity}/entries/{glossary_entry}/comments",
                glossary_entries::comment,
            );

            route.get("/wikis/{collaborative_activity}", wikis::show);
            route.get("/wikis/{collaborative_activity}/s/{wiki_subwiki}", wikis::show_subwiki);
            route.get("/wikis/{collaborative_activity}/s/{wiki_subwiki}/edit", wikis::edit);
            route.put(
                "/wikis/{collaborative_activity}/s/{wiki_subwiki}/pages/{wiki_page}",
                wikis::update,
            );
            route.delete(
                "/wikis/{collaborative_activity}/s/{wiki_subwiki}/pages/{wiki_page}/lock",
                wikis::destroy_lock,
            );
            route.get(
                "/wikis/{collaborative_activity}/s/{wiki_subwiki}/pages/{wiki_page}/history",
                wikis::history,
            );
            route.post(
                "/wikis/{collaborative_activity}/s/{wiki_subwiki}/pages/{wiki_page}/restore",
                wikis::restore,
            );

            route.get("/choices/{collaborative_activity}", choices::show);
            route.post("/choices/{collaborative_activity}/answers", choices::answer);
            route.delete("/choices/{collaborative_activity}/answers", choices::remove_answer);

            route.get("/feedback/{collaborative_activity}", feedback::show);
            route.post("/feedback/{collaborative_activity}/responses", feedback::store);

            route.get("/databases/{collaborative_activity}", databases::show);
            route
                .post("/databases/{collaborative_activity}/entries", database_entries::store)
                .middleware(LimitUploads::megabytes(21));
            route.delete(
                "/databases/{collaborative_activity}/entries/{database_entry}",
                database_entries::destroy,
            );
            route.put(
                "/databases/{collaborative_activity}/entries/{database_entry}/approval",
                database_entries::approve,
            );
            route.post(
                "/databases/{collaborative_activity}/entries/{database_entry}/ratings",
                database_entries::rate,
            );
            route.post(
                "/databases/{collaborative_activity}/entries/{database_entry}/comments",
                database_entries::comment,
            );
            route.get(
                "/databases/{collaborative_activity}/entries/{database_entry}/files/{database_field}",
                database_entries::file,
            );

            route.get("/h5p/{collaborative_activity}", h5p::show);
            route.post("/h5p/{collaborative_activity}/sessions", h5p::launch);
            route.post("/h5p/{collaborative_activity}/statements", h5p::statement);
        });
    });
}

/// The H5P player and package files load inside an opaque-origin sandbox without cookies, so they
/// run outside the `web` group and authenticate with the session token alone.
pub fn content_routes(route: &mut Router) {
    route.get("/h5p/play/{token}/{*path}", h5p::content);
    route.get("/h5p/player/{*path}", h5p::player);
}
