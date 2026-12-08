use laravel::auth::Authenticate;
use laravel::prelude::*;

use crate::http::handlers::commerce::manage::{affiliates, bundles, coupons, funnels, plans, refunds};
use crate::http::handlers::commerce::{
    billing, billing_portal, bundle_checkouts, checkout_cancellations, checkouts, manage, simulated_payments,
    simulated_subscriptions, subscription_checkouts, subscription_settings, upsells,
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
        route.post("/checkout/{payment}/cancellation", checkout_cancellations::store);
        route.post("/checkout/{payment}/upsell", upsells::store);

        route.get("/subscriptions/success", subscription_checkouts::success);
        route.get("/subscriptions/{plan}", subscription_checkouts::show);
        route.post("/subscriptions/{plan}", subscription_checkouts::store);
        route.get("/subscriptions/simulate/{subscription}", simulated_subscriptions::show);
        route.post("/subscriptions/simulate/{subscription}", simulated_subscriptions::store);
        route.delete(
            "/subscriptions/simulate/{subscription}",
            simulated_subscriptions::destroy,
        );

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
            route.post("/dashboard/commerce/plans", plans::store);
            route.put("/dashboard/commerce/plans/{plan}", plans::update);
            route.post("/dashboard/commerce/affiliates", affiliates::store);
            route.put("/dashboard/commerce/affiliates/{affiliate}", affiliates::update);
            route.put("/dashboard/commerce/funnels", funnels::update);
            route.put("/dashboard/commerce/email-settings", subscription_settings::update);
        });
    });
}
