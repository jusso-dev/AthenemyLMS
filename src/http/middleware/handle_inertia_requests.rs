use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{NotificationDelivery, Organization, OrganizationMembership, OrganizationRole, User};

pub struct HandleInertiaRequests;

#[derive(Serialize)]
struct OrganizationSummary {
    id: i64,
    name: String,
    slug: String,
    role: OrganizationRole,
}

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<User> = request.user().await?;
        let (organizations, unread_notifications) = match &user {
            Some(user) => (organizations_for(user.id).await?, unread_count(user.id).await?),
            None => (Vec::new(), 0),
        };

        Ok(props! {
            name => laravel::config().app.name.clone(),
            auth => serde_json::json!({ "user": user }),
            organizations,
            unread_notifications,
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }

    fn configure(&self, config: inertia::Config) -> inertia::Config {
        config.encrypt_history(laravel::config().app.url.starts_with("https://"))
    }
}

async fn organizations_for(user_id: i64) -> laravel::Result<Vec<OrganizationSummary>> {
    let memberships = OrganizationMembership::query()
        .filter(OrganizationMembership::user_id.eq(user_id))
        .with(OrganizationMembership::organization)
        .get()
        .await?;

    Ok(memberships
        .into_iter()
        .map(|membership| {
            let organization: &Organization = &membership.organization;
            OrganizationSummary {
                id: organization.id,
                name: organization.name.clone(),
                slug: organization.slug.clone(),
                role: membership.role,
            }
        })
        .collect())
}

async fn unread_count(user_id: i64) -> laravel::Result<u64> {
    NotificationDelivery::query()
        .filter(
            NotificationDelivery::user_id.eq(user_id)
                & NotificationDelivery::channel.eq("in_app")
                & NotificationDelivery::read_at.is_null(),
        )
        .count()
        .await
}
