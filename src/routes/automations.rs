use laravel::auth::Authenticate;
use laravel::prelude::*;

use crate::http::handlers::automations::{self, notifications, rules, runs};
use crate::http::middleware::require_two_factor;

/// Routes owned by the `automations` slice. Registered on the `web` group in `src/app.rs`.
pub fn routes(route: &mut Router) {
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
            route.post("/dashboard/automations/runs/{run}/replay", runs::replay);
        });

        route.get("/dashboard/notifications", notifications::index);
        route.patch("/dashboard/notifications/{notification}", notifications::update);
        route.delete("/dashboard/notifications", notifications::destroy);
    });
}
