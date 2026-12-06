pub mod billing;
pub mod billing_portal;
pub mod bundle_checkouts;
pub mod checkouts;
pub mod manage;
pub mod simulated_payments;
pub mod webhooks;

use laravel::inertia::{self, HttpResponse};

use crate::actions::commerce::checkout::{self, Outcome, Product, Quote};
use crate::models::{Enrollment, User};

/// Starts checkout for a product and sends the learner wherever payment continues.
pub(crate) async fn begin(user: &User, product: &Product, quote: &Quote) -> laravel::Result<HttpResponse> {
    match checkout::start(user, product, quote).await? {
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
