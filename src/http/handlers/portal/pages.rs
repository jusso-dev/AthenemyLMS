use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::actions::{audit, portal};
use crate::http::handlers::portal::authorize_page;
use crate::models::{Organization, OrganizationPolicy, PortalBlockType, PortalPage, PortalPageType, User};

#[laravel::input]
#[validate(authenticated)]
pub struct NewPage {
    #[validate(required, max_length(120))]
    title: String,
    #[transform(lowercase)]
    #[validate(required, max_length(60), alpha_dash, ascii, not_one_of("home", "courses", "embed"))]
    slug: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct PageForm {
    #[validate(required, max_length(120))]
    title: String,
    #[validate(max_length(120))]
    seo_title: Option<String>,
    #[validate(max_length(300))]
    seo_description: Option<String>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    organization: Organization,
    Valid(form): Valid<NewPage>,
) -> laravel::Result<Redirect> {
    OrganizationPolicy::require(&user, &organization, "portal.manage").await?;
    let portal = portal::ensure(organization.id).await?;

    if PortalPage::query()
        .filter(PortalPage::portal_id.eq(portal.id))
        .filter(PortalPage::slug.eq(form.slug.as_str()))
        .exists()
        .await?
    {
        invalid!(slug => "A page with that address already exists.");
    }

    let page = portal::create_page(&portal, PortalPageType::Custom, &form.slug, &form.title).await?;
    portal::add_block(&page, PortalBlockType::RichText, 0).await?;
    audit::log(
        Some(organization.id),
        Some(user.id),
        "portal.page_created",
        "portal_page",
        page.id,
        json!({ "slug": page.slug, "title": page.title }),
    )
    .await?;

    Ok(Redirect::to(format!(
        "/dashboard/site?organization={}&page={}",
        organization.id, page.id
    ))
    .with("status", "Page created."))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut page: PortalPage,
    Valid(form): Valid<PageForm>,
) -> laravel::Result<Redirect> {
    let (organization, _) = authorize_page(&user, &page).await?;

    update!(page {
        title: &form.title,
        seo_title: form.seo_title.as_deref(),
        seo_description: form.seo_description.as_deref(),
    })
    .await?;
    audit::log(
        Some(organization.id),
        Some(user.id),
        "portal.page_updated",
        "portal_page",
        page.id,
        json!({ "title": page.title }),
    )
    .await?;

    Ok(Redirect::back().with("status", "Page saved as a draft."))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, page: PortalPage) -> laravel::Result<Redirect> {
    let (organization, _) = authorize_page(&user, &page).await?;

    if page.kind != PortalPageType::Custom {
        return Ok(Redirect::back().with("status", "The homepage and catalogue can't be deleted."));
    }

    let (id, slug) = (page.id, page.slug.clone());
    page.delete().await?;
    audit::log(
        Some(organization.id),
        Some(user.id),
        "portal.page_deleted",
        "portal_page",
        id,
        json!({ "slug": slug }),
    )
    .await?;

    Ok(Redirect::to(format!("/dashboard/site?organization={}", organization.id)).with("status", "Page deleted."))
}
