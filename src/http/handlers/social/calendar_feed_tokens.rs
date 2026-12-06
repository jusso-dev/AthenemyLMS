use laravel::inertia;
use laravel::prelude::*;

use super::calendar;
use crate::actions::calendar_feeds;
use crate::models::User;

/// Regenerates the user's private calendar feed link. The previous link stops working at once.
pub async fn store(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    let token = calendar_feeds::rotate(&user).await?;

    inertia::flash("feed_url", calendar::feed_url(&token))?;
    inertia::flash(
        "toast",
        "New calendar link created. Update any calendar apps subscribed to the old one.",
    )?;
    Ok(redirect!(calendar::show))
}
