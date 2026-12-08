use laravel::auth::Authenticate;
use laravel::prelude::*;

use crate::http::handlers::badges::{assertions, awards, badge_classes, course_badges, my_badges, public, revocations};
use crate::http::handlers::competencies::{
    course_competencies, exports, framework_competencies, frameworks, imports, ratings,
};
use crate::http::handlers::learning_plans::{
    comments, plan_statuses, plans, review_requests, template_assignments, templates,
};
use crate::http::middleware::require_two_factor;

/// Badges, competency frameworks, and learning plans. Registered on the `web` group in `src/app.rs`.
pub fn routes(route: &mut Router) {
    route.get("/badges/assertions/{key}", assertions::show);
    route.get("/badges/assertions/{badge_award}/image", assertions::image);
    route.get("/badges/assertions/{badge_award}/credential", assertions::credential);
    route.get("/badges/issuer", public::site_issuer);
    route.get("/badges/issuers/{slug}", public::issuer);
    route.get("/badges/{uuid}", public::class);
    route.get("/badges/{uuid}/image", public::image);

    route.middleware(Authenticate).group(|route| {
        route.get("/dashboard/my-badges", my_badges::index);
        route.get("/dashboard/my-badges/{badge_award}", my_badges::show);

        route.get("/dashboard/learning-plans", plans::index);
        route.get("/dashboard/learning-plans/{learning_plan}", plans::show);
        route.post(
            "/dashboard/learning-plans/{learning_plan}/review-request",
            review_requests::store,
        );
        route.post("/dashboard/learning-plans/{learning_plan}/comments", comments::store);

        route.middleware(require_two_factor).group(|route| {
            route.get("/dashboard/badges", badge_classes::index);
            route.post("/dashboard/badges", badge_classes::store);
            route.get("/dashboard/badges/{badge_class}", badge_classes::show);
            route.put("/dashboard/badges/{badge_class}", badge_classes::update);
            route.delete("/dashboard/badges/{badge_class}", badge_classes::destroy);
            route.post("/dashboard/badges/{badge_class}/awards", awards::store);
            route.post("/dashboard/badge-awards/{badge_award}/revocation", revocations::store);

            route.get("/dashboard/courses/{course}/badges", course_badges::index);
            route.post("/dashboard/courses/{course}/badges", course_badges::store);

            route.get("/dashboard/courses/{course}/competencies", course_competencies::index);
            route.post("/dashboard/courses/{course}/competencies", course_competencies::store);
            route.delete(
                "/dashboard/courses/{course}/competencies/{competency}",
                course_competencies::destroy,
            );
            route.post(
                "/dashboard/courses/{course}/competency-activities",
                course_competencies::store_activity,
            );
            route.delete(
                "/dashboard/courses/{course}/competency-activities/{link}",
                course_competencies::destroy_activity,
            );
            route.post("/dashboard/courses/{course}/competency-ratings", ratings::store);

            route.get("/dashboard/competencies", frameworks::index);
            route.post("/dashboard/competencies", frameworks::store);
            route.post("/dashboard/competencies/import", imports::store);
            route.get("/dashboard/competencies/{competency_framework}", frameworks::show);
            route.put("/dashboard/competencies/{competency_framework}", frameworks::update);
            route.delete("/dashboard/competencies/{competency_framework}", frameworks::destroy);
            route.get("/dashboard/competencies/{competency_framework}/export", exports::show);
            route.post(
                "/dashboard/competencies/{competency_framework}/competencies",
                framework_competencies::store,
            );
            route.put(
                "/dashboard/competencies/{competency_framework}/competencies/{competency}",
                framework_competencies::update,
            );
            route.delete(
                "/dashboard/competencies/{competency_framework}/competencies/{competency}",
                framework_competencies::destroy,
            );

            route.get("/dashboard/learning-plans/templates", templates::index);
            route.post("/dashboard/learning-plans/templates", templates::store);
            route.get(
                "/dashboard/learning-plans/templates/{learning_plan_template}",
                templates::show,
            );
            route.put(
                "/dashboard/learning-plans/templates/{learning_plan_template}",
                templates::update,
            );
            route.delete(
                "/dashboard/learning-plans/templates/{learning_plan_template}",
                templates::destroy,
            );
            route.post(
                "/dashboard/learning-plans/templates/{learning_plan_template}/assignments",
                template_assignments::store,
            );
            route.post("/dashboard/plans", plans::store);
            route.put("/dashboard/learning-plans/{learning_plan}", plans::update);
            route.post("/dashboard/learning-plans/{learning_plan}/status", plan_statuses::store);
            route.post(
                "/dashboard/learning-plans/{learning_plan}/ratings",
                ratings::store_for_plan,
            );
        });
    });
}
