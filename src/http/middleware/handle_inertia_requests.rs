use laravel::config::broadcasting::ConnectionConfig;
use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::actions::{messaging, organizations};
use crate::models::{NotificationDelivery, Organization, OrganizationMembership, OrganizationRole, User};
use crate::support::i18n;

pub struct HandleInertiaRequests;

#[derive(Serialize)]
struct OrganizationSummary {
    id: i64,
    name: String,
    slug: String,
    role: OrganizationRole,
    capabilities: Vec<&'static str>,
}

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<User> = request.user().await?;
        let (organizations, unread_notifications, unread_messages) = match &user {
            Some(user) => (
                organizations_for(user.id).await?,
                unread_count(user.id).await?,
                messaging::unread_count(user.id).await?,
            ),
            None => (Vec::new(), 0, 0),
        };
        let locale = match &user {
            Some(user) => i18n::resolve(user).await?,
            None => i18n::from_accept_language(request.header("accept-language")),
        };

        Ok(props! {
            name => laravel::config().app.name.clone(),
            auth => serde_json::json!({ "user": user }),
            organizations,
            unread_notifications,
            unread_messages,
            dir => i18n::direction(&locale),
            locale,
            locales => i18n::LOCALES,
            realtime => realtime_config(),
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

/// The Reverb connection the browser should use, when broadcasting goes through Reverb;
/// otherwise the client falls back to polling.
fn realtime_config() -> Option<serde_json::Value> {
    let config = &laravel::config().broadcasting;
    let Some(ConnectionConfig::Reverb(reverb)) = config.connections.get(&config.default) else {
        return None;
    };
    let endpoint = url::Url::parse(&reverb.endpoint).ok()?;

    Some(serde_json::json!({
        "key": reverb.key,
        "host": endpoint.host_str(),
        "port": endpoint.port_or_known_default(),
        "scheme": endpoint.scheme(),
    }))
}

async fn organizations_for(user_id: i64) -> laravel::Result<Vec<OrganizationSummary>> {
    let memberships = OrganizationMembership::query()
        .filter(OrganizationMembership::user_id.eq(user_id))
        .with(OrganizationMembership::organization)
        .get()
        .await?;

    let mut summaries = Vec::with_capacity(memberships.len());
    for membership in memberships {
        let organization: &Organization = &membership.organization;
        summaries.push(OrganizationSummary {
            id: organization.id,
            name: organization.name.clone(),
            slug: organization.slug.clone(),
            role: membership.role,
            capabilities: organizations::capabilities_of(&membership).await?,
        });
    }

    Ok(summaries)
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
