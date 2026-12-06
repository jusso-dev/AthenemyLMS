use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::storage;

use crate::models::User;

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

pub async fn show(Authenticated(user): Authenticated<User>) -> Page {
    let profile = serde_json::json!({
        "name": user.name,
        "email": user.email,
        "bio": user.bio,
        "website_url": user.website_url,
        "timezone": user.timezone,
        "image_url": user.image_url,
    });

    inertia::render("admin/Settings", props! { profile })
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
