use laravel::prelude::*;
use serde_json::json;

use crate::actions::{audit, messaging};
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct BlockUser {
    #[validate(required, exists(User::id))]
    user_id: i64,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<BlockUser>,
) -> laravel::Result<Redirect> {
    laravel::abort_if(form.user_id == user.id, 422)?;
    messaging::block(user.id, form.user_id).await?;
    audit::log(
        None,
        Some(user.id),
        "messaging.user_blocked",
        "user",
        form.user_id,
        json!({}),
    )
    .await?;

    Ok(Redirect::to("/dashboard/messages").with("status", "User blocked. They can no longer message you."))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(blocked_id): Params<i64>,
) -> laravel::Result<Redirect> {
    messaging::unblock(user.id, blocked_id).await?;

    Ok(Redirect::back().with("status", "User unblocked."))
}
