pub mod assertions;
pub mod awards;
pub mod badge_classes;
pub mod course_badges;
pub mod my_badges;
pub mod public;
pub mod revocations;

use laravel::db;
use laravel::http::UploadedFile;
use laravel::storage;
use laravel::validation::invalid;
use serde::Serialize;

use crate::actions::badges::{self, Criterion};
use crate::models::{BadgeClass, User};
use crate::support::badges as open_badges;

#[laravel::input]
#[validate(authenticated)]
pub struct BadgeForm {
    #[validate(required, max_length(120))]
    pub name: String,
    #[validate(required, max_length(2000))]
    pub description: String,
    #[validate(max_length(4000))]
    pub criteria_narrative: Option<String>,
    #[validate(required, max_length(20000))]
    pub criteria: String,
    #[validate(required, one_of("all", "any"))]
    pub aggregation: String,
    #[validate(min_value(1), max_value(3650))]
    pub expiry_days: Option<i32>,
    #[validate(required, one_of("draft", "active", "archived"))]
    pub status: String,
    #[validate(mimes("png", "svg"), max_kilobytes(1024))]
    pub image: Option<UploadedFile>,
}

pub struct ValidBadge {
    pub criteria: Vec<Criterion>,
    pub image: Option<(Vec<u8>, &'static str)>,
}

/// Checks the criteria against the badge's scope and the image's contents.
pub async fn check(
    form: &BadgeForm,
    organization_id: Option<i64>,
    course_id: Option<i64>,
) -> laravel::Result<ValidBadge> {
    let criteria = match badges::parse_criteria(&form.criteria, organization_id, course_id).await? {
        Ok(criteria) => criteria,
        Err(problem) => invalid!(criteria => problem),
    };

    let image = match &form.image {
        Some(file) => {
            let bytes = tokio::fs::read(file.path()).await?;
            if open_badges::is_png(&bytes) {
                Some((bytes, "png"))
            } else if open_badges::is_safe_svg(&bytes) {
                Some((bytes, "svg"))
            } else {
                invalid!(image => "Upload a PNG, or an SVG without scripts or external links.");
            }
        }
        None => None,
    };

    Ok(ValidBadge { criteria, image })
}

pub async fn store_image(
    badge: &BadgeClass,
    image: Option<(Vec<u8>, &'static str)>,
) -> laravel::Result<Option<(String, String)>> {
    let Some((bytes, extension)) = image else {
        return Ok(None);
    };
    let path = badges::image_path(badge, extension);
    storage::disk(&crate::support::storage::private())?
        .put(&path, bytes)
        .await?;
    let kind = if extension == "png" {
        "image/png"
    } else {
        "image/svg+xml"
    };

    Ok(Some((path, kind.to_owned())))
}

/// A badge row for management lists.
#[derive(Serialize, db::FromRow)]
pub struct BadgeRow {
    pub id: i64,
    pub uuid: String,
    pub name: String,
    pub description: String,
    pub status: String,
    pub course_id: Option<i64>,
    pub course_title: Option<String>,
    pub expiry_days: Option<i32>,
    pub awarded: i64,
}

#[derive(Serialize, db::FromRow)]
pub struct RecipientRow {
    pub uuid: String,
    pub user_id: i64,
    pub name: String,
    pub email: String,
    pub method: String,
    pub reason: Option<String>,
    pub awarded_by: Option<String>,
    pub issued_at: laravel::time::Timestamp,
    pub expires_at: Option<laravel::time::Timestamp>,
    pub revoked_at: Option<laravel::time::Timestamp>,
    pub revocation_reason: Option<String>,
}

pub async fn recipients(badge_id: i64) -> laravel::Result<Vec<RecipientRow>> {
    db::query!(
        "SELECT a.uuid, a.user_id, u.name, u.email, a.method, a.reason, b.name AS awarded_by,
                a.issued_at, a.expires_at, a.revoked_at, a.revocation_reason
         FROM badge_awards a
         JOIN users u ON u.id = a.user_id
         LEFT JOIN users b ON b.id = a.awarded_by_id
         WHERE a.badge_class_id = {badge_id}
         ORDER BY a.issued_at DESC, a.id DESC
         LIMIT 500"
    )
    .select_as::<RecipientRow>()
    .await
}

pub async fn authorize_manage(user: &User, badge: &BadgeClass) -> laravel::Result<()> {
    if badges::can_manage(user, badge).await? {
        Ok(())
    } else {
        Err(laravel::abort(404))
    }
}
