use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::actions::{organizations, portal};
use crate::models::{
    Course, CourseStatus, CourseVisibility, Organization, OrganizationMembership, OrganizationPortal, PortalBlock,
    PortalBlockType, PortalPage, PortalPageType, PortalStatus, User,
};

#[derive(Deserialize)]
pub struct CourseParams {
    course_slug: String,
}

#[derive(Deserialize)]
pub struct PageParams {
    page_slug: String,
}

#[derive(Serialize)]
pub struct PortalOrganization {
    pub id: i64,
    pub name: String,
    pub slug: String,
    pub support_email: Option<String>,
}

#[derive(Serialize)]
pub struct RenderedPage {
    pub title: String,
    pub seo_title: Option<String>,
    pub seo_description: Option<String>,
    pub blocks: Vec<RenderedBlock>,
}

#[derive(Serialize)]
pub struct RenderedBlock {
    pub id: i64,
    #[serde(rename = "type")]
    pub kind: PortalBlockType,
    pub config: Value,
}

pub async fn home(auth: Auth<User>, organization: Organization) -> laravel::Result<Page> {
    let portal = published_portal(&organization).await?;
    let page = published_page(&portal, PortalPageQuery::Kind(PortalPageType::Home)).await?;

    render(auth.user().await?, &organization, &portal, page).await
}

pub async fn catalog(auth: Auth<User>, organization: Organization) -> laravel::Result<Page> {
    let portal = published_portal(&organization).await?;
    let viewer = auth.user().await?;
    abort_unless_catalog_visible(&organization, viewer.as_ref()).await?;
    let page = published_page(&portal, PortalPageQuery::Kind(PortalPageType::Catalog)).await?;

    render(viewer, &organization, &portal, page).await
}

pub async fn page(
    auth: Auth<User>,
    organization: Organization,
    Params(params): Params<PageParams>,
) -> laravel::Result<Page> {
    let portal = published_portal(&organization).await?;
    let page = published_page(&portal, PortalPageQuery::Slug(&params.page_slug)).await?;

    render(auth.user().await?, &organization, &portal, page).await
}

pub async fn course(
    auth: Auth<User>,
    organization: Organization,
    Params(params): Params<CourseParams>,
) -> laravel::Result<Page> {
    let portal = published_portal(&organization).await?;
    let viewer = auth.user().await?;
    abort_unless_catalog_visible(&organization, viewer.as_ref()).await?;
    let course = Course::query()
        .filter(Course::organization_id.eq(organization.id))
        .filter(Course::slug.eq(params.course_slug.as_str()))
        .filter(Course::status.eq(CourseStatus::Published))
        .filter(Course::visibility.eq(CourseVisibility::Public))
        .with(Course::instructor)
        .with_count(Course::sections)
        .first()
        .await?
        .or_abort(404)?;
    let theme = portal::published_theme(&portal);
    let organization = summary(&organization);
    let signed_in = viewer.is_some();

    Ok(inertia::render(
        "portal/Course",
        props! { organization, theme, course, signed_in },
    ))
}

pub enum PortalPageQuery<'a> {
    Kind(PortalPageType),
    Slug(&'a str),
}

pub async fn published_portal(organization: &Organization) -> laravel::Result<OrganizationPortal> {
    OrganizationPortal::query()
        .filter(OrganizationPortal::organization_id.eq(organization.id))
        .filter(OrganizationPortal::status.eq(PortalStatus::Published))
        .first()
        .await?
        .or_abort(404)
}

async fn published_page(portal: &OrganizationPortal, query: PortalPageQuery<'_>) -> laravel::Result<PortalPage> {
    let pages = PortalPage::query()
        .filter(PortalPage::portal_id.eq(portal.id))
        .filter(PortalPage::status.eq(PortalStatus::Published));
    let pages = match query {
        PortalPageQuery::Kind(kind) => pages.filter(PortalPage::kind.eq(kind)),
        PortalPageQuery::Slug(slug) => pages
            .filter(PortalPage::slug.eq(slug))
            .filter(PortalPage::kind.eq(PortalPageType::Custom)),
    };

    pages
        .with(PortalPage::blocks.query(|blocks| {
            blocks
                .filter(PortalBlock::published_config.is_not_null())
                .order_by(PortalBlock::position)
                .order_by(PortalBlock::id)
        }))
        .first()
        .await?
        .or_abort(404)
}

async fn render(
    viewer: Option<User>,
    organization: &Organization,
    portal: &OrganizationPortal,
    page: PortalPage,
) -> laravel::Result<Page> {
    let catalog_visible = catalog_visible(organization, viewer.as_ref()).await?;
    let blocks = page
        .blocks
        .iter()
        .map(|block| RenderedBlock {
            id: block.id,
            kind: block.kind,
            config: block.published_config.clone().unwrap_or(Value::Null),
        })
        .collect();
    let page = RenderedPage {
        title: page.published_title.clone().unwrap_or(page.title.clone()),
        seo_title: page.published_seo_title.clone(),
        seo_description: page.published_seo_description.clone(),
        blocks,
    };
    let courses = if catalog_visible {
        portal::courses(organization.id, 48).await?
    } else {
        Vec::new()
    };
    let theme = portal::published_theme(portal);
    let signed_in = viewer.is_some();
    let organization = summary(organization);

    Ok(inertia::render(
        "portal/Show",
        props! { organization, theme, page, courses, signed_in, catalog_visible, preview => false },
    ))
}

pub fn summary(organization: &Organization) -> PortalOrganization {
    PortalOrganization {
        id: organization.id,
        name: organization.name.clone(),
        slug: organization.slug.clone(),
        support_email: organization.support_email.clone(),
    }
}

/// Public catalogues can be switched off; members still see their organisation's courses.
pub async fn catalog_visible(organization: &Organization, viewer: Option<&User>) -> laravel::Result<bool> {
    if organizations::privacy_settings(organization.id)
        .await?
        .allow_public_catalog
    {
        return Ok(true);
    }

    Ok(match viewer {
        Some(user) => {
            user.is_admin()
                || OrganizationMembership::find_for(organization.id, user.id)
                    .await?
                    .is_some()
        }
        None => false,
    })
}

async fn abort_unless_catalog_visible(organization: &Organization, viewer: Option<&User>) -> laravel::Result<()> {
    laravel::abort_unless(catalog_visible(organization, viewer).await?, 404)
}
