use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::developer::api;
use crate::support::developer::api::authenticate;

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route.get("/v1/openapi.json", api::openapi_document);

    route.prefix("/v1").middleware(authenticate).group(|route| {
        route.get("/me", api::me);

        route.get("/courses", api::courses_index);
        route.get("/courses/{course}", api::courses_show);

        route.get("/enrollments", api::enrollments_index);
        route.post("/enrollments", api::enrollments_store);
        route.delete("/enrollments/{enrollment}", api::enrollments_destroy);

        route.get("/progress", api::progress_show);

        route.get("/certificates", api::certificates_index);
        route.get("/certificates/{number}/verify", api::certificates_verify);

        route.get("/portal", api::portal_show);

        route.get("/webhook-endpoints", api::webhooks_index);
        route.post("/webhook-endpoints", api::webhooks_store);
        route.get("/webhook-endpoints/{endpoint}", api::webhooks_show);
        route.put("/webhook-endpoints/{endpoint}", api::webhooks_update);
        route.delete("/webhook-endpoints/{endpoint}", api::webhooks_destroy);

        route.fallback(async || laravel::abort(404));
    });

    route.fallback(async || laravel::abort(404));
}
