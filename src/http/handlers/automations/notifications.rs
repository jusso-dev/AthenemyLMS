use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{NotificationDelivery, User};

#[derive(Serialize)]
struct NotificationItem {
    id: i64,
    title: Option<String>,
    template: String,
    url: Option<String>,
    read_at: Option<Timestamp>,
    created_at: Timestamp,
}

#[laravel::query]
pub struct InboxFilters {
    #[default]
    unread: bool,
}

/// The signed-in user's in-app notifications, newest first.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    laravel::http::Query(filters): laravel::http::Query<InboxFilters>,
) -> laravel::Result<Page> {
    let mut query = inbox(&user);
    if filters.unread {
        query = query.filter(NotificationDelivery::read_at.is_null());
    }

    let notifications = query
        .order_by(NotificationDelivery::id.desc())
        .paginate(20)
        .await?
        .map(|delivery| NotificationItem {
            id: delivery.id,
            title: delivery.subject,
            template: delivery.template,
            url: delivery
                .metadata
                .as_ref()
                .and_then(|metadata| metadata.get("url"))
                .and_then(|url| url.as_str())
                .map(str::to_owned),
            read_at: delivery.read_at,
            created_at: delivery.created_at,
        });

    Ok(inertia::render(
        "notifications/Index",
        props! { notifications, unread_only => filters.unread },
    ))
}

pub async fn update(Authenticated(user): Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    let mut notification = inbox(&user)
        .filter(NotificationDelivery::id.eq(id))
        .first()
        .await?
        .or_abort(404)?;

    if notification.read_at.is_none() {
        update!(notification {
            read_at: laravel::now()
        })
        .await?;
    }

    Ok(Redirect::back())
}

pub async fn destroy(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    let count = update!(inbox(&user).filter(NotificationDelivery::read_at.is_null()) {
        read_at: laravel::now(),
    })
    .await?;
    inertia::flash(
        "toast",
        format!(
            "Marked {count} notification{} as read.",
            if count == 1 { "" } else { "s" }
        ),
    )?;

    Ok(Redirect::back())
}

fn inbox(user: &User) -> laravel::db::Builder<NotificationDelivery> {
    NotificationDelivery::query()
        .filter(NotificationDelivery::user_id.eq(user.id))
        .filter(NotificationDelivery::channel.eq("in_app"))
}
