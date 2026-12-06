use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::automations::preferences;
use crate::models::User;
use crate::support::developer::is_notification_category;

pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let preferences = preferences::for_user(user.id).await?;

    Ok(inertia::render("notifications/Preferences", props! { preferences }))
}

#[laravel::input]
#[validate(authenticated)]
pub struct PreferencesForm {
    #[serde(default)]
    #[validate(max_items(20), each(max_length(40)))]
    email: Vec<String>,
    #[serde(default)]
    #[validate(max_items(20), each(max_length(40)))]
    in_app: Vec<String>,
}

/// Saves the full grid: categories listed under a channel are on, the rest off.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<PreferencesForm>,
) -> laravel::Result<Redirect> {
    for category in preferences::for_user(user.id).await? {
        preferences::set(
            user.id,
            category.category,
            form.email.iter().any(|chosen| chosen == category.category),
            form.in_app.iter().any(|chosen| chosen == category.category),
        )
        .await?;
    }
    inertia::flash("toast", "Notification preferences saved.")?;

    Ok(Redirect::to("/dashboard/notifications/preferences"))
}

/// One-click unsubscribe from an email's signed link; works without signing in.
pub async fn unsubscribe(Params((user_id, category)): Params<(i64, String)>) -> laravel::Result<Page> {
    if !is_notification_category(&category) || User::find(user_id).await?.is_none() {
        return Err(laravel::abort(404));
    }
    preferences::unsubscribe_email(user_id, &category).await?;

    Ok(inertia::render("notifications/Unsubscribed", props! { category }))
}

/// RFC 8058 one-click `POST` from mail clients.
pub async fn unsubscribe_post(Params((user_id, category)): Params<(i64, String)>) -> laravel::Result<StatusCode> {
    if !is_notification_category(&category) || User::find(user_id).await?.is_none() {
        return Err(laravel::abort(404));
    }
    preferences::unsubscribe_email(user_id, &category).await?;
    Ok(StatusCode::NO_CONTENT)
}
