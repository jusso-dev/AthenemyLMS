use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::actions::commerce::checkout::{self, Product};
use crate::actions::commerce::subscriptions;
use crate::config::stripe::Stripe;
use crate::models::{Payment, PaymentStatus, Subscription, SubscriptionPlan, SubscriptionStatus, User};

#[derive(Serialize)]
struct SubscriptionRow {
    id: i64,
    plan: String,
    status: SubscriptionStatus,
    price_cents: i32,
    currency: String,
    interval: &'static str,
    current_period_end: Option<laravel::time::Timestamp>,
    cancel_at_period_end: bool,
    simulated: bool,
    courses: Vec<String>,
}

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

    let rows = Subscription::query()
        .filter(Subscription::user_id.eq(user.id) & Subscription::status.ne(SubscriptionStatus::Incomplete))
        .order_by(Subscription::created_at.desc())
        .get()
        .await?;
    let mut subscriptions = Vec::with_capacity(rows.len());
    for subscription in rows {
        let plan = SubscriptionPlan::find_or_fail(subscription.subscription_plan_id).await?;
        subscriptions.push(SubscriptionRow {
            id: subscription.id,
            plan: plan.title.clone(),
            status: subscription.status,
            price_cents: plan.price_cents,
            currency: plan.currency.clone(),
            interval: plan.interval.as_str(),
            current_period_end: subscription.current_period_end,
            cancel_at_period_end: subscription.cancel_at_period_end,
            simulated: checkout::simulated_payments_enabled()
                && subscription
                    .stripe_subscription_id
                    .as_deref()
                    .is_some_and(|id| id.starts_with(subscriptions::SIMULATED_PREFIX)),
            courses: subscriptions::plan_courses(&plan)
                .await?
                .into_iter()
                .map(|course| course.title)
                .collect(),
        });
    }

    Ok(inertia::render(
        "commerce/Billing",
        props! {
            purchases,
            subscriptions,
            portal_available => laravel::config().section::<Stripe>().secret_key().is_some(),
        },
    ))
}
