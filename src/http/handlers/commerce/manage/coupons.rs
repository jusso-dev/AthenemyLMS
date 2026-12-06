use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde_json::json;

use crate::actions::audit;
use crate::http::handlers::commerce::manage::{authorize, cents};
use crate::models::{CommerceCoupon, DiscountType, User};

#[laravel::input]
#[validate(authenticated)]
pub struct CouponForm {
    #[validate(required)]
    pub organization_id: i64,
    #[transform(uppercase)]
    #[validate(required, min_length(3), max_length(40), alpha_dash)]
    pub code: String,
    #[validate(required)]
    pub discount_type: DiscountType,
    #[validate(min_value(1), max_value(100))]
    pub percent_off: Option<i32>,
    #[validate(min_value(0))]
    pub amount_off: Option<Decimal>,
    #[transform(lowercase)]
    #[validate(required, min_length(3), max_length(3))]
    pub currency: String,
    #[serde(default)]
    pub active: bool,
    pub starts_at: Option<Timestamp>,
    pub ends_at: Option<Timestamp>,
    #[validate(min_value(1))]
    pub max_redemptions: Option<i32>,
}

impl CouponForm {
    fn amounts(&self) -> laravel::Result<(Option<i32>, Option<i32>)> {
        match self.discount_type {
            DiscountType::Percent => match self.percent_off {
                Some(percent) => Ok((Some(percent), None)),
                None => invalid!(percent_off => "Enter a percentage between 1 and 100."),
            },
            DiscountType::Amount => match &self.amount_off {
                Some(amount) => Ok((None, Some(cents(amount)?))),
                None => invalid!(amount_off => "Enter the amount to take off."),
            },
        }
    }

    fn validate_window(&self) -> laravel::Result<()> {
        if let (Some(starts), Some(ends)) = (self.starts_at, self.ends_at)
            && ends <= starts
        {
            invalid!(ends_at => "The end must be after the start.");
        }

        Ok(())
    }
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<CouponForm>,
) -> laravel::Result<Redirect> {
    let organization = authorize(&user, form.organization_id).await?;
    let (percent_off, amount_off_cents) = form.amounts()?;
    form.validate_window()?;
    if CommerceCoupon::find_code(organization.id, &form.code).await?.is_some() {
        invalid!(code => "A coupon with that code already exists.");
    }

    let coupon = create!(CommerceCoupon {
        organization_id: organization.id,
        code: form.code.as_str(),
        discount_type: form.discount_type,
        percent_off,
        amount_off_cents,
        currency: form.currency.as_str(),
        active: form.active,
        starts_at: form.starts_at,
        ends_at: form.ends_at,
        max_redemptions: form.max_redemptions,
    })
    .await?;

    audit::log(
        Some(organization.id),
        Some(user.id),
        "commerce.coupon.created",
        "commerce_coupon",
        coupon.id,
        json!({ "code": coupon.code }),
    )
    .await?;

    Ok(back(organization.id).with("status", format!("Coupon {} created.", coupon.code)))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
    Valid(form): Valid<CouponForm>,
) -> laravel::Result<Redirect> {
    let mut coupon = CommerceCoupon::find(id).await?.or_abort(404)?;
    let organization = authorize(&user, coupon.organization_id).await?;
    let (percent_off, amount_off_cents) = form.amounts()?;
    form.validate_window()?;
    if let Some(existing) = CommerceCoupon::find_code(organization.id, &form.code).await?
        && existing.id != coupon.id
    {
        invalid!(code => "A coupon with that code already exists.");
    }

    update!(coupon {
        code: form.code.as_str(),
        discount_type: form.discount_type,
        percent_off,
        amount_off_cents,
        currency: form.currency.as_str(),
        active: form.active,
        starts_at: form.starts_at,
        ends_at: form.ends_at,
        max_redemptions: form.max_redemptions,
    })
    .await?;

    audit::log(
        Some(organization.id),
        Some(user.id),
        "commerce.coupon.updated",
        "commerce_coupon",
        coupon.id,
        json!({ "code": coupon.code }),
    )
    .await?;

    Ok(back(organization.id).with("status", format!("Coupon {} updated.", coupon.code)))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    let coupon = CommerceCoupon::find(id).await?.or_abort(404)?;
    let organization = authorize(&user, coupon.organization_id).await?;

    coupon.clone().delete().await?;
    audit::log(
        Some(organization.id),
        Some(user.id),
        "commerce.coupon.deleted",
        "commerce_coupon",
        coupon.id,
        json!({ "code": coupon.code }),
    )
    .await?;

    Ok(back(organization.id).with("status", format!("Coupon {} deleted.", coupon.code)))
}

pub(crate) fn back(organization_id: i64) -> Redirect {
    Redirect::to(format!("/dashboard/commerce?organization={organization_id}"))
}
