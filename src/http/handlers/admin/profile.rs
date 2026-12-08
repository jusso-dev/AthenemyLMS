use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::storage;

use crate::actions;
use crate::models::User;
use crate::support::two_factor;

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateProfile {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(max_length(2000))]
    bio: Option<String>,
    #[validate(url, max_length(255))]
    website_url: Option<String>,
    #[validate(required, timezone)]
    timezone: String,
    #[validate(image, max_kilobytes(2048))]
    avatar: Option<UploadedFile>,
}

pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let profile = serde_json::json!({
        "name": user.name,
        "email": user.email,
        "bio": user.bio,
        "website_url": user.website_url,
        "timezone": user.timezone,
        "image_url": user.image_url,
    });
    let two_factor = two_factor_state(&user).await?;

    Ok(inertia::render("admin/Settings", props! { profile, two_factor }))
}

async fn two_factor_state(user: &User) -> laravel::Result<serde_json::Value> {
    let required = actions::two_factor::enrolment_required(user).await?;
    let pending = match (&user.two_factor_secret, user.two_factor_confirmed_at) {
        (Some(secret), None) => {
            let uri = two_factor::otpauth_uri(secret, &user.email);
            Some(serde_json::json!({ "secret": secret.as_str(), "qr_svg": two_factor::qr_svg(&uri)? }))
        }
        _ => None,
    };

    Ok(serde_json::json!({
        "enabled": user.has_two_factor(),
        "confirmed_at": user.two_factor_confirmed_at,
        "recovery_codes_left": actions::two_factor::recovery_codes_left(user),
        "pending": pending,
        "required": required,
    }))
}

pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<UpdateProfile>,
) -> laravel::Result<Redirect> {
    let image_url = match &form.avatar {
        Some(avatar) => {
            let extension = avatar.extension().unwrap_or("png");
            let path = avatar
                .store_as(
                    "avatars",
                    format!("{}-{}.{extension}", user.id, laravel::str::random(8)),
                )
                .disk("public")
                .await?;
            Some(storage::disk("public")?.url(&path).await?)
        }
        None => user.image_url.clone(),
    };

    update!(user {
        name: &form.name,
        bio: form.bio.as_deref(),
        website_url: form.website_url.as_deref(),
        timezone: &form.timezone,
        image_url,
    })
    .await?;

    Ok(Redirect::back().with("status", "Profile saved."))
}
