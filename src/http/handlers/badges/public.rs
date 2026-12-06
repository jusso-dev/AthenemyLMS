//! Public Open Badges documents for badge classes and issuers.

use laravel::prelude::*;

use super::assertions::{image_response, ld_json};
use crate::actions::badges;
use crate::models::{BadgeClass, Organization};
use crate::support::badges as open_badges;

pub async fn class(Params(uuid): Params<String>) -> laravel::Result<Response> {
    let badge = find(&uuid).await?;
    let organization = badges::organization(&badge).await?;

    Ok(ld_json(open_badges::class_json(&badge, organization.as_ref())))
}

pub async fn image(Params(uuid): Params<String>) -> laravel::Result<Response> {
    let badge = find(&uuid).await?;
    let (bytes, kind) = badges::image(&badge).await?;

    Ok(image_response(bytes, kind))
}

pub async fn site_issuer() -> Response {
    ld_json(open_badges::issuer_json(None))
}

pub async fn issuer(Params(slug): Params<String>) -> laravel::Result<Response> {
    let organization = Organization::query()
        .filter(Organization::slug.eq(slug.as_str()))
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))?;

    Ok(ld_json(open_badges::issuer_json(Some(&organization))))
}

async fn find(uuid: &str) -> laravel::Result<BadgeClass> {
    BadgeClass::query()
        .filter(BadgeClass::uuid.eq(uuid))
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))
}
