use laravel::prelude::*;
use laravel::validation::{ValidatesRequest, invalid};
use serde_json::{Value, json};

use super::ensure_lesson_in;
use super::sections::authorize_course;
use crate::actions::authoring::media;
use crate::models::{Course, Lesson};

#[laravel::input]
pub struct VideoUpload {
    #[validate(
        required,
        one_of("video/mp4", "video/quicktime", "video/webm", "video/ogg", "video/x-m4v")
    )]
    pub content_type: String,
    #[validate(required, min_value(1))]
    pub size: u64,
}

impl ValidatesRequest for VideoUpload {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        authorize_course(request).await
    }
}

/// Signs a direct-to-storage PUT for a large lesson video. Only available when course media is
/// in object storage; the browser then posts the returned token to `lesson_videos::update`.
pub async fn store(course: Course, lesson: Lesson, Valid(input): Valid<VideoUpload>) -> laravel::Result<Json<Value>> {
    ensure_lesson_in(&course, &lesson).await?;
    laravel::abort_unless(media::supports_direct_upload(), 404)?;

    if input.size > media::MAX_DIRECT_VIDEO_BYTES {
        invalid!(size => "Videos must be 5 GB or smaller.");
    }

    let extension = match input.content_type.as_str() {
        "video/quicktime" => "mov",
        "video/webm" => "webm",
        "video/ogg" => "ogv",
        "video/x-m4v" => "m4v",
        _ => "mp4",
    };
    let upload = media::sign_video_upload(course.id, lesson.id, extension, input.size, &input.content_type).await?;
    let headers: serde_json::Map<String, Value> = upload
        .request
        .headers
        .iter()
        .filter_map(|(name, value)| Some((name.to_string(), Value::String(value.to_str().ok()?.to_owned()))))
        .collect();

    Ok(Json(json!({
        "url": upload.request.url,
        "method": upload.request.method.as_str(),
        "headers": headers,
        "token": upload.token,
    })))
}
