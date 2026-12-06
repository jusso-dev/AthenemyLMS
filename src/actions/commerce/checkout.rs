use laravel::config::app::Environment;
use laravel::db;
use laravel::model::{create, update};
use laravel::validation::invalid;

use crate::actions::commerce::{payments, redemptions, stripe, subscriptions};
use crate::config::stripe::Stripe;
use crate::models::{
    Affiliate, CommerceCoupon, Course, CourseBundle, CourseBundleItem, DiscountType, Payment, PaymentStatus,
    Subscription, SubscriptionPlan, User,
};

/// Something a learner can buy: a single course, a bundle of courses, or a subscription plan
/// (whose payments are its invoices).
#[derive(Clone)]
pub enum Product {
    Course(Box<Course>),
    Bundle(Box<CourseBundle>),
    Plan(Box<SubscriptionPlan>),
}

impl Product {
    pub async fn for_payment(payment: &Payment) -> laravel::Result<Self> {
        match (payment.course_id, payment.bundle_id, payment.subscription_id) {
            (Some(course_id), _, _) => Ok(Self::Course(Box::new(Course::find_or_fail(course_id).await?))),
            (None, Some(bundle_id), _) => Ok(Self::Bundle(Box::new(CourseBundle::find_or_fail(bundle_id).await?))),
            (None, None, Some(subscription_id)) => {
                let subscription = Subscription::find_or_fail(subscription_id).await?;
                Ok(Self::Plan(Box::new(
                    SubscriptionPlan::find_or_fail(subscription.subscription_plan_id).await?,
                )))
            }
            (None, None, None) => Err(laravel::Error::msg(format!("payment {} has no product", payment.id))),
        }
    }

    pub fn organization_id(&self) -> Option<i64> {
        match self {
            Self::Course(course) => course.organization_id,
            Self::Bundle(bundle) => Some(bundle.organization_id),
            Self::Plan(plan) => Some(plan.organization_id),
        }
    }

    pub fn title(&self) -> &str {
        match self {
            Self::Course(course) => &course.title,
            Self::Bundle(bundle) => &bundle.title,
            Self::Plan(plan) => &plan.title,
        }
    }

    pub fn description(&self) -> Option<&str> {
        match self {
            Self::Course(course) => course.subtitle.as_deref(),
            Self::Bundle(bundle) => bundle.description.as_deref(),
            Self::Plan(plan) => plan.description.as_deref(),
        }
    }

    pub fn price_cents(&self) -> i32 {
        match self {
            Self::Course(course) => course.price_cents,
            Self::Bundle(bundle) => bundle.price_cents,
            Self::Plan(plan) => plan.price_cents,
        }
    }

    pub fn currency(&self) -> &str {
        match self {
            Self::Course(course) => &course.currency,
            Self::Bundle(bundle) => &bundle.currency,
            Self::Plan(plan) => &plan.currency,
        }
    }

    pub async fn courses(&self) -> laravel::Result<Vec<Course>> {
        match self {
            Self::Course(course) => Ok(vec![(**course).clone()]),
            Self::Bundle(bundle) => bundle_courses(bundle.id).await,
            Self::Plan(plan) => subscriptions::plan_courses(plan).await,
        }
    }

    fn metadata(&self) -> (&'static str, i64) {
        match self {
            Self::Course(course) => ("course", course.id),
            Self::Bundle(bundle) => ("bundle", bundle.id),
            Self::Plan(plan) => ("plan", plan.id),
        }
    }
}

/// Every course a payment grants: its product's courses plus any order-bump course.
pub async fn payment_courses(payment: &Payment) -> laravel::Result<Vec<Course>> {
    let mut courses = Product::for_payment(payment).await?.courses().await?;
    if let Some(bump_id) = payment.bump_course_id
        && !courses.iter().any(|course| course.id == bump_id)
        && let Some(bump) = Course::find(bump_id).await?
    {
        courses.push(bump);
    }

    Ok(courses)
}

pub async fn bundle_courses(bundle_id: i64) -> laravel::Result<Vec<Course>> {
    let items = CourseBundleItem::query()
        .filter(CourseBundleItem::course_bundle_id.eq(bundle_id))
        .with(CourseBundleItem::course)
        .order_by(CourseBundleItem::position.asc())
        .get()
        .await?;

    Ok(items.iter().map(|item| -> Course { (*item.course).clone() }).collect())
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Quote {
    pub price_cents: i32,
    pub discount_cents: i32,
    pub amount_cents: i32,
    pub currency: String,
    pub coupon_code: Option<String>,
    #[serde(skip)]
    pub coupon_id: Option<i64>,
}

/// Prices a product, rejecting an unusable coupon as a validation error on `coupon_code`.
pub async fn quote(product: &Product, coupon_code: Option<&str>) -> laravel::Result<Quote> {
    match price(product, coupon_code).await? {
        Ok(quote) => Ok(quote),
        Err(reason) => invalid!(coupon_code => reason),
    }
}

/// Prices a product, applying an organisation coupon when one is given.
pub async fn price(product: &Product, coupon_code: Option<&str>) -> laravel::Result<Result<Quote, &'static str>> {
    let price_cents = product.price_cents();
    let mut quote = Quote {
        price_cents,
        discount_cents: 0,
        amount_cents: price_cents,
        currency: product.currency().to_lowercase(),
        coupon_code: None,
        coupon_id: None,
    };

    let Some(code) = coupon_code.map(str::trim).filter(|code| !code.is_empty()) else {
        return Ok(Ok(quote));
    };

    let coupon = match product.organization_id() {
        Some(organization_id) => CommerceCoupon::find_code(organization_id, code).await?,
        None => None,
    };
    let Some(coupon) = coupon else {
        return Ok(Err("That coupon code is not valid."));
    };
    if let Some(reason) = coupon.unavailable_reason(laravel::now().timestamp()) {
        return Ok(Err(reason));
    }
    if coupon.discount_type == DiscountType::Amount && !coupon.currency.eq_ignore_ascii_case(&quote.currency) {
        return Ok(Err("That coupon does not apply to this currency."));
    }

    quote.discount_cents = coupon.discount_for(price_cents);
    quote.amount_cents = price_cents - quote.discount_cents;
    quote.coupon_code = Some(coupon.code.clone());
    quote.coupon_id = Some(coupon.id);

    Ok(Ok(quote))
}

