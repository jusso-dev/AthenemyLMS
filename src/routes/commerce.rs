use laravel::auth::Authenticate;
use laravel::prelude::*;

use crate::http::handlers::commerce::manage::{bundles, coupons, refunds};
use crate::http::handlers::commerce::{
    billing, billing_portal, bundle_checkouts, checkouts, manage, simulated_payments,
};
use crate::http::middleware::require_two_factor;

/// Routes owned by the `commerce` slice. Registered on the `web` group in `src/app.rs`.
pub fn routes(route: &mut Router) {
    route.middleware(Authenticate).group(|route| {
        route.get("/courses/{course}/checkout", checkouts::show);
        route.post("/courses/{course}/checkout", checkouts::store);
        route.get("/bundles/{organization}/{bundle}", bundle_checkouts::show);
        route.post("/bundles/{organization}/{bundle}", bundle_checkouts::store);
        route.get("/checkout/success", checkouts::success);
        route.get("/checkout/cancel", checkouts::cancel);
        route.get("/checkout/simulate/{payment}", simulated_payments::show);
        route.post("/checkout/simulate/{payment}", simulated_payments::store);

        route.get("/dashboard/billing", billing::show);
        route.post("/billing/portal", billing_portal::store);

        route.middleware(require_two_factor).group(|route| {
            route.get("/dashboard/commerce", manage::index);
            route.post("/dashboard/commerce/coupons", coupons::store);
            route.put("/dashboard/commerce/coupons/{coupon}", coupons::update);
            route.delete("/dashboard/commerce/coupons/{coupon}", coupons::destroy);
            route.post("/dashboard/commerce/bundles", bundles::store);
            route.put("/dashboard/commerce/bundles/{bundle}", bundles::update);
            route.delete("/dashboard/commerce/bundles/{bundle}", bundles::destroy);
            route.post("/dashboard/commerce/payments/{payment}/refunds", refunds::store);
        });
    });
}
