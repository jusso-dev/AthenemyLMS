use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};

use crate::actions::commerce::checkout::{self, customer_for};
use crate::actions::commerce::{payments, stripe};
use crate::actions::events::{self, NewEvent};
use crate::actions::{confirmations, enrollments};
use crate::config::stripe::Stripe;
use crate::models::{
    Affiliate, BillingInterval, Course, CourseStatus, Enrollment, EnrollmentStatus, Payment, PaymentStatus,
    Subscription, SubscriptionPlan, SubscriptionPlanCourse, SubscriptionStatus, User,
};

pub const METHOD: &str = "subscription";
pub const SIMULATED_PREFIX: &str = "sub_simulated_";

/// The courses a plan unlocks: every published course in the organisation, or its chosen list.
pub async fn plan_courses(plan: &SubscriptionPlan) -> laravel::Result<Vec<Course>> {
    let courses = Course::query()
        .filter(Course::organization_id.eq(plan.organization_id) & Course::status.eq(CourseStatus::Published));
    if plan.all_courses {
        return courses.order_by(Course::title.asc()).get().await;
    }

    let ids = SubscriptionPlanCourse::query()
        .filter(SubscriptionPlanCourse::subscription_plan_id.eq(plan.id))
        .pluck(SubscriptionPlanCourse::course_id)
        .await?;
    courses
        .filter(Course::id.is_in(ids))
        .order_by(Course::title.asc())
        .get()
        .await
}

pub enum Started {
    Stripe(String),
    /// The simulated checkout page for this subscription id.
    Simulated(i64),
}

/// Records an incomplete subscription and sends the learner to pay for its first period.
pub async fn start(user: &User, plan: &SubscriptionPlan, affiliate: Option<&Affiliate>) -> laravel::Result<Started> {
    let app_config = laravel::config();
    let config = app_config.section::<Stripe>();
    let simulated = checkout::simulated_payments_enabled();
    if !simulated && config.secret_key().is_none() {
        laravel::abort!(503, "Payments are not configured.");
    }

    let mut subscription = create!(Subscription {
        user_id: user.id,
        subscription_plan_id: plan.id,
        status: SubscriptionStatus::Incomplete,
        affiliate_id: affiliate.map(|affiliate| affiliate.id),
    })
    .await?;

    if simulated {
        return Ok(Started::Simulated(subscription.id));
    }

    let customer = customer_for(config, user).await?;
    let app_url = laravel::config().app.url.trim_end_matches('/').to_owned();
    let session = stripe::create_subscription_session(
        config,
        stripe::NewSubscriptionSession {
            customer: &customer,
            subscription_id: subscription.id,
            user_id: user.id,
            plan_id: plan.id,
            name: &plan.title,
            unit_amount: plan.price_cents,
            interval: plan.interval.as_str(),
            currency: &plan.currency,
            success_url: format!("{app_url}/subscriptions/success?session_id={{CHECKOUT_SESSION_ID}}"),
            cancel_url: format!("{app_url}/dashboard/billing"),
        },
    )
    .await?;
    update!(subscription {
        stripe_session_id: Some(session.id)
    })
    .await?;

    Ok(Started::Stripe(session.url))
}

/// Dev-only: activates a simulated subscription as if Stripe had charged its first invoice.
pub async fn activate_simulated(subscription_id: i64) -> laravel::Result<()> {
    let subscription = Subscription::find_or_fail(subscription_id).await?;
    let plan = SubscriptionPlan::find_or_fail(subscription.subscription_plan_id).await?;
    let period_end = period_end_from(laravel::now().timestamp(), plan.interval);

    apply(
        subscription.id,
        Change {
            stripe_subscription_id: Some(format!("{SIMULATED_PREFIX}{}", subscription.id)),
            status: SubscriptionStatus::Active,
            current_period_end: Some(period_end),
            cancel_at_period_end: false,
            created: 0,
        },
    )
    .await?;
    record_invoice(
        subscription.id,
        &format!("in_simulated_{}_{}", subscription.id, period_end.as_second()),
        plan.price_cents,
        &plan.currency,
        json!({ "type": "simulated.invoice" }),
    )
    .await
}

/// Dev-only: cancels a simulated subscription immediately.
pub async fn cancel_simulated(subscription_id: i64) -> laravel::Result<()> {
    let subscription = Subscription::find_or_fail(subscription_id).await?;
    apply(
        subscription.id,
        Change {
            stripe_subscription_id: subscription.stripe_subscription_id.clone(),
            status: SubscriptionStatus::Canceled,
            current_period_end: subscription.current_period_end,
            cancel_at_period_end: false,
            created: 0,
        },
    )
    .await
}

pub struct Change {
    pub stripe_subscription_id: Option<String>,
    pub status: SubscriptionStatus,
    pub current_period_end: Option<Timestamp>,
    pub cancel_at_period_end: bool,
    /// Stripe event `created`; older events than the last applied one are ignored. `0` always applies.
    pub created: i64,
}

