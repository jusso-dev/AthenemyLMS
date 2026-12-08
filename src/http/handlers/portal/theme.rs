use laravel::http::UploadedFile;
use laravel::model::update;
use laravel::prelude::*;
use laravel::storage;
use laravel::validation::invalid;
use serde_json::json;

use crate::actions::{audit, portal};
use crate::models::{Organization, OrganizationPolicy, User};

#[laravel::input]
#[validate(authenticated)]
pub struct ThemeForm {
    #[validate(required, hex_color)]
    primary_color: String,
    #[validate(required, hex_color)]
    accent_color: String,
    #[validate(required, one_of("sans", "serif", "mono", "rounded"))]
    font_family: String,
    #[validate(required, one_of("rounded", "pill", "square"))]
    button_style: String,
    #[validate(required, one_of("system", "light", "dark"))]
    theme_mode: String,
    #[validate(max_length(2000))]
    nav_links: Option<String>,
    #[validate(max_length(2000))]
    footer_links: Option<String>,
    #[validate(image, max_kilobytes(2048))]
    logo: Option<UploadedFile>,
    #[serde(default)]
    remove_logo: bool,
    #[serde(default)]
    include_instructor_courses: bool,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    organization: Organization,
    Valid(form): Valid<ThemeForm>,
) -> laravel::Result<Redirect> {
    OrganizationPolicy::require(&user, &organization, "portal.manage").await?;
    let mut portal = portal::ensure(organization.id).await?;

    let logo_url = match (&form.logo, form.remove_logo) {
        (Some(logo), _) => {
            let path = logo
                .store(format!("portals/{}", organization.id))
                .disk("public")
                .await?;
            Some(storage::disk("public")?.url(&path).await?)
        }
        (None, true) => None,
        (None, false) => portal.logo_url.clone(),
    };
    let nav_links = portal::parse_links(form.nav_links.as_deref().unwrap_or_default());
    let footer_links = portal::parse_links(form.footer_links.as_deref().unwrap_or_default());
    if form.nav_links.as_deref().is_some_and(|links| !links.trim().is_empty())
        && nav_links.as_array().is_some_and(Vec::is_empty)
    {
        invalid!(nav_links => "Enter one link per line as Label|/path or Label|https://example.com.");
    }

    update!(portal {
        primary_color: &form.primary_color,
        accent_color: &form.accent_color,
        font_family: &form.font_family,
        button_style: &form.button_style,
        theme_mode: &form.theme_mode,
        nav_links,
        footer_links,
        logo_url,
        include_instructor_courses: form.include_instructor_courses,
    })
    .await?;
    audit::log(
        Some(organization.id),
        Some(user.id),
        "portal.theme_updated",
        "organization_portal",
        portal.id,
        json!({ "theme": portal::draft_theme(&portal) }),
    )
    .await?;

    Ok(Redirect::back().with("status", "Theme saved as a draft. Publish to make it live."))
}
