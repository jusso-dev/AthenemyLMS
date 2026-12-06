use laravel::config::app::Environment;
use laravel::model::{create, update};
use laravel::validation::invalid;

use crate::actions::commerce::{payments, stripe};
use crate::config::stripe::Stripe;
use crate::models::{
    CommerceCoupon, Course, CourseBundle, CourseBundleItem, DiscountType, Payment, PaymentStatus, User,
};

/// Something a learner can buy: a single course or a bundle of courses.
#[derive(Clone)]
pub enum Product {
    Course(Box<Course>),
    Bundle(Box<CourseBundle>),
}

impl Product {
    pub async fn for_payment(payment: &Payment) -> laravel::Result<Self> {
        match (payment.course_id, payment.bundle_id) {
            (Some(course_id), _) => Ok(Self::Course(Box::new(Course::find_or_fail(course_id).await?))),
            (None, Some(bundle_id)) => Ok(Self::Bundle(Box::new(CourseBundle::find_or_fail(bundle_id).await?))),
            (None, None) => Err(laravel::Error::msg(format!("payment {} has no product", payment.id))),
        }
    }

    pub fn organization_id(&self) -> Option<i64> {
        match self {
            Self::Course(course) => course.organization_id,
            Self::Bundle(bundle) => Some(bundle.organization_id),
        }
    }

    pub fn title(&self) -> &str {
        match self {
            Self::Course(course) => &course.title,
            Self::Bundle(bundle) => &bundle.title,
        }
    }

    pub fn description(&self) -> Option<&str> {
        match self {
            Self::Course(course) => course.subtitle.as_deref(),
            Self::Bundle(bundle) => bundle.description.as_deref(),
        }
    }

    pub fn price_cents(&self) -> i32 {
        match self {
            Self::Course(course) => course.price_cents,
            Self::Bundle(bundle) => bundle.price_cents,
        }
    }

    pub fn currency(&self) -> &str {
        match self {
            Self::Course(course) => &course.currency,
            Self::Bundle(bundle) => &bundle.currency,
        }
    }

    pub async fn courses(&self) -> laravel::Result<Vec<Course>> {
        match self {
            Self::Course(course) => Ok(vec![(**course).clone()]),
            Self::Bundle(bundle) => bundle_courses(bundle.id).await,
        }
    }

    fn metadata(&self) -> (&'static str, i64) {
        match self {
            Self::Course(course) => ("course", course.id),
            Self::Bundle(bundle) => ("bundle", bundle.id),
        }
    }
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

pub enum Outcome {
    /// Nothing left to pay; access was granted immediately.
    Fulfilled(Payment),
    /// Send the learner to Stripe Checkout.
    Stripe(String),
    /// Send the learner to the local simulated payment page.
    Simulated(Payment),
}

/// Persists the expected purchase and starts payment for it.
pub async fn start(user: &User, product: &Product, quote: &Quote) -> laravel::Result<Outcome> {
    let app_config = laravel::config();
    let config = app_config.section::<Stripe>();
    let simulated = simulated_payments_enabled();

    if quote.amount_cents > 0 && !simulated && config.secret_key().is_none() {
        laravel::abort!(503, "Payments are not configured.");
    }

    let (product_kind, product_id) = product.metadata();
    let payment = create!(Payment {
        user_id: user.id,
        course_id: (product_kind == "course").then_some(product_id),
        bundle_id: (product_kind == "bundle").then_some(product_id),
        coupon_id: quote.coupon_id,
        amount_cents: quote.amount_cents,
        discount_cents: quote.discount_cents,
        currency: quote.currency.as_str(),
        status: PaymentStatus::Pending,
    })
    .await?;

    if quote.amount_cents == 0 {
        payments::fulfil(payment.id, None, serde_json::json!({ "type": "coupon.full_discount" })).await?;
        return Ok(Outcome::Fulfilled(Payment::find_or_fail(payment.id).await?));
    }

    if simulated {
        return Ok(Outcome::Simulated(payment));
    }

    let session = stripe_session(config, user, product, &payment).await?;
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
            unit_amount: payment.amount_cents,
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
