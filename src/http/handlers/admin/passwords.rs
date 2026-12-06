use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::audit;
use crate::models::User;

#[laravel::input]
#[validate(authenticated, form = "password")]
pub struct UpdatePassword {
    #[validate(required, current_password)]
    current_password: Password,
    #[validate(required, password, confirmed)]
    password: Password,
}

/// Changing the hash signs out every other session and "remember me" cookie.
pub async fn update(auth: Auth<User>, Valid(form): Valid<UpdatePassword>) -> laravel::Result<Redirect> {
    auth.update_password(&form.password).await?;

    if let Some(user) = auth.user().await? {
        audit::log(None, Some(user.id), "user.password_changed", "user", user.id, json!({})).await?;
    }

    Ok(Redirect::back().with("status", "Password updated. Other devices have been signed out."))
}
