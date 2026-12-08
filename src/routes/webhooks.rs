use laravel::prelude::*;

use crate::http::handlers::commerce::webhooks;

/// Signed provider callbacks: no session, no CSRF, no prefix.
pub fn routes(route: &mut Router) {
    route.post("/webhooks/stripe", webhooks::store);
}
