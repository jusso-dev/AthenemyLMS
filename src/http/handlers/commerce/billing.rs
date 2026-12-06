use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::actions::commerce::checkout::Product;
use crate::config::stripe::Stripe;
use crate::models::{Payment, PaymentStatus, User};

#[derive(Serialize)]
struct PurchaseRow {
    id: i64,
    product: String,
    status: PaymentStatus,
    amount_cents: i32,
    refunded_amount_cents: i32,
    currency: String,
    created_at: laravel::time::Timestamp,
}

pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let payments = Payment::query()
        .filter(Payment::user_id.eq(user.id) & Payment::status.ne(PaymentStatus::Pending))
        .order_by(Payment::created_at.desc())
        .limit(50)
        .get()
        .await?;

    let mut purchases = Vec::with_capacity(payments.len());
    for payment in payments {
        purchases.push(PurchaseRow {
            id: payment.id,
            product: Product::for_payment(&payment).await?.title().to_owned(),
            status: payment.status,
            amount_cents: payment.amount_cents,
            refunded_amount_cents: payment.refunded_amount_cents,
            currency: payment.currency.clone(),
            created_at: payment.created_at,
        });
    }

    Ok(inertia::render(
        "commerce/Billing",
        props! {
            purchases,
            portal_available => laravel::config().section::<Stripe>().secret_key().is_some(),
        },
    ))
}
