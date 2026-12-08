use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::actions::commerce::{checkout, subscriptions};
use crate::models::{Subscription, SubscriptionPlan, SubscriptionStatus, User};

/// Dev-only stand-in for Stripe's subscription checkout (`PAYMENTS_FAKE` in local/testing).
pub async fn show(Authenticated(user): Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Page> {
    let subscription = own_subscription(&user, id).await?;
    laravel::abort_unless(subscription.status == SubscriptionStatus::Incomplete, 404)?;
    let plan = SubscriptionPlan::find_or_fail(subscription.subscription_plan_id).await?;

    Ok(inertia::render(
        "commerce/SimulatedSubscription",
        props! {
            subscription => json!({
                "id": subscription.id,
                "plan": plan.title,
                "price_cents": plan.price_cents,
                "currency": plan.currency,
                "interval": plan.interval.as_str(),
            }),
        },
    ))
}

pub async fn store(Authenticated(user): Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    let subscription = own_subscription(&user, id).await?;
    laravel::abort_unless(subscription.status == SubscriptionStatus::Incomplete, 404)?;

    subscriptions::activate_simulated(subscription.id).await?;
    inertia::flash("toast", "Subscription active. Your courses are unlocked.")?;

    Ok(Redirect::to("/dashboard/billing"))
}

/// Simulated cancellation, standing in for Stripe's customer portal.
pub async fn destroy(Authenticated(user): Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    let subscription = own_subscription(&user, id).await?;
    laravel::abort_unless(subscription.status.grants_access(), 404)?;

    subscriptions::cancel_simulated(subscription.id).await?;
    inertia::flash("toast", "Subscription cancelled.")?;

    Ok(Redirect::to("/dashboard/billing"))
}

async fn own_subscription(user: &User, id: i64) -> laravel::Result<Subscription> {
    laravel::abort_unless(checkout::simulated_payments_enabled(), 404)?;

    let subscription = Subscription::query()
        .filter(Subscription::id.eq(id) & Subscription::user_id.eq(user.id))
        .first()
        .await?
        .or_abort(404)?;
    let simulated = subscription
        .stripe_subscription_id
        .as_deref()
        .is_none_or(|id| id.starts_with(subscriptions::SIMULATED_PREFIX));
    laravel::abort_unless(simulated, 404)?;

    Ok(subscription)
}
