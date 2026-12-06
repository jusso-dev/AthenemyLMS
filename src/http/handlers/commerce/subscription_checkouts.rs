use laravel::inertia::{self, HttpResponse, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::actions::commerce::checkout;
use crate::actions::commerce::subscriptions::{self, Started};
use crate::http::handlers::commerce::referrer;
use crate::models::{Organization, Subscription, SubscriptionPlan, SubscriptionStatus, User};

#[derive(Serialize)]
struct PlanSummary {
    id: i64,
    slug: String,
    title: String,
    description: Option<String>,
    price_cents: i32,
    currency: String,
    interval: &'static str,
    organization: String,
    all_courses: bool,
}

/// The plan's sign-up page: what it unlocks and the recurring price.
pub async fn show(Authenticated(user): Authenticated<User>, Params(id): Params<String>) -> laravel::Result<Page> {
    let plan = published_plan(id).await?;
    let organization = Organization::find_or_fail(plan.organization_id).await?;
    let courses: Vec<String> = subscriptions::plan_courses(&plan)
        .await?
        .into_iter()
        .map(|course| course.title)
        .collect();
    let subscribed = live_subscription(&user, &plan).await?.is_some();

    Ok(inertia::render(
        "commerce/Subscribe",
        props! {
            plan => PlanSummary {
                id: plan.id,
                slug: plan.slug.clone(),
                title: plan.title.clone(),
                description: plan.description.clone(),
                price_cents: plan.price_cents,
                currency: plan.currency.clone(),
                interval: plan.interval.as_str(),
                organization: organization.name,
                all_courses: plan.all_courses,
            },
            courses,
            subscribed,
            payments_available => checkout::payments_available(),
            simulated => checkout::simulated_payments_enabled(),
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
    request: Request,
) -> laravel::Result<HttpResponse> {
    let plan = published_plan(id).await?;
    if live_subscription(&user, &plan).await?.is_some() {
        return inertia::location("/dashboard/billing");
    }

    let affiliate = referrer(&request, &user, Some(plan.organization_id)).await?;
    match subscriptions::start(&user, &plan, affiliate.as_ref()).await? {
        Started::Stripe(url) => inertia::location(url),
        Started::Simulated(id) => inertia::location(format!("/subscriptions/simulate/{id}")),
    }
}

#[laravel::query]
pub struct SuccessQuery {
    pub session_id: Option<String>,
}

/// Stripe's return page; the webhook activates access, so this just sends the learner to billing.
pub async fn success(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<SuccessQuery>,
) -> laravel::Result<Redirect> {
    let session = query.session_id.or_abort(404)?;
    Subscription::query()
        .filter(Subscription::user_id.eq(user.id) & Subscription::stripe_session_id.eq(session.as_str()))
        .first()
        .await?
        .or_abort(404)?;
    inertia::flash(
        "toast",
        "Thanks for subscribing. Your access unlocks as soon as Stripe confirms payment.",
    )?;

    Ok(Redirect::to("/dashboard/billing"))
}

/// Plans are addressed by id or by slug (`/subscriptions/academy-all-access`); slugs are unique per
/// organisation, so a slug shared by several organisations resolves to none.
async fn published_plan(key: String) -> laravel::Result<SubscriptionPlan> {
    let plans = match key.parse::<i64>() {
        Ok(id) => {
            SubscriptionPlan::query()
                .filter(SubscriptionPlan::id.eq(id))
                .get()
                .await?
        }
        Err(_) => {
            SubscriptionPlan::query()
                .filter(SubscriptionPlan::slug.eq(key.as_str()))
                .limit(2)
                .get()
                .await?
        }
    };
    let [plan] = <[SubscriptionPlan; 1]>::try_from(plans).map_err(|_| laravel::abort(404))?;
    laravel::abort_unless(plan.is_published(), 404)?;

    Ok(plan)
}

async fn live_subscription(user: &User, plan: &SubscriptionPlan) -> laravel::Result<Option<Subscription>> {
    Subscription::query()
        .filter(Subscription::user_id.eq(user.id) & Subscription::subscription_plan_id.eq(plan.id))
        .filter(Subscription::status.is_in([
            SubscriptionStatus::Active,
            SubscriptionStatus::Trialing,
            SubscriptionStatus::PastDue,
        ]))
        .first()
        .await
}
