use laravel::auth::Auth;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::invalid;

use crate::actions::two_factor;
use crate::http::handlers::{auth::sessions, dashboard};
use crate::models::User;

pub const PENDING_USER: &str = "two_factor.user_id";
pub const PENDING_REMEMBER: &str = "two_factor.remember";

#[laravel::input]
#[validate(anyone)]
pub struct Challenge {
    #[validate(required, max_length(32))]
    code: String,
}

pub async fn create(session: Session) -> laravel::Result<Response> {
    if session.get::<i64>(PENDING_USER).is_none() {
        return Ok(redirect!(sessions::create).into_response());
    }

    Ok(inertia::render("auth/TwoFactorChallenge", props! {}).into_response())
}

pub async fn store(auth: Auth<User>, session: Session, Valid(form): Valid<Challenge>) -> laravel::Result<Redirect> {
    let Some(user_id) = session.get::<i64>(PENDING_USER) else {
        return Ok(redirect!(sessions::create));
    };
    let limit = Limit::per_minute(5);
    let key = format!("two-factor:{user_id}");
    rate_limit::check(&key, limit).await??;

    let Some(mut user) = User::find(user_id).await?.filter(|user| user.suspended_at.is_none()) else {
        session.forget(PENDING_USER);
        return Ok(redirect!(sessions::create));
    };
    if !two_factor::passes_challenge(&mut user, &form.code).await? {
        rate_limit::hit(&key, limit).await?;
        invalid!(code => "That code isn't valid. Try again or use a recovery code.");
    }

    rate_limit::clear(&key).await?;
    let remember = session.pull::<bool>(PENDING_REMEMBER).unwrap_or(false);
    session.forget(PENDING_USER);
    auth.login(&user).remember(remember).await?;

    Ok(Redirect::intended(dashboard::show, ()))
}
