use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::actions::audit;
use crate::actions::commerce::affiliates;
use crate::http::handlers::commerce::manage::authorize;
use crate::http::handlers::commerce::manage::coupons::back;
use crate::models::{Affiliate, User};

#[laravel::input]
#[validate(authenticated)]
pub struct AffiliateForm {
    #[validate(required)]
    pub organization_id: i64,
    #[validate(required, max_length(120))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(email, max_length(255))]
    pub email: Option<String>,
    #[transform(uppercase)]
    #[validate(required, min_length(3), max_length(40), alpha_dash)]
    pub code: String,
    #[validate(required, min_value(0), max_value(100))]
    pub commission_percent: i32,
    #[serde(default)]
    pub active: bool,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<AffiliateForm>,
) -> laravel::Result<Redirect> {
    let organization = authorize(&user, form.organization_id).await?;
    ensure_unique_code(&form.code, None).await?;

    let affiliate = create!(Affiliate {
        organization_id: organization.id,
        name: form.name.as_str(),
        email: form.email.clone(),
        code: affiliates::normalize(&form.code),
        commission_percent: form.commission_percent,
        active: form.active,
    })
    .await?;
    audit::log(
        Some(organization.id),
        Some(user.id),
        "commerce.affiliate.created",
        "affiliate",
        affiliate.id,
        json!({ "code": affiliate.code }),
    )
    .await?;

    Ok(back(organization.id).with("status", format!("Affiliate {} created.", affiliate.code)))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
    Valid(form): Valid<AffiliateForm>,
) -> laravel::Result<Redirect> {
    let mut affiliate = Affiliate::find(id).await?.or_abort(404)?;
    let organization = authorize(&user, affiliate.organization_id).await?;
    ensure_unique_code(&form.code, Some(affiliate.id)).await?;

    update!(affiliate {
        name: form.name.as_str(),
        email: form.email.clone(),
        code: affiliates::normalize(&form.code),
        commission_percent: form.commission_percent,
        active: form.active,
    })
    .await?;
    audit::log(
        Some(organization.id),
        Some(user.id),
        "commerce.affiliate.updated",
        "affiliate",
        affiliate.id,
        json!({ "code": affiliate.code, "commission_percent": affiliate.commission_percent }),
    )
    .await?;

    Ok(back(organization.id).with("status", format!("Affiliate {} updated.", affiliate.code)))
}

async fn ensure_unique_code(code: &str, except: Option<i64>) -> laravel::Result<()> {
    let taken = Affiliate::query()
        .filter(Affiliate::code.eq(affiliates::normalize(code)))
        .first()
        .await?
        .is_some_and(|existing| Some(existing.id) != except);
    if taken {
        invalid!(code => "That referral code is already taken.");
    }

    Ok(())
}
