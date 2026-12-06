use laravel::config::Section;
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::actions::audit;
use crate::actions::commerce::checkout::{self, Product};
use crate::actions::commerce::{reversals, stripe};
use crate::config::stripe::Stripe;
use crate::http::handlers::commerce::manage::coupons::back;
use crate::http::handlers::commerce::manage::{authorize, cents};
use crate::models::{Payment, PaymentStatus, User};

#[laravel::input]
#[validate(authenticated)]
pub struct RefundForm {
    /// Leave empty to refund the remaining balance.
    #[validate(min_value(0.01))]
    pub amount: Option<Decimal>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    config: Section<Stripe>,
    Params(id): Params<i64>,
    Valid(form): Valid<RefundForm>,
) -> laravel::Result<Redirect> {
    let payment = Payment::find(id).await?.or_abort(404)?;
    let product = Product::for_payment(&payment).await?;
    let organization = authorize(&user, product.organization_id().or_abort(404)?).await?;

    let remaining = payment.amount_cents - payment.refunded_amount_cents;
    let refundable = matches!(payment.status, PaymentStatus::Paid | PaymentStatus::PartiallyRefunded);
    let Some(intent) = payment
        .stripe_payment_id
        .clone()
        .filter(|_| refundable && remaining > 0)
    else {
        invalid!(amount => "This payment cannot be refunded.");
    };
    let amount = match &form.amount {
        Some(amount) => cents(amount)?,
        None => remaining,
    };
    if amount <= 0 || amount > remaining {
        invalid!(amount => "Refund up to the remaining balance.");
    }

    let refunded_total = payment.refunded_amount_cents + amount;
    if !intent.starts_with(checkout::SIMULATED_INTENT_PREFIX) {
        stripe::create_refund(
            &config,
            &intent,
            amount,
            format!("refund-{}-{refunded_total}", payment.id),
        )
        .await?;
    }
    reversals::apply(
        payment.id,
        &payment.currency.clone(),
        reversals::Reversal::Refund { refunded_total },
        json!({ "type": "admin.refund", "actor_id": user.id }),
        reversals::refund_key(payment.id, refunded_total),
    )
    .await?;

    audit::log(
        Some(organization.id),
        Some(user.id),
        "commerce.payment.refunded",
        "payment",
        payment.id,
        json!({ "amount_cents": amount, "refunded_total_cents": refunded_total }),
    )
    .await?;

    Ok(back(organization.id).with("status", "Refund issued."))
}
