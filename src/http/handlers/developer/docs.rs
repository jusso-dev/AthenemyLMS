use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};

use crate::models::User;
use crate::support::developer::{openapi, organizations};

pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    if organizations::managed_by(&user, organizations::DEVELOPER)
        .await?
        .is_empty()
    {
        return Err(laravel::abort_with(
            403,
            "You need to be an organisation owner or admin.",
        ));
    }

    Ok(inertia::render(
        "developer/Docs",
        props! { spec => openapi::document() },
    ))
}
