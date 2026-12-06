pub mod billing;
pub mod billing_portal;
pub mod bundle_checkouts;
pub mod checkout_cancellations;
pub mod checkouts;
pub mod manage;
pub mod simulated_payments;
pub mod simulated_subscriptions;
pub mod subscription_checkouts;
pub mod subscription_settings;
pub mod upsells;
pub mod webhooks;

use laravel::inertia::{self, HttpResponse};
use laravel::prelude::*;

use crate::actions::commerce::affiliates;
use crate::actions::commerce::checkout::{self, Extras, Outcome, Product, Quote};
use crate::models::{Affiliate, Enrollment, User};

/// The affiliate the buyer arrived through (cookie set by the `?ref=` middleware), for this seller.
pub(crate) async fn referrer(
    request: &Request,
    user: &User,
    organization_id: Option<i64>,
) -> laravel::Result<Option<Affiliate>> {
    affiliates::referrer(request.cookie(affiliates::COOKIE), organization_id, user).await
}

/// Starts checkout for a product and sends the learner wherever payment continues.
pub(crate) async fn begin(
    user: &User,
    product: &Product,
    quote: &Quote,
    extras: &Extras,
) -> laravel::Result<HttpResponse> {
    match checkout::start(user, product, quote, extras).await? {
        Outcome::Stripe(url) => inertia::location(url),
        Outcome::Simulated(payment) => inertia::location(format!("/checkout/simulate/{}", payment.id)),
        Outcome::Fulfilled(payment) => inertia::location(format!("/checkout/success?payment={}", payment.id)),
    }
}

pub(crate) async fn owns_all(user: &User, product: &Product) -> laravel::Result<bool> {
    for course in product.courses().await? {
        if !Enrollment::has_access(user.id, course.id).await? {
            return Ok(false);
        }
    }

    Ok(true)
}
