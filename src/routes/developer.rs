use laravel::auth::Authenticate;
use laravel::prelude::*;

use crate::http::handlers::developer::{self, api_keys, api_logs, deliveries, docs, webhook_endpoints};
use crate::http::middleware::require_two_factor;

/// Routes owned by the `developer` slice. Registered on the `web` group in `src/app.rs`.
pub fn routes(route: &mut Router) {
    route
        .prefix("/dashboard/developer")
        .middleware((Authenticate, require_two_factor))
        .group(|route| {
            route.get("/", developer::show);
            route.get("/docs", docs::show);
            route.get("/api-logs", api_logs::index);

            route.post("/api-keys", api_keys::store);
            route.delete("/api-keys/{key}", api_keys::destroy);

            route.post("/webhooks", webhook_endpoints::store);
            route.get("/webhooks/{endpoint}", webhook_endpoints::show);
            route.put("/webhooks/{endpoint}", webhook_endpoints::update);
            route.delete("/webhooks/{endpoint}", webhook_endpoints::destroy);
            route.post("/webhooks/{endpoint}/test", webhook_endpoints::test);

            route.post("/deliveries/{delivery}/replay", deliveries::replay);
        });
}
