use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::actions::audit;
use crate::http::handlers::commerce::manage::coupons::back;
use crate::http::handlers::commerce::manage::{authorize, cents};
use crate::models::{Course, CourseFunnel, User};

#[laravel::input]
#[validate(authenticated)]
pub struct FunnelForm {
    #[validate(required)]
    pub course_id: i64,
    pub bump_course_id: Option<i64>,
    #[validate(min_value(0))]
    pub bump_price: Option<Decimal>,
    #[validate(max_length(160))]
    pub bump_headline: Option<String>,
    pub upsell_course_id: Option<i64>,
    #[validate(min_value(0))]
    pub upsell_price: Option<Decimal>,
    #[validate(max_length(160))]
    pub upsell_headline: Option<String>,
}

/// Sets (or clears) a course's order bump and post-purchase upsell.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<FunnelForm>,
) -> laravel::Result<Redirect> {
    let course = Course::find(form.course_id).await?.or_abort(404)?;
    let organization = authorize(&user, course.organization_id.or_abort(404)?).await?;
    ensure_offer(&course, form.bump_course_id, "bump_course_id").await?;
    ensure_offer(&course, form.upsell_course_id, "upsell_course_id").await?;
    let bump_price_cents = form.bump_price.as_ref().map(cents).transpose()?;
    let upsell_price_cents = form.upsell_price.as_ref().map(cents).transpose()?;

    match CourseFunnel::for_course(course.id).await? {
        Some(mut funnel) => {
            update!(funnel {
                bump_course_id: form.bump_course_id,
                bump_price_cents,
                bump_headline: form.bump_headline.clone(),
                upsell_course_id: form.upsell_course_id,
                upsell_price_cents,
                upsell_headline: form.upsell_headline.clone(),
            })
            .await?;
        }
        None => {
            create!(CourseFunnel {
                course_id: course.id,
                bump_course_id: form.bump_course_id,
                bump_price_cents,
                bump_headline: form.bump_headline.clone(),
                upsell_course_id: form.upsell_course_id,
                upsell_price_cents,
                upsell_headline: form.upsell_headline.clone(),
            })
            .await?;
        }
    }
    audit::log(
        Some(organization.id),
        Some(user.id),
        "commerce.funnel.updated",
        "course",
        course.id,
        json!({ "bump_course_id": form.bump_course_id, "upsell_course_id": form.upsell_course_id }),
    )
    .await?;

    Ok(back(organization.id).with("status", format!("Checkout offers for {} saved.", course.title)))
}

async fn ensure_offer(course: &Course, offered_id: Option<i64>, field: &'static str) -> laravel::Result<()> {
    let Some(offered_id) = offered_id else {
        return Ok(());
    };
    let valid = offered_id != course.id
        && Course::find(offered_id)
            .await?
            .is_some_and(|offered| offered.organization_id == course.organization_id);
    if !valid {
        invalid!(field.to_string() => "Offer another course from this organisation.");
    }

    Ok(())
}