/// An optional add-on course bought with the main product at a funnel price.
#[derive(Clone)]
pub struct Bump {
    pub course: Course,
    pub price_cents: i32,
}

/// Funnel and attribution details that ride along with a checkout.
#[derive(Clone, Default)]
pub struct Extras {
    pub bump: Option<Bump>,
    pub affiliate: Option<Affiliate>,
    pub upsell_of_payment_id: Option<i64>,
}

pub enum Outcome {
    /// Nothing left to pay; access was granted immediately.
    Fulfilled(Payment),
    /// Send the learner to Stripe Checkout.
    Stripe(String),
    /// Send the learner to the local simulated payment page.
    Simulated(Payment),
}

/// Persists the expected purchase, holds its coupon, and starts payment for it.
pub async fn start(user: &User, product: &Product, quote: &Quote, extras: &Extras) -> laravel::Result<Outcome> {
    let app_config = laravel::config();
    let config = app_config.section::<Stripe>();
    let simulated = simulated_payments_enabled();
    let bump_cents = extras.bump.as_ref().map_or(0, |bump| bump.price_cents.max(0));
    let amount_cents = quote.amount_cents + bump_cents;

    if amount_cents > 0 && !simulated && config.secret_key().is_none() {
        laravel::abort!(503, "Payments are not configured.");
    }

    let (product_kind, product_id) = product.metadata();
    let payment = db::transaction(async |_| {
        let payment = create!(Payment {
            user_id: user.id,
            course_id: (product_kind == "course").then_some(product_id),
            bundle_id: (product_kind == "bundle").then_some(product_id),
            coupon_id: quote.coupon_id,
            amount_cents,
            discount_cents: quote.discount_cents,
            currency: quote.currency.as_str(),
            status: PaymentStatus::Pending,
            bump_course_id: extras.bump.as_ref().map(|bump| bump.course.id),
            bump_amount_cents: bump_cents,
            upsell_of_payment_id: extras.upsell_of_payment_id,
            affiliate_id: extras.affiliate.as_ref().map(|affiliate| affiliate.id),
        })
        .await?;
        redemptions::reserve(&payment).await?;

        Ok(payment)
    })
    .await?;

    if amount_cents == 0 {
        payments::fulfil(payment.id, None, serde_json::json!({ "type": "coupon.full_discount" })).await?;
        return Ok(Outcome::Fulfilled(Payment::find_or_fail(payment.id).await?));
    }

    if simulated {
        return Ok(Outcome::Simulated(payment));
    }

    let session = stripe_session(config, user, product, &payment, extras).await?;
    let mut payment = payment;
    update!(payment {
        stripe_session_id: Some(session.id)
    })
    .await?;

    Ok(Outcome::Stripe(session.url))
}

async fn stripe_session(
    config: &Stripe,
    user: &User,
    product: &Product,
    payment: &Payment,
    extras: &Extras,
) -> laravel::Result<stripe::CheckoutSession> {
    let customer = customer_for(config, user).await?;
    let app_url = laravel::config().app.url.trim_end_matches('/').to_owned();

    stripe::create_checkout_session(
        config,
        stripe::NewCheckoutSession {
            customer: &customer,
            payment_id: payment.id,
            user_id: user.id,
            product: product.metadata(),
            name: product.title(),
            description: product.description(),
            unit_amount: payment.amount_cents - payment.bump_amount_cents,
            add_on: extras
                .bump
                .as_ref()
                .map(|bump| (bump.course.title.as_str(), payment.bump_amount_cents)),
            currency: &payment.currency,
            success_url: format!("{app_url}/checkout/success?session_id={{CHECKOUT_SESSION_ID}}"),
            cancel_url: format!("{app_url}/checkout/cancel?payment={}", payment.id),
        },
    )
    .await
}

/// Returns the user's Stripe customer, creating and persisting one on first use.
pub async fn customer_for(config: &Stripe, user: &User) -> laravel::Result<String> {
    let mut user = User::find_or_fail(user.id).await?;
    if let Some(customer) = user.stripe_customer_id.clone().filter(|id| !id.is_empty()) {
        return Ok(customer);
    }

    let customer = stripe::create_customer(config, &user).await?;
    update!(user {
        stripe_customer_id: Some(customer.clone())
    })
    .await?;

    Ok(customer)
}

pub const SIMULATED_INTENT_PREFIX: &str = "pi_simulated_";

pub fn simulated_payments_enabled() -> bool {
    let config = laravel::config();

    simulation_allowed(config.section::<Stripe>().payments_fake, &config.app.env)
}

/// The dev-only simulated checkout runs only when explicitly enabled in `local` or `testing`.
pub fn simulation_allowed(flag: bool, environment: &Environment) -> bool {
    flag && matches!(environment, Environment::Local | Environment::Testing)
}

pub fn payments_available() -> bool {
    simulated_payments_enabled() || laravel::config().section::<Stripe>().secret_key().is_some()
}
