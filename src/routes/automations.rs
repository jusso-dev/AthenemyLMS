use laravel::auth::Authenticate;
use laravel::http::middleware::{PreventRequestForgery, ValidateSignature};
use laravel::prelude::*;

use crate::http::handlers::automations::{
    self, notification_preferences, notifications, presets, recipe_tests, rules, runs,
};
use crate::http::middleware::require_two_factor;

/// Routes owned by the `automations` slice. Registered on the `web` group in `src/app.rs`.
pub fn routes(route: &mut Router) {
    route
        .get(
            "/notifications/unsubscribe/{user}/{category}",
            notification_preferences::unsubscribe,
        )
        .middleware(ValidateSignature);
    route
        .post(
            "/notifications/unsubscribe/{user}/{category}",
            notification_preferences::unsubscribe_post,
        )
        .middleware(ValidateSignature)
        .without_middleware::<PreventRequestForgery>();

    route.middleware(Authenticate).group(|route| {
        route.middleware(require_two_factor).group(|route| {
            route.get("/dashboard/automations", automations::show);
            route.post(
                "/dashboard/automations/organizations/{organization}/rules",
                rules::store,
            );
            route.put("/dashboard/automations/rules/{rule}", rules::update);
            route.post("/dashboard/automations/rules/{rule}/toggle", rules::toggle);
            route.delete("/dashboard/automations/rules/{rule}", rules::destroy);
            route.post(
                "/dashboard/automations/organizations/{organization}/presets",
                presets::store,
            );
            route.post("/dashboard/automations/rules/{rule}/test", recipe_tests::store);
            route.get("/dashboard/automations/runs", runs::index);
            route.get("/dashboard/automations/runs/{run}", runs::show);
            route.post("/dashboard/automations/runs/{run}/replay", runs::replay);
            route.get("/dashboard/automations/notifications", automations::notification_log);
        });

        route.get("/dashboard/notifications", notifications::index);
        route.get("/dashboard/notifications/preferences", notification_preferences::show);
        route.put("/dashboard/notifications/preferences", notification_preferences::update);
        route.patch("/dashboard/notifications/{notification}", notifications::update);
        route.delete("/dashboard/notifications", notifications::destroy);
    });
}
