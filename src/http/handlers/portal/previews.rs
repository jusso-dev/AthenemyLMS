use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::Value;

use crate::actions::portal;
use crate::http::handlers::portal::authorize_page;
use crate::http::handlers::portal::public::{RenderedBlock, RenderedPage, summary};
use crate::models::{PortalBlock, PortalPage, User};

/// Renders a page's draft content with the draft theme, for the builder's preview frame.
pub async fn show(Authenticated(user): Authenticated<User>, page: PortalPage) -> laravel::Result<Page> {
    let (organization, portal) = authorize_page(&user, &page).await?;
    let blocks = PortalBlock::query()
        .filter(PortalBlock::page_id.eq(page.id))
        .order_by(PortalBlock::position)
        .order_by(PortalBlock::id)
        .get()
        .await?
        .into_iter()
        .map(|block| RenderedBlock {
            id: block.id,
            kind: block.kind,
            config: block.config,
        })
        .collect();
    let page = RenderedPage {
        title: page.title,
        seo_title: page.seo_title,
        seo_description: page.seo_description,
        blocks,
    };
    let courses = portal::courses(organization.id, 48).await?;
    let theme = serde_json::to_value(portal::draft_theme(&portal)).unwrap_or(Value::Null);
    let organization = summary(&organization);

    Ok(inertia::render(
        "portal/Show",
        props! { organization, theme, page, courses, signed_in => true, catalog_visible => true, preview => true },
    ))
}
