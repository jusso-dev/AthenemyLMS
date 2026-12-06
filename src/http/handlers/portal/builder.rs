use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::organizations;
use crate::actions::portal::{self, BUTTON_STYLES, FONTS, THEME_MODES};
use crate::http::handlers::organizations::{OrganizationScope, managed};
use crate::models::{PortalBlock, PortalPage, User};

#[laravel::query]
pub struct BuilderQuery {
    pub organization: Option<i64>,
    pub page: Option<i64>,
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<BuilderQuery>,
) -> laravel::Result<Page> {
    let organization = managed(
        &user,
        OrganizationScope {
            organization: query.organization,
        }
        .organization,
    )
    .await?;
    let portal = portal::ensure(organization.id).await?;
    let pages = PortalPage::query()
        .filter(PortalPage::portal_id.eq(portal.id))
        .with(PortalPage::blocks.query(|blocks| blocks.order_by(PortalBlock::position).order_by(PortalBlock::id)))
        .order_by(PortalPage::id)
        .get()
        .await?;
    let selected_page_id = query
        .page
        .filter(|id| pages.iter().any(|page| page.id == *id))
        .or_else(|| pages.first().map(|page| page.id));
    let courses = portal::courses(organization.id, 24).await?;
    let privacy = organizations::privacy_settings(organization.id).await?;
    let theme = portal::draft_theme(&portal);
    let options = serde_json::json!({ "fonts": FONTS, "button_styles": BUTTON_STYLES, "theme_modes": THEME_MODES });

    Ok(inertia::render(
        "portal/Builder",
        props! { organization, portal, theme, pages, selected_page_id, courses, privacy, options },
    ))
}
