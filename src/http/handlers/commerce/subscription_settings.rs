use laravel::model::update;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::audit;
use crate::http::handlers::commerce::manage::{authorize, coupons::back};
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct EmailSettings {
    #[validate(required)]
    pub organization_id: i64,
    #[serde(default)]
    pub enrollment_emails_enabled: bool,
}

/// Turns the built-in enrolment confirmation email on or off for an organisation.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<EmailSettings>,
) -> laravel::Result<Redirect> {
    let mut organization = authorize(&user, input.organization_id).await?;
    update!(organization {
        enrollment_emails_enabled: input.enrollment_emails_enabled
    })
    .await?;

    audit::log(
        Some(organization.id),
        Some(user.id),
        "commerce.enrollment_emails.updated",
        "organization",
        organization.id,
        json!({ "enabled": input.enrollment_emails_enabled }),
    )
    .await?;

    Ok(back(organization.id).with("status", "Enrolment email setting saved."))
}
