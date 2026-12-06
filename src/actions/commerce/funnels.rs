use serde::Serialize;

use crate::actions::commerce::checkout::Bump;
use crate::models::{Course, CourseFunnel, Enrollment, Payment, PaymentStatus, User};

/// An add-on or upsell offer as shown to the buyer.
#[derive(Clone, Debug, Serialize)]
pub struct Offer {
    pub course_id: i64,
    pub title: String,
    pub slug: String,
    pub headline: String,
    pub price_cents: i32,
    pub list_price_cents: i32,
    pub currency: String,
}

/// The order bump offered when buying `course`, unless the buyer already has the add-on.
pub async fn bump_offer(course: &Course, buyer: &User) -> laravel::Result<Option<Offer>> {
    let Some(funnel) = CourseFunnel::for_course(course.id).await? else {
        return Ok(None);
    };
    offer(
        course,
        buyer,
        funnel.bump_course_id,
        funnel.bump_price_cents,
        funnel.bump_headline,
        "Add this to your order",
    )
    .await
}

/// The post-purchase upsell for a paid course payment.
pub async fn upsell_offer(payment: &Payment, buyer: &User) -> laravel::Result<Option<Offer>> {
    let Some(course_id) = payment.course_id.filter(|_| is_settled(payment)) else {
        return Ok(None);
    };
    let course = Course::find_or_fail(course_id).await?;
    let Some(funnel) = CourseFunnel::for_course(course.id).await? else {
        return Ok(None);
    };
    offer(
        &course,
        buyer,
        funnel.upsell_course_id,
        funnel.upsell_price_cents,
        funnel.upsell_headline,
        "One more thing before you start",
    )
    .await
}

/// Resolves the buyer's chosen bump; a stale or missing offer is silently dropped.
pub async fn chosen_bump(course: &Course, buyer: &User, add_bump: bool) -> laravel::Result<Option<Bump>> {
    if !add_bump {
        return Ok(None);
    }
    let Some(offer) = bump_offer(course, buyer).await? else {
        return Ok(None);
    };

    Ok(Some(Bump {
        course: Course::find_or_fail(offer.course_id).await?,
        price_cents: offer.price_cents,
    }))
}

fn is_settled(payment: &Payment) -> bool {
    matches!(payment.status, PaymentStatus::Paid | PaymentStatus::PartiallyRefunded)
}

async fn offer(
    course: &Course,
    buyer: &User,
    offered_id: Option<i64>,
    price_cents: Option<i32>,
    headline: Option<String>,
    fallback_headline: &str,
) -> laravel::Result<Option<Offer>> {
    let Some(offered_id) = offered_id.filter(|id| *id != course.id) else {
        return Ok(None);
    };
    let Some(offered) = Course::find(offered_id).await? else {
        return Ok(None);
    };
    let sellable = offered.is_published()
        && offered.organization_id == course.organization_id
        && offered.currency.eq_ignore_ascii_case(&course.currency);
    if !sellable || Enrollment::has_access(buyer.id, offered.id).await? {
        return Ok(None);
    }

    Ok(Some(Offer {
        course_id: offered.id,
        title: offered.title.clone(),
        slug: offered.slug.clone(),
        headline: headline
            .filter(|text| !text.trim().is_empty())
            .unwrap_or_else(|| fallback_headline.to_owned()),
        price_cents: price_cents
            .unwrap_or(offered.price_cents)
            .clamp(0, offered.price_cents.max(0)),
        list_price_cents: offered.price_cents,
        currency: offered.currency.to_lowercase(),
    }))
}
