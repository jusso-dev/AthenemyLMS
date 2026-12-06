use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{AdminPolicy, Organization, User};

#[laravel::query]
#[derive(Serialize)]
pub struct OrganizationFilters {
    #[validate(max_length(100))]
    pub search: Option<String>,
}

#[derive(Serialize)]
struct OrganizationRow {
    #[serde(flatten)]
    organization: Organization,
    members: u64,
    courses: u64,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<OrganizationFilters>,
) -> laravel::Result<Page> {
    user.authorize(AdminPolicy::administer, ()).await?;

    let search = filters.search.as_deref().map(str::trim).filter(|term| !term.is_empty());
    let page = Organization::query()
        .filter(search.map(|term| Organization::name.contains(term) | Organization::slug.contains(term)))
        .with_count((Organization::memberships, Organization::courses))
        .order_by(Organization::name)
        .order_by(Organization::id)
        .paginate(25)
        .await?
        .appends(&filters);
    let organizations = page.map(|organization| OrganizationRow {
        members: organization.memberships.count(),
        courses: organization.courses.count(),
        organization,
    });

    Ok(inertia::render(
        "admin/Organizations",
        props! { organizations, filters },
    ))
}
