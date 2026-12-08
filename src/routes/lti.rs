use laravel::auth::Authenticate;
use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;

use crate::http::handlers::lti::{
    authorizations, deep_links, grade_services, jwks, launches, links, memberships, platform_keys, tokens, tools,
};

/// Browser-facing LTI routes: tool registry, course activities, launches and OIDC auth.
pub fn routes(route: &mut Router) {
    route.middleware(Authenticate).group(|route| {
        route.get("/dashboard/admin/lti-tools", tools::index);
        route.post("/dashboard/admin/lti-tools", tools::store);
        route.delete("/dashboard/admin/lti-tools/{lti_tool}", tools::destroy);
        route.post("/dashboard/admin/lti-keys", platform_keys::store);

        route.get("/dashboard/courses/{course}/lti", links::index);
        route.post("/dashboard/courses/{course}/lti", links::store);
        route.delete("/dashboard/courses/{course}/lti/{lti_link}", links::destroy);
        route.post("/dashboard/courses/{course}/lti/deep-links", deep_links::store);

        route.get("/learn/{course}/tools", links::learner_index);
        route.get("/learn/{course}/tools/{lti_link}", links::learner_show);
        route.post("/learn/{course}/tools/{lti_link}/launch", launches::store);

        route.get("/lti/authorize", authorizations::show);
        route
            .post("/lti/deep-linking/{hint}", deep_links::update)
            .without_middleware::<PreventRequestForgery>();
    });
}

/// Machine-to-machine LTI endpoints: no session, no CSRF; tools authenticate with signed JWTs
/// and bearer tokens.
pub fn service_routes(route: &mut Router) {
    route.get("/.well-known/jwks.json", jwks::show);
    route.post("/lti/token", tokens::store);
    route.get("/lti/ags/{course_id}/lineitems", grade_services::index);
    route.post("/lti/ags/{course_id}/lineitems", grade_services::store);
    route.get("/lti/ags/{course_id}/lineitems/{line_item_id}", grade_services::show);
    route.post(
        "/lti/ags/{course_id}/lineitems/{line_item_id}/scores",
        grade_services::scores,
    );
    route.get(
        "/lti/ags/{course_id}/lineitems/{line_item_id}/results",
        grade_services::results,
    );
    route.get("/lti/nrps/{course_id}/memberships", memberships::index);
}
