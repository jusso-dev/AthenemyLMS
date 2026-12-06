use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::actions::commerce::checkout::{self, Product};
use crate::actions::commerce::payments;
use crate::http::handlers::commerce::checkouts::retry_url;
use crate::models::{Payment, PaymentStatus, User};

pub async fn show(Authenticated(user): Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Page> {
    let payment = pending_payment(&user, id).await?;
    let product = Product::for_payment(&payment).await?;

    Ok(inertia::render(
        "commerce/SimulatedPayment",
        props! {
            payment => json!({
                "id": payment.id,
                "amount_cents": payment.amount_cents,
                "currency": payment.currency,
                "product": product.title(),
            }),
            cancel_url => format!("/checkout/cancel?payment={}", payment.id),
            retry_url => retry_url(&payment).await?,
        },
    ))
}

pub async fn store(Authenticated(user): Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    let payment = pending_payment(&user, id).await?;

    payments::fulfil(
        payment.id,
        Some(format!("{}{}", checkout::SIMULATED_INTENT_PREFIX, payment.id)),
        json!({ "type": "simulated.payment" }),
    )
    .await?;

    Ok(Redirect::to(format!("/checkout/success?payment={}", payment.id)))
}

async fn pending_payment(user: &User, id: i64) -> laravel::Result<Payment> {
    laravel::abort_unless(checkout::simulated_payments_enabled(), 404)?;

    let payment = Payment::query()
        .filter(Payment::id.eq(id) & Payment::user_id.eq(user.id))
        .first()
        .await?
        .or_abort(404)?;
    laravel::abort_unless(payment.status == PaymentStatus::Pending, 404)?;

    Ok(payment)
}
