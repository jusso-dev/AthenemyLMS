use laravel::inertia::{self, HttpResponse, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::actions::commerce::checkout::{self, Product};
use crate::http::handlers::commerce::{begin, owns_all};
use crate::models::{Course, CourseVisibility, Payment, PaymentStatus, User};

#[laravel::query]
pub struct CheckoutQuery {
    pub coupon: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct StartCheckout {
    #[transform(uppercase)]
    #[validate(max_length(64))]
    pub coupon_code: Option<String>,
}

#[derive(Serialize)]
struct Summary {
    title: String,
    slug: String,
    subtitle: Option<String>,
    thumbnail_url: Option<String>,
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Query(query): Query<CheckoutQuery>,
) -> laravel::Result<Page> {
    ensure_purchasable(&course)?;

    let product = Product::Course(Box::new(course.clone()));
    let (quote, coupon_error) = match checkout::price(&product, query.coupon.as_deref()).await? {
        Ok(quote) => (quote, None),
        Err(reason) => (
            checkout::price(&product, None)
                .await?
                .unwrap_or_else(|_| unreachable!()),
            Some(reason),
        ),
    };

    Ok(inertia::render(
        "commerce/Checkout",
        props! {
            product => Summary {
                title: course.title.clone(),
                slug: course.slug.clone(),
                subtitle: course.subtitle.clone(),
                thumbnail_url: course.thumbnail_url.clone(),
            },
            kind => "course",
            action => format!("/courses/{}/checkout", course.slug),
            courses => vec![course.title.clone()],
            quote,
            coupon_error,
            already_enrolled => owns_all(&user, &product).await?,
            payments_available => checkout::payments_available(),
            simulated => checkout::simulated_payments_enabled(),
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Valid(input): Valid<StartCheckout>,
) -> laravel::Result<HttpResponse> {
    ensure_purchasable(&course)?;

    let product = Product::Course(Box::new(course.clone()));
    if owns_all(&user, &product).await? {
        return inertia::location(format!("/learn/{}", course.slug));
    }

    let quote = checkout::quote(&product, input.coupon_code.as_deref()).await?;

    begin(&user, &product, &quote).await
}

fn ensure_purchasable(course: &Course) -> laravel::Result<()> {
    laravel::abort_if(
        !course.is_published() || course.visibility == CourseVisibility::Hidden,
        404,
    )?;

    Ok(())
}

#[laravel::query]
pub struct ReturnQuery {
    pub session_id: Option<String>,
    pub payment: Option<i64>,
}

#[derive(Serialize)]
struct Receipt {
    id: i64,
    status: PaymentStatus,
    amount_cents: i32,
    discount_cents: i32,
    currency: String,
    product: String,
    courses: Vec<CourseLink>,
}

#[derive(Serialize)]
struct CourseLink {
    title: String,
    slug: String,
}

pub async fn success(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<ReturnQuery>,
) -> laravel::Result<Page> {
    let payment = find_own_payment(&user, &query).await?;

    Ok(inertia::render(
        "commerce/Success",
        props! { payment => receipt(payment).await? },
    ))
}

pub async fn cancel(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<ReturnQuery>,
) -> laravel::Result<Page> {
    let payment = match query.payment {
        Some(id) => {
            Payment::query()
                .filter(Payment::id.eq(id) & Payment::user_id.eq(user.id))
                .first()
                .await?
        }
        None => None,
    };
    let retry_url = match &payment {
        Some(payment) => Some(retry_url(payment).await?),
        None => None,
    };

    Ok(inertia::render("commerce/Cancel", props! { retry_url }))
}

async fn find_own_payment(user: &User, query: &ReturnQuery) -> laravel::Result<Payment> {
    let mut payments = Payment::query().filter(Payment::user_id.eq(user.id));
    payments = match (&query.session_id, query.payment) {
        (Some(session), _) => payments.filter(Payment::stripe_session_id.eq(session.as_str())),
        (None, Some(id)) => payments.filter(Payment::id.eq(id)),
        (None, None) => laravel::abort!(404),
    };

    payments.first().await?.or_abort(404)
}

async fn receipt(payment: Payment) -> laravel::Result<Receipt> {
    let product = Product::for_payment(&payment).await?;
    let courses = product
        .courses()
        .await?
        .into_iter()
        .map(|course| CourseLink {
            title: course.title,
            slug: course.slug,
        })
        .collect();

    Ok(Receipt {
        id: payment.id,
        status: payment.status,
        amount_cents: payment.amount_cents,
        discount_cents: payment.discount_cents,
        currency: payment.currency,
        product: product.title().to_owned(),
        courses,
    })
}

pub(crate) async fn retry_url(payment: &Payment) -> laravel::Result<String> {
    Ok(match Product::for_payment(payment).await? {
        Product::Course(course) => format!("/courses/{}/checkout", course.slug),
        Product::Bundle(bundle) => {
            let organization = crate::models::Organization::find_or_fail(bundle.organization_id).await?;
            format!("/bundles/{}/{}", organization.slug, bundle.slug)
        }
    })
}
