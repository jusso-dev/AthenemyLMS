use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::developer::{
    api, api_achievements as achievements, api_activities as activities, api_resources as resources, course_outlines,
};
use crate::support::developer::api::authenticate;

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route.get("/v1/openapi.json", api::openapi_document);

    route.prefix("/v1").middleware(authenticate).group(|route| {
        route.get("/me", api::me);

        route.get("/courses", api::courses_index);
        route.get("/courses/{course}", api::courses_show);
        route.get("/courses/{course}/outline", course_outlines::show);
        route.get("/courses/{course}/activities", activities::index);
        route.get("/activities/{activity}/glossary-entries", activities::glossary_entries);
        route.get("/activities/{activity}/choice-results", activities::choice_results);

        route.get("/enrollments", api::enrollments_index);
        route.post("/enrollments", api::enrollments_store);
        route.delete("/enrollments/{enrollment}", api::enrollments_destroy);

        route.get("/progress", api::progress_show);

        route.get("/certificates", api::certificates_index);
        route.get("/certificates/{number}/verify", api::certificates_verify);

        route.get("/portal", api::portal_show);

        route.get("/members", resources::members_index);
        route.patch("/members/{member}", resources::members_update);
        route.delete("/members/{member}", resources::members_destroy);
        route.get("/invitations", resources::invitations_index);
        route.post("/invitations", resources::invitations_store);

        route.get("/assessments", resources::assessments_index);
        route.get("/assessments/{assessment}", resources::assessments_show);
        route.get("/assessments/{assessment}/submissions", resources::submissions_index);

        route.get("/analytics/organization", resources::analytics_organization);
        route.get("/analytics/courses/{course}", resources::analytics_course);

        route.get("/cohorts", resources::cohorts_index);
        route.get("/live-sessions", resources::live_sessions_index);
        route.get("/categories", resources::categories_index);
        route.get("/lti-tools", resources::lti_tools_index);

        route.get("/users/{id}/badges", achievements::user_badges);
        route.get("/competency-frameworks", achievements::frameworks_index);
        route.get("/learning-plans", achievements::plans_index);

        route.get("/webhook-endpoints", api::webhooks_index);
        route.post("/webhook-endpoints", api::webhooks_store);
        route.get("/webhook-endpoints/{endpoint}", api::webhooks_show);
        route.put("/webhook-endpoints/{endpoint}", api::webhooks_update);
        route.delete("/webhook-endpoints/{endpoint}", api::webhooks_destroy);

        route.fallback(async || laravel::abort(404));
    });

    route.fallback(async || laravel::abort(404));
}
