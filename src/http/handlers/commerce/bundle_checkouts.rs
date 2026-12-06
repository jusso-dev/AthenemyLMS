use laravel::inertia::{self, HttpResponse, Page, props};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use laravel::validation::ValidRequest;

use crate::actions::commerce::checkout::{self, Extras, Product};
use crate::http::handlers::commerce::checkouts::{CheckoutQuery, StartCheckout};
use crate::http::handlers::commerce::{begin, owns_all, referrer};
use crate::models::{CourseBundle, Organization, User};

#[derive(Deserialize)]
pub struct BundlePath {
    organization: String,
    bundle: String,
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
    Params(path): Params<BundlePath>,
    Query(query): Query<CheckoutQuery>,
) -> laravel::Result<Page> {
    let (organization, bundle) = published_bundle(&path).await?;
    let product = Product::Bundle(Box::new(bundle.clone()));
    let (quote, coupon_error) = match checkout::price(&product, query.coupon.as_deref()).await? {
        Ok(quote) => (quote, None),
        Err(reason) => (
            checkout::price(&product, None)
                .await?
                .unwrap_or_else(|_| unreachable!()),
            Some(reason),
        ),
    };
    let courses: Vec<String> = product
        .courses()
        .await?
        .into_iter()
        .map(|course| course.title)
        .collect();

    Ok(inertia::render(
        "commerce/Checkout",
        props! {
            product => Summary {
                title: bundle.title.clone(),
                slug: bundle.slug.clone(),
                subtitle: bundle.description.clone(),
                thumbnail_url: None,
            },
            kind => "bundle",
            action => format!("/bundles/{}/{}", organization.slug, bundle.slug),
            courses,
            quote,
            coupon_error,
            already_enrolled => owns_all(&user, &product).await?,
            payments_available => checkout::payments_available(),
            simulated => checkout::simulated_payments_enabled(),
            bump => None::<()>,
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<BundlePath>,
    input: ValidRequest<StartCheckout>,
) -> laravel::Result<HttpResponse> {
    let (organization, bundle) = published_bundle(&path).await?;
    let product = Product::Bundle(Box::new(bundle));
    if owns_all(&user, &product).await? {
        return inertia::location("/dashboard/my-courses");
    }

    let quote = checkout::quote(&product, input.coupon_code.as_deref()).await?;
    let extras = Extras {
        affiliate: referrer(input.request(), &user, Some(organization.id)).await?,
        ..Extras::default()
    };

    begin(&user, &product, &quote, &extras).await
}

async fn published_bundle(path: &BundlePath) -> laravel::Result<(Organization, CourseBundle)> {
    let organization = Organization::query()
        .filter(Organization::slug.eq(path.organization.as_str()))
        .first()
        .await?
        .or_abort(404)?;
    let bundle = CourseBundle::query()
        .filter(CourseBundle::organization_id.eq(organization.id) & CourseBundle::slug.eq(path.bundle.as_str()))
        .first()
        .await?
        .or_abort(404)?;
    laravel::abort_if(!bundle.is_published(), 404)?;

    Ok((organization, bundle))
}