/// Applies a subscription state change and grants or suspends course access to match.
pub async fn apply(subscription_id: i64, change: Change) -> laravel::Result<()> {
    let activated = db::transaction(async |_| {
        let Some(mut subscription) = Subscription::query()
            .filter(Subscription::id.eq(subscription_id))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(false);
        };
        if change.created > 0 && change.created < subscription.stripe_event_created {
            return Ok(false);
        }

        let was_live = subscription.status.grants_access();
        let canceled_at = match change.status {
            SubscriptionStatus::Canceled => subscription.canceled_at.or(Some(laravel::now().timestamp())),
            _ => None,
        };
        update!(subscription {
            stripe_subscription_id: change
                .stripe_subscription_id
                .or(subscription.stripe_subscription_id.clone()),
            status: change.status,
            current_period_end: change.current_period_end.or(subscription.current_period_end),
            cancel_at_period_end: change.cancel_at_period_end,
            canceled_at,
            stripe_event_created: change.created.max(subscription.stripe_event_created),
        })
        .await?;

        sync_access(&subscription).await?;

        Ok(!was_live && subscription.status.grants_access())
    })
    .await?;

    if activated {
        let subscription = Subscription::find_or_fail(subscription_id).await?;
        let user = User::find_or_fail(subscription.user_id).await?;
        let plan = SubscriptionPlan::find_or_fail(subscription.subscription_plan_id).await?;
        confirmations::send_for_courses(&user, &plan_courses(&plan).await?).await?;
    }

    Ok(())
}

/// Grants every plan course while the subscription is live; otherwise suspends the enrolments
/// it granted, unless another live subscription still covers the course.
pub async fn sync_access(subscription: &Subscription) -> laravel::Result<()> {
    let user = User::find_or_fail(subscription.user_id).await?;
    let plan = SubscriptionPlan::find_or_fail(subscription.subscription_plan_id).await?;

    for course in plan_courses(&plan).await? {
        if subscription.status.grants_access() {
            enrollments::enroll(&user, &course, METHOD).await?;
            continue;
        }

        let Some(mut enrollment) = Enrollment::find_for(user.id, course.id).await? else {
            continue;
        };
        if enrollment.method != METHOD
            || !enrollment.status.grants_access()
            || covered_elsewhere(subscription, &course).await?
        {
            continue;
        }
        update!(enrollment {
            status: EnrollmentStatus::Suspended
        })
        .await?;
    }

    Ok(())
}

/// Re-grants access for every live subscription covering a course (used when a plan gains courses).
pub async fn sync_plan(plan: &SubscriptionPlan) -> laravel::Result<()> {
    let subscriptions = Subscription::query()
        .filter(Subscription::subscription_plan_id.eq(plan.id))
        .filter(Subscription::status.is_in([SubscriptionStatus::Active, SubscriptionStatus::Trialing]))
        .get()
        .await?;
    for subscription in subscriptions {
        sync_access(&subscription).await?;
    }

    Ok(())
}

/// Records a paid invoice as a payment once, crediting the referring affiliate.
pub async fn record_invoice(
    subscription_id: i64,
    invoice_id: &str,
    amount_cents: i32,
    currency: &str,
    raw_event: Value,
) -> laravel::Result<()> {
    let subscription = Subscription::find_or_fail(subscription_id).await?;
    if Payment::query()
        .filter(Payment::stripe_invoice_id.eq(invoice_id))
        .exists()
        .await?
    {
        return Ok(());
    }

    let payment = create!(Payment {
        user_id: subscription.user_id,
        subscription_id: Some(subscription.id),
        stripe_invoice_id: Some(invoice_id.to_owned()),
        amount_cents,
        currency: currency.to_lowercase(),
        status: PaymentStatus::Pending,
        affiliate_id: subscription.affiliate_id,
    })
    .await?;

    payments::fulfil(payment.id, None, raw_event).await?;

    Ok(())
}

/// A failed renewal pauses access until Stripe reports the subscription healthy again.
pub async fn invoice_failed(subscription_id: i64, created: i64) -> laravel::Result<()> {
    let subscription = Subscription::find_or_fail(subscription_id).await?;
    if !subscription.status.grants_access() {
        return Ok(());
    }

    apply(
        subscription.id,
        Change {
            stripe_subscription_id: None,
            status: SubscriptionStatus::PastDue,
            current_period_end: None,
            cancel_at_period_end: subscription.cancel_at_period_end,
            created,
        },
    )
    .await?;

    let plan = SubscriptionPlan::find_or_fail(subscription.subscription_plan_id).await?;
    events::record(NewEvent {
        kind: "subscription.payment_failed",
        organization_id: Some(plan.organization_id),
        user_id: Some(subscription.user_id),
        course_id: None,
        payload: json!({ "subscription_id": subscription.id, "plan": plan.title }),
        idempotency_key: Some(format!("subscription.payment_failed:{}:{created}", subscription.id)),
    })
    .await
}

pub fn period_end_from(start: Timestamp, interval: BillingInterval) -> Timestamp {
    let zoned = start.in_tz("UTC").expect("UTC is always available");
    let end = match interval {
        BillingInterval::Month => zoned.checked_add(1.month()),
        BillingInterval::Year => zoned.checked_add(1.year()),
    };

    end.map(|zoned| zoned.timestamp()).unwrap_or(start)
}

async fn covered_elsewhere(subscription: &Subscription, course: &Course) -> laravel::Result<bool> {
    let others = Subscription::query()
        .filter(Subscription::user_id.eq(subscription.user_id) & Subscription::id.ne(subscription.id))
        .filter(Subscription::status.is_in([SubscriptionStatus::Active, SubscriptionStatus::Trialing]))
        .get()
        .await?;
    for other in others {
        let plan = SubscriptionPlan::find_or_fail(other.subscription_plan_id).await?;
        if plan_courses(&plan).await?.iter().any(|covered| covered.id == course.id) {
            return Ok(true);
        }
    }

    Ok(false)
}
