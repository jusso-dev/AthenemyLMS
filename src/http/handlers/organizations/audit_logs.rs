use laravel::db::Builder;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::civil::Date;
use serde::Serialize;

use crate::http::handlers::organizations::{managed, members};
use crate::models::{AuditLog, Organization, User};

#[laravel::query]
#[derive(Serialize)]
pub struct AuditFilters {
    pub organization: Option<i64>,
    #[validate(max_length(100))]
    pub action: Option<String>,
    pub actor: Option<i64>,
    pub from: Option<Date>,
    pub to: Option<Date>,
}

#[derive(Serialize)]
struct Actor {
    id: i64,
    name: String,
    email: String,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<AuditFilters>,
) -> laravel::Result<Page> {
    let organization = managed(&user, filters.organization, "audit.read").await?;
    let logs = filtered(&organization, &filters)?
        .with(AuditLog::actor)
        .latest(AuditLog::created_at)
        .order_by(AuditLog::id.desc())
        .paginate(50)
        .await?
        .appends(&filters);
    let actions = AuditLog::query()
        .filter(AuditLog::organization_id.eq(organization.id))
        .distinct()
        .order_by(AuditLog::action)
        .pluck(AuditLog::action)
        .await?;
    let actors = actors(&organization).await?;
    let viewer_role = members::viewer_role(&user, &organization).await?;

    Ok(inertia::render(
        "organizations/AuditLog",
        props! { organization, logs, actions, actors, filters, viewer_role },
    ))
}

/// Scopes the audit log to one organisation and applies the viewer's filters.
pub fn filtered(organization: &Organization, filters: &AuditFilters) -> laravel::Result<Builder<AuditLog>> {
    let from = filters
        .from
        .map(|date| date.in_tz("UTC"))
        .transpose()?
        .map(|day| day.timestamp());
    let until = filters
        .to
        .map(|date| date.tomorrow().and_then(|day| day.in_tz("UTC")))
        .transpose()?
        .map(|day| day.timestamp());

    Ok(AuditLog::query()
        .filter(AuditLog::organization_id.eq(organization.id))
        .filter(filters.action.as_deref().map(|action| AuditLog::action.eq(action)))
        .filter(filters.actor.map(|actor| AuditLog::actor_id.eq(actor)))
        .filter(from.map(|from| AuditLog::created_at.ge(from)))
        .filter(until.map(|until| AuditLog::created_at.lt(until))))
}

async fn actors(organization: &Organization) -> laravel::Result<Vec<Actor>> {
    let ids = AuditLog::query()
        .filter(AuditLog::organization_id.eq(organization.id))
        .filter(AuditLog::actor_id.is_not_null())
        .distinct()
        .pluck(AuditLog::actor_id)
        .await?;
    let ids: Vec<i64> = ids.into_iter().flatten().collect();

    Ok(User::query()
        .filter(User::id.is_in(ids))
        .order_by(User::name)
        .get()
        .await?
        .into_iter()
        .map(|user| Actor {
            id: user.id,
            name: user.name,
            email: user.email,
        })
        .collect())
}
