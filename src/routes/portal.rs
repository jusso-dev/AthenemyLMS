use laravel::auth::Authenticate;
use laravel::prelude::*;

use crate::http::handlers::portal::{
    block_positions, blocks, builder, embeds, pages, previews, public, publications, theme,
};

/// Routes owned by the `portal` slice. Registered on the `web` group in `src/app.rs`.
pub fn routes(route: &mut Router) {
    route.get("/s/{organization:slug}", public::home);
    route.get("/s/{organization:slug}/courses", public::catalog);
    route.get("/s/{organization:slug}/courses/{course_slug}", public::course);
    route.get("/s/{organization:slug}/p/{page_slug}", public::page);
    route.get("/embed/{organization:slug}/courses", embeds::show);

    route.middleware(Authenticate).group(|route| {
        route.get("/dashboard/site", builder::show);
        route.put("/dashboard/organizations/{organization}/portal/theme", theme::update);
        route.post(
            "/dashboard/organizations/{organization}/portal/publication",
            publications::store,
        );
        route.delete(
            "/dashboard/organizations/{organization}/portal/publication",
            publications::destroy,
        );
        route.post("/dashboard/organizations/{organization}/portal/pages", pages::store);

        route.put("/dashboard/site/pages/{portal_page}", pages::update);
        route.delete("/dashboard/site/pages/{portal_page}", pages::destroy);
        route.get("/dashboard/site/pages/{portal_page}/preview", previews::show);
        route.post("/dashboard/site/pages/{portal_page}/blocks", blocks::store);

        route.put("/dashboard/site/blocks/{portal_block}", blocks::update);
        route.delete("/dashboard/site/blocks/{portal_block}", blocks::destroy);
        route.put(
            "/dashboard/site/blocks/{portal_block}/position",
            block_positions::update,
        );
    });
}
