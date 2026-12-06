use serde_json::Value;

use crate::actions::commerce::stripe::Event;
use crate::actions::commerce::{payments, reversals};
use crate::models::Payment;

#[derive(Debug, thiserror::Error)]
#[error("the payment for this Stripe event has not been recorded yet")]
pub struct PaymentNotReady;

#[derive(Debug, thiserror::Error)]
#[error("the Stripe checkout session does not match the recorded payment")]
pub struct SessionMismatch;

/// Applies a verified Stripe event. Unknown events and other integrations' sessions are ignored.
pub async fn handle(event: &Event) -> laravel::Result<()> {
    match event.kind.as_str() {
        "checkout.session.completed" | "checkout.session.async_payment_succeeded" => checkout_completed(event).await,
        "checkout.session.async_payment_failed" | "checkout.session.expired" => checkout_failed(event).await,
        "charge.refunded" => charge_refunded(event).await,
        "charge.dispute.created" | "charge.dispute.updated" | "charge.dispute.closed" => dispute_changed(event).await,
        _ => Ok(()),
    }
}

async fn checkout_completed(event: &Event) -> laravel::Result<()> {
    let session = event.object();
    let Some(payment) = payment_for_session(session).await? else {
        return Ok(());
    };

    let settled = matches!(text(session, "payment_status"), Some("paid" | "no_payment_required"));
    if !settled {
        return Ok(());
    }

    payments::fulfil(
        payment.id,
        text(session, "payment_intent").map(str::to_owned),
        event.summary(),
    )
    .await?;

    Ok(())
}

async fn checkout_failed(event: &Event) -> laravel::Result<()> {
    if let Some(payment) = payment_for_session(event.object()).await? {
        payments::fail(payment.id).await?;
    }

    Ok(())
}

async fn charge_refunded(event: &Event) -> laravel::Result<()> {
    let charge = event.object();
    let Some(payment) = payment_for_intent(charge).await? else {
        return Ok(());
    };

    let refunded_total = number(charge, "amount_refunded");
    if number(charge, "amount") != payment.amount_cents {
        return Err(laravel::Error::new(422, SessionMismatch));
    }

    reversals::apply(
        payment.id,
        text(charge, "currency").unwrap_or_default(),
        reversals::Reversal::Refund { refunded_total },
        event.summary(),
        reversals::refund_key(payment.id, refunded_total),
    )
    .await
}

async fn dispute_changed(event: &Event) -> laravel::Result<()> {
    let dispute = event.object();
    let Some(payment) = payment_for_intent(dispute).await? else {
        return Ok(());
    };

    reversals::apply(
        payment.id,
        text(dispute, "currency").unwrap_or_default(),
        reversals::Reversal::Dispute {
            id: text(dispute, "id").unwrap_or_default().to_owned(),
            status: text(dispute, "status").unwrap_or_default().to_owned(),
            amount: number(dispute, "amount"),
            created: event.created,
        },
        event.summary(),
        format!("stripe:{}", event.id),
    )
    .await
}

/// Finds the LMS payment behind a checkout session, verifying what Stripe charged.
async fn payment_for_session(session: &Value) -> laravel::Result<Option<Payment>> {
    let Some(payment_id) = text(&session["metadata"], "payment_id").and_then(|id| id.parse::<i64>().ok()) else {
        return Ok(None);
    };
    if text(session, "mode") != Some("payment") {
        return Ok(None);
    }

    let payment = Payment::find(payment_id)
        .await?
        .ok_or_else(|| laravel::Error::new(503, PaymentNotReady))?;
    let user_matches = text(&session["metadata"], "user_id") == Some(payment.user_id.to_string().as_str());
    let session_matches =
        payment.stripe_session_id.is_none() || payment.stripe_session_id.as_deref() == text(session, "id");
    let amount_matches = session["amount_total"].as_i64() == Some(payment.amount_cents.into());
    let currency_matches =
        text(session, "currency").is_some_and(|currency| currency.eq_ignore_ascii_case(&payment.currency));

    if !(user_matches && session_matches && amount_matches && currency_matches) {
        return Err(laravel::Error::new(422, SessionMismatch));
    }

    Ok(Some(payment))
}

/// Finds the payment for a charge or dispute; retryable when checkout has not settled yet.
async fn payment_for_intent(object: &Value) -> laravel::Result<Option<Payment>> {
    let Some(intent) = text(object, "payment_intent") else {
        return Ok(None);
    };

    Payment::query()
        .filter(Payment::stripe_payment_id.eq(intent))
        .first()
        .await?
        .ok_or_else(|| laravel::Error::new(503, PaymentNotReady))
        .map(Some)
}

fn text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str)
}

fn number(value: &Value, key: &str) -> i32 {
    value
        .get(key)
        .and_then(Value::as_i64)
        .and_then(|n| i32::try_from(n).ok())
        .unwrap_or(0)
}
