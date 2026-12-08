use laravel::http::UploadedFile;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::{ValidatesRequest, invalid};

use super::sections::authorize_course;
use super::{ensure_lesson_in, lessons};
use crate::actions::authoring::media::{self, StoredFile};
use crate::models::{Course, CourseAuthoringPolicy, Lesson, User};

/// The largest lesson video accepted through the app (local disk), in megabytes. Object storage
/// takes direct uploads up to `media::MAX_DIRECT_VIDEO_BYTES` instead.
pub const MAX_VIDEO_MEGABYTES: usize = 512;

#[laravel::input]
pub struct LessonVideo {
    #[validate(required_without_all(video, upload_token), url, max_length(2048))]
    pub video_url: Option<String>,
    #[validate(
        required_without_all(video_url, upload_token),
        mimes("video/*"),
        max_kilobytes(524288)
    )]
    pub video: Option<UploadedFile>,
    /// Finalizes a direct-to-storage upload signed by `lesson_video_uploads::store`.
    #[validate(required_without_all(video_url, video), max_length(4096))]
    pub upload_token: Option<String>,
}

impl ValidatesRequest for LessonVideo {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        authorize_course(request).await
    }
}

/// Sets the lesson's video from a YouTube/Vimeo/direct URL, an uploaded file, or a finished
/// direct-to-storage upload.
pub async fn update(course: Course, mut lesson: Lesson, Valid(input): Valid<LessonVideo>) -> laravel::Result<Redirect> {
    ensure_lesson_in(&course, &lesson).await?;
    let previous_key = lesson.video_asset_key.clone();

    if let Some(file) = input.video {
        let stored = media::store(&file, &format!("courses/{}/videos", course.id)).await?;
        save_upload(&mut lesson, stored).await?;
    } else if let Some(token) = input.upload_token {
        let stored = match media::finalize_video_upload(course.id, lesson.id, &token).await? {
            Ok(stored) => stored,
            Err(message) => invalid!(video => message),
        };
        save_upload(&mut lesson, stored).await?;
    } else if let Some(url) = input.video_url {
        let Some(provider) = media::video_provider(&url) else {
            invalid!(video_url => "Use a YouTube or Vimeo link, or a direct .mp4/.webm/.m3u8 URL.");
        };

        update!(lesson {
            video_url: url,
            video_provider: provider,
            video_asset_key: None::<String>,
            video_mime_type: None::<String>,
            video_bytes: None::<i64>,
        })
        .await?;
    }

    if previous_key != lesson.video_asset_key {
        media::delete(previous_key.as_deref()).await?;
    }
    inertia::flash("toast", "Lesson video saved.")?;

    Ok(redirect!(lessons::edit, &course, &lesson))
}

/// Uploaded videos are private: `video_url` stays empty and players fetch `lesson_media` routes.
async fn save_upload(lesson: &mut Lesson, stored: StoredFile) -> laravel::Result<()> {
    update!(lesson {
        video_url: None::<String>,
        video_provider: "upload",
        video_asset_key: stored.key,
        video_mime_type: stored.mime_type,
        video_bytes: stored.size,
    })
    .await
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    course: Course,
    mut lesson: Lesson,
) -> laravel::Result<Redirect> {
    user.authorize(CourseAuthoringPolicy::manage, &course).await?;
    ensure_lesson_in(&course, &lesson).await?;
    let previous_key = lesson.video_asset_key.clone();

    update!(lesson {
        video_url: None::<String>,
        video_provider: None::<String>,
        video_asset_key: None::<String>,
        video_mime_type: None::<String>,
        video_bytes: None::<i64>,
    })
    .await?;

    media::delete(previous_key.as_deref()).await?;
    inertia::flash("toast", "Lesson video removed.")?;

    Ok(redirect!(lessons::edit, &course, &lesson))
}
