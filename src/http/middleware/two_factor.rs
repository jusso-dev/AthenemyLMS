use laravel::auth::Auth;
use laravel::http::{Next, Request, Response, middleware};
use laravel::prelude::*;

use crate::actions::two_factor;
use crate::models::User;

/// Sends owners and admins of organisations that require MFA to enrol before any admin page.
#[middleware]
pub async fn require_two_factor(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    if let Some(user) = auth.user().await?
        && two_factor::enrolment_required(&user).await?
    {
        return Ok(Redirect::to("/dashboard/settings")
            .with(
                "status",
                "Your organisation requires two-factor authentication. Set it up to continue.",
            )
            .into_response());
    }

    Ok(next.run(request).await)
}
