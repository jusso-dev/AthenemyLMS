use serde_json::Value;

use laravel::time::Timestamp;

use crate::actions::commerce::stripe::Event;
use crate::actions::commerce::{payments, reversals, subscriptions};
use crate::models::{Payment, Subscription, SubscriptionStatus};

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
        "customer.subscription.created" | "customer.subscription.updated" | "customer.subscription.deleted" => {
            subscription_changed(event).await
        }
        "invoice.paid" => invoice_paid(event).await,
        "invoice.payment_failed" => invoice_failed(event).await,
        "charge.refunded" => charge_refunded(event).await,
        "charge.dispute.created" | "charge.dispute.updated" | "charge.dispute.closed" => dispute_changed(event).await,
        _ => Ok(()),
    }
}

async fn checkout_completed(event: &Event) -> laravel::Result<()> {
    let session = event.object();
    if text(session, "mode") == Some("subscription") {
        return subscription_checkout_completed(session).await;
    }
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

/// Links the Stripe subscription to ours; access follows from the subscription events.
async fn subscription_checkout_completed(session: &Value) -> laravel::Result<()> {
    let Some(subscription) = subscription_for_metadata(&session["metadata"]).await? else {
        return Ok(());
    };
    if text(&session["metadata"], "user_id") != Some(subscription.user_id.to_string().as_str()) {
        return Err(laravel::Error::new(422, SessionMismatch));
    }
    let Some(stripe_id) = text(session, "subscription") else {
        return Ok(());
    };
    if subscription.stripe_subscription_id.is_none() {
        let mut subscription = subscription;
        laravel::model::update!(subscription {
            stripe_subscription_id: Some(stripe_id.to_owned())
        })
        .await?;
    }

    Ok(())
}

async fn subscription_changed(event: &Event) -> laravel::Result<()> {
    let object = event.object();
    let Some(stripe_id) = text(object, "id") else {
        return Ok(());
    };
    let Some(subscription) = subscription_for_stripe(stripe_id, &object["metadata"]).await? else {
        return Ok(());
    };
    let status = if event.kind == "customer.subscription.deleted" {
        SubscriptionStatus::Canceled
    } else {
        SubscriptionStatus::from_stripe(text(object, "status").unwrap_or_default())
    };

    subscriptions::apply(
        subscription.id,
        subscriptions::Change {
            stripe_subscription_id: Some(stripe_id.to_owned()),
            status,
            current_period_end: period_end(object),
            cancel_at_period_end: object["cancel_at_period_end"].as_bool().unwrap_or(false)
                || object["cancel_at"].as_i64().is_some(),
            created: event.created,
        },
    )
    .await
}

async fn invoice_paid(event: &Event) -> laravel::Result<()> {
    let invoice = event.object();
    let Some(subscription) = subscription_for_invoice(invoice).await? else {
        return Ok(());
    };
    let Some(invoice_id) = text(invoice, "id") else {
        return Ok(());
    };

    subscriptions::record_invoice(
        subscription.id,
        invoice_id,
        number(invoice, "amount_paid"),
        text(invoice, "currency").unwrap_or("usd"),
        event.summary(),
    )
    .await
}

async fn invoice_failed(event: &Event) -> laravel::Result<()> {
    let Some(subscription) = subscription_for_invoice(event.object()).await? else {
        return Ok(());
    };

    subscriptions::invoice_failed(subscription.id, event.created).await
}

/// Our subscription for a Stripe subscription id, falling back to the id we put in its metadata.
/// Retryable when Stripe's id has not been linked yet but the metadata names a subscription.
async fn subscription_for_stripe(stripe_id: &str, metadata: &Value) -> laravel::Result<Option<Subscription>> {
    if let Some(subscription) = Subscription::query()
        .filter(Subscription::stripe_subscription_id.eq(stripe_id))
        .first()
        .await?
    {
        return Ok(Some(subscription));
    }

    let Some(subscription) = subscription_for_metadata(metadata).await? else {
        return Ok(None);
    };
    match subscription.stripe_subscription_id.as_deref() {
        Some(linked) if linked != stripe_id => Err(laravel::Error::new(422, SessionMismatch)),
        _ => Ok(Some(subscription)),
    }
}

async fn subscription_for_metadata(metadata: &Value) -> laravel::Result<Option<Subscription>> {
    let Some(id) = text(metadata, "subscription_id").and_then(|id| id.parse::<i64>().ok()) else {
        return Ok(None);
    };

    Subscription::find(id)
        .await?
        .ok_or_else(|| laravel::Error::new(503, PaymentNotReady))
        .map(Some)
}

/// Invoices name their subscription at `parent.subscription_details` (current API) or at the
/// top level (older API versions)...
async fn subscription_for_invoice(invoice: &Value) -> laravel::Result<Option<Subscription>> {
    let details = &invoice["parent"]["subscription_details"];
    let Some(stripe_id) = text(details, "subscription").or_else(|| text(invoice, "subscription")) else {
        return Ok(None);
    };
    let metadata = if details["metadata"].is_object() {
        &details["metadata"]
    } else {
        &invoice["subscription_details"]["metadata"]
    };

    subscription_for_stripe(stripe_id, metadata).await
}

/// `current_period_end` lives on subscription items in current API versions...
fn period_end(subscription: &Value) -> Option<Timestamp> {
    subscription["items"]["data"]
        .as_array()
        .and_then(|items| {
            items
                .iter()
                .filter_map(|item| item["current_period_end"].as_i64())
                .max()
        })
        .or_else(|| subscription["current_period_end"].as_i64())
        .and_then(|seconds| Timestamp::from_second(seconds).ok())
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
