//! Public, unauthenticated Open Badges verification for one award.

use laravel::http::header;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::Value;

use crate::actions::badges;
use crate::http::handlers::catalog::certificates::display_name;
use crate::models::{BadgeAward, BadgeClass, Course, User};
use crate::support::badges as open_badges;

pub const JSON_LD: &str = "application/ld+json; charset=utf-8";

#[derive(Serialize)]
struct PublicAssertion {
    uuid: String,
    state: &'static str,
    badge_name: String,
    badge_description: String,
    criteria: String,
    issuer: String,
    course: Option<String>,
    recipient: String,
    issued_at: laravel::time::Timestamp,
    expires_at: Option<laravel::time::Timestamp>,
    revoked_at: Option<laravel::time::Timestamp>,
    revocation_reason: Option<String>,
    image_url: String,
    json_url: String,
    download_url: String,
    credential_url: String,
    share_url: String,
}

/// Browsers get a readable verification page; verifiers and backpacks get the hosted JSON-LD
/// assertion (or `410 Gone` once revoked), as Open Badges 2.0 hosted verification expects.
pub async fn show(Params(key): Params<String>, request: Request) -> laravel::Result<Response> {
    if let Some(uuid) = key.strip_suffix(".json") {
        let award = find(uuid).await?;
        let badge = BadgeClass::find_or_fail(award.badge_class_id).await?;
        return Ok(assertion_document(&award, &badge));
    }
    let award = find(&key).await?;
    let badge = BadgeClass::find_or_fail(award.badge_class_id).await?;
    let wants_page = request
        .header("accept")
        .is_some_and(|accept| accept.contains("text/html"))
        || request.header("x-inertia").is_some();

    if !wants_page {
        return Ok(assertion_document(&award, &badge));
    }

    let organization = badges::organization(&badge).await?;
    let recipient = User::find_or_fail(award.user_id).await?;
    let course = match badge.course_id {
        Some(id) => Course::find(id).await?.map(|course| course.title),
        None => None,
    };
    let url = open_badges::assertion_url(&award);
    let assertion = PublicAssertion {
        uuid: award.uuid.clone(),
        state: award.state(),
        badge_name: badge.name.clone(),
        badge_description: badge.description.clone(),
        criteria: open_badges::criteria_narrative(&badge),
        issuer: organization
            .map(|organization| organization.name)
            .unwrap_or_else(|| laravel::config().app.name.clone()),
        course,
        recipient: display_name(&recipient.name),
        issued_at: award.issued_at,
        expires_at: award.expires_at,
        revoked_at: award.revoked_at,
        revocation_reason: award.revocation_reason.clone(),
        image_url: format!("/badges/{}/image", badge.uuid),
        json_url: format!("{url}.json"),
        download_url: format!("{url}/image"),
        credential_url: format!("{url}/credential"),
        share_url: url,
    };

    Ok(inertia::render("badges/Assertion", props! { assertion }).into_response())
}

async fn find(uuid: &str) -> laravel::Result<BadgeAward> {
    BadgeAward::query()
        .filter(BadgeAward::uuid.eq(uuid))
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))
}

fn assertion_document(award: &BadgeAward, badge: &BadgeClass) -> Response {
    if award.is_revoked() {
        return ld_json(open_badges::revoked_json(award)).with_status(StatusCode::GONE);
    }

    ld_json(open_badges::assertion_json(award, badge))
}

/// The award's image with the assertion baked in, ready to upload to a backpack.
pub async fn image(award: BadgeAward) -> laravel::Result<Response> {
    if award.is_revoked() {
        return Err(laravel::abort(410));
    }
    let badge = BadgeClass::find_or_fail(award.badge_class_id).await?;
    let (bytes, kind) = badges::baked_image(&award, &badge).await?;
    let extension = if kind == "image/png" { "png" } else { "svg" };
    let filename = format!("{}-{}.{extension}", slug(&badge.name), &award.uuid[..8]);

    Ok(image_response(bytes, kind).with_header("content-disposition", format!("attachment; filename=\"{filename}\"")))
}

/// An unsigned Open Badges 3.0 credential for wallets that import the VC shape.
pub async fn credential(award: BadgeAward) -> laravel::Result<Response> {
    if award.is_revoked() {
        return Ok(ld_json(open_badges::revoked_json(&award)).with_status(StatusCode::GONE));
    }
    let badge = BadgeClass::find_or_fail(award.badge_class_id).await?;
    let organization = badges::organization(&badge).await?;
    let issuer_name = organization
        .as_ref()
        .map(|organization| organization.name.clone())
        .unwrap_or_else(|| laravel::config().app.name.clone());

    Ok(ld_json(open_badges::credential_json(
        &award,
        &badge,
        organization.as_ref(),
        &issuer_name,
    )))
}

pub fn ld_json(value: Value) -> Response {
    (
        [
            (header::CONTENT_TYPE, JSON_LD),
            (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*"),
        ],
        value.to_string(),
    )
        .into_response()
}

/// Uploaded SVGs are screened on upload; the CSP keeps any that slip through inert...
pub fn image_response(bytes: Vec<u8>, kind: &'static str) -> Response {
    (
        [
            (header::CONTENT_TYPE, kind),
            (
                header::CONTENT_SECURITY_POLICY,
                "default-src 'none'; style-src 'unsafe-inline'",
            ),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*"),
            (header::CACHE_CONTROL, "public, max-age=300"),
        ],
        bytes,
    )
        .into_response()
}

fn slug(name: &str) -> String {
    let slug: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    slug.split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}
