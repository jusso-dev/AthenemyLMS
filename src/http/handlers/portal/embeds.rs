use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::portal;
use crate::http::handlers::portal::public::{catalog_visible, published_portal, summary};
use crate::models::Organization;

#[laravel::query]
pub struct EmbedOptions {
    #[default = 6]
    #[validate(min_value(1), max_value(24))]
    pub limit: u64,
    #[validate(one_of("grid", "list"))]
    pub layout: Option<String>,
}

/// An iframe-friendly course list; its route skips `SecurityHeaders` so other sites may frame it.
pub async fn show(organization: Organization, Query(options): Query<EmbedOptions>) -> laravel::Result<Page> {
    let portal = published_portal(&organization).await?;
    laravel::abort_unless(catalog_visible(&organization, None).await?, 404)?;

    let courses = portal::courses(&portal, options.limit).await?;
    let theme = portal::published_theme(&portal);
    let layout = options.layout.unwrap_or_else(|| "grid".into());
    let base_url = laravel::config().app.url.trim_end_matches('/').to_owned();
    let organization = summary(&organization);

    Ok(inertia::render(
        "portal/Embed",
        props! { organization, theme, courses, layout, base_url },
    )
    .with_headers([
        ("content-security-policy", "frame-ancestors *"),
        ("x-content-type-options", "nosniff"),
    ]))
}
