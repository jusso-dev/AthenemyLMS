use laravel::db;
use serde::Serialize;

use crate::models::NotificationPreference;
use crate::support::developer::NOTIFICATION_CATEGORIES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    Email,
    InApp,
}

#[derive(Serialize)]
pub struct CategoryPreference {
    pub category: &'static str,
    pub label: &'static str,
    pub email: bool,
    pub in_app: bool,
}

/// Whether the user wants notifications in this category on this channel. No row means yes.
pub async fn allows(user_id: i64, category: &str, channel: Channel) -> laravel::Result<bool> {
    let preference = NotificationPreference::query()
        .filter(NotificationPreference::user_id.eq(user_id))
        .filter(NotificationPreference::category.eq(category))
        .first()
        .await?;

    Ok(preference.is_none_or(|preference| match channel {
        Channel::Email => preference.email,
        Channel::InApp => preference.in_app,
    }))
}

/// Every category with the user's current choice, defaulting to on.
pub async fn for_user(user_id: i64) -> laravel::Result<Vec<CategoryPreference>> {
    let saved = NotificationPreference::query()
        .filter(NotificationPreference::user_id.eq(user_id))
        .get()
        .await?;

    Ok(NOTIFICATION_CATEGORIES
        .iter()
        .map(|(category, label)| {
            let row = saved.iter().find(|row| row.category == *category);
            CategoryPreference {
                category,
                label,
                email: row.is_none_or(|row| row.email),
                in_app: row.is_none_or(|row| row.in_app),
            }
        })
        .collect())
}

pub async fn set(user_id: i64, category: &str, email: bool, in_app: bool) -> laravel::Result<()> {
    let now = laravel::now().timestamp();
    db::query!(
        "INSERT INTO notification_preferences (user_id, category, email, in_app, created_at, updated_at)
         VALUES ({user_id}, {category}, {email}, {in_app}, {now}, {now})
         ON CONFLICT (user_id, category) DO UPDATE SET email = {email}, in_app = {in_app}, updated_at = {now}"
    )
    .insert()
    .await?;
    Ok(())
}

/// Turns off email for one category, keeping the in-app choice.
pub async fn unsubscribe_email(user_id: i64, category: &str) -> laravel::Result<()> {
    let in_app = allows(user_id, category, Channel::InApp).await?;
    set(user_id, category, false, in_app).await
}
