use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions;
use crate::http::handlers::organizations::members;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct NewOrganization {
    #[validate(required, min_length(2), max_length(120))]
    name: String,
    #[transform(lowercase)]
    #[validate(email, max_length(255))]
    support_email: Option<String>,
}

pub async fn create() -> Page {
    inertia::render("organizations/Onboarding", props! {})
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<NewOrganization>,
) -> laravel::Result<Redirect> {
    let organization = actions::organizations::create(&user, &form.name, form.support_email.as_deref()).await?;

    Ok(
        Redirect::to(route!(members::index, organization = organization.id)?).with(
            "status",
            format!("{} is ready. Invite your team to get started.", organization.name),
        ),
    )
}
