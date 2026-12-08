use laravel::inertia::HttpResponse;
use laravel::prelude::*;

use crate::actions::commerce::checkout::{Extras, Product, Quote};
use crate::actions::commerce::funnels;
use crate::http::handlers::commerce::begin;
use crate::models::{Affiliate, Course, Payment, User};

/// Accepts the post-purchase upsell offered on a paid course order, at the funnel price.
pub async fn store(Authenticated(user): Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<HttpResponse> {
    let payment = Payment::query()
        .filter(Payment::id.eq(id) & Payment::user_id.eq(user.id))
        .first()
        .await?
        .or_abort(404)?;
    laravel::abort_if(payment.upsell_of_payment_id.is_some(), 404)?;
    let offer = funnels::upsell_offer(&payment, &user).await?.or_abort(404)?;

    let course = Course::find_or_fail(offer.course_id).await?;
    let quote = Quote {
        price_cents: offer.list_price_cents,
        discount_cents: offer.list_price_cents - offer.price_cents,
        amount_cents: offer.price_cents,
        currency: offer.currency.clone(),
        coupon_code: None,
        coupon_id: None,
    };
    let affiliate = match payment.affiliate_id {
        Some(id) => Affiliate::find(id).await?,
        None => None,
    };
    let extras = Extras {
        affiliate,
        upsell_of_payment_id: Some(payment.id),
        ..Extras::default()
    };

    begin(&user, &Product::Course(Box::new(course)), &quote, &extras).await
}
