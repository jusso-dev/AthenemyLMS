use laravel::hash::Password;
use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::two_factor;
use crate::models::User;

#[laravel::input]
#[validate(authenticated, form = "two_factor")]
pub struct ConfirmTwoFactor {
    #[validate(required, max_length(16))]
    code: String,
}

#[laravel::input]
#[validate(authenticated, form = "disable_two_factor")]
pub struct DisableTwoFactor {
    #[validate(required, current_password)]
    password: Password,
}

/// Starts enrolment with a new unconfirmed secret.
pub async fn store(Authenticated(mut user): Authenticated<User>) -> laravel::Result<Redirect> {
    two_factor::begin(&mut user).await?;

    Ok(Redirect::back().with("status", "Scan the QR code, then enter a code to finish."))
}

/// Confirms enrolment with a code from the authenticator, then shows recovery codes once.
pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<ConfirmTwoFactor>,
) -> laravel::Result<Redirect> {
    let Some(codes) = two_factor::confirm(&mut user, &form.code).await? else {
        invalid!(code => "That code isn't valid. Check your device's clock and try again.");
    };
    inertia::flash("recovery_codes", codes)?;

    Ok(Redirect::back().with("status", "Two-factor authentication is on."))
}

pub async fn destroy(
    Authenticated(mut user): Authenticated<User>,
    Valid(_form): Valid<DisableTwoFactor>,
) -> laravel::Result<Redirect> {
    two_factor::disable(&mut user).await?;

    Ok(Redirect::back().with("status", "Two-factor authentication is off."))
}
