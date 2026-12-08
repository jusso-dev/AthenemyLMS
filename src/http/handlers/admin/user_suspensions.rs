use laravel::model::update;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::audit;
use crate::models::{AdminPolicy, User};

pub async fn store(Authenticated(admin): Authenticated<User>, mut user: User) -> laravel::Result<Redirect> {
    admin.authorize(AdminPolicy::administer, ()).await?;
    laravel::abort_if(user.id == admin.id, 403)?;

    update!(user {
        suspended_at: laravel::now()
    })
    .await?;
    audit::log(
        None,
        Some(admin.id),
        "user.suspended",
        "user",
        user.id,
        json!({ "email": user.email }),
    )
    .await?;

    Ok(Redirect::back().with("status", format!("{} has been suspended.", user.name)))
}

pub async fn destroy(Authenticated(admin): Authenticated<User>, mut user: User) -> laravel::Result<Redirect> {
    admin.authorize(AdminPolicy::administer, ()).await?;

    update!(user {
        suspended_at: None::<laravel::time::Timestamp>
    })
    .await?;
    audit::log(
        None,
        Some(admin.id),
        "user.unsuspended",
        "user",
        user.id,
        json!({ "email": user.email }),
    )
    .await?;

    Ok(Redirect::back().with("status", format!("{} can sign in again.", user.name)))
}
