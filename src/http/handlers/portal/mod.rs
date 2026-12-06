pub mod block_positions;
pub mod blocks;
pub mod builder;
pub mod embeds;
pub mod pages;
pub mod previews;
pub mod public;
pub mod publications;
pub mod theme;

use laravel::prelude::*;

use crate::models::{Organization, OrganizationPolicy, OrganizationPortal, PortalBlock, PortalPage, User};

/// Loads a page's portal and organisation, then checks the user may manage it.
pub async fn authorize_page(user: &User, page: &PortalPage) -> laravel::Result<(Organization, OrganizationPortal)> {
    let portal = OrganizationPortal::find_or_fail(page.portal_id).await?;
    let organization = Organization::find_or_fail(portal.organization_id).await?;
    user.authorize(OrganizationPolicy::manage, &organization).await?;

    Ok((organization, portal))
}

pub async fn authorize_block(user: &User, block: &PortalBlock) -> laravel::Result<(Organization, PortalPage)> {
    let page = PortalPage::find_or_fail(block.page_id).await?;
    let (organization, _) = authorize_page(user, &page).await?;

    Ok((organization, page))
}
