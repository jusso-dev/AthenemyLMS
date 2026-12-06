use laravel::http::UploadedFile;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::{ValidatesRequest, invalid};

use super::sections::authorize_course;
use super::{ensure_lesson_in, lessons};
use crate::actions::authoring::media;
use crate::models::{Course, CourseAuthoringPolicy, Lesson, User};

/// The largest lesson video accepted by direct upload, in megabytes.
pub const MAX_VIDEO_MEGABYTES: usize = 512;

#[laravel::input]
pub struct LessonVideo {
    #[validate(required_without(video), url, max_length(2048))]
    pub video_url: Option<String>,
    #[validate(required_without(video_url), mimes("video/*"), max_kilobytes(524288))]
    pub video: Option<UploadedFile>,
}

impl ValidatesRequest for LessonVideo {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        authorize_course(request).await
    }
}

/// Sets the lesson's video from a YouTube/Vimeo/direct URL, or from an uploaded file.
pub async fn update(course: Course, mut lesson: Lesson, Valid(input): Valid<LessonVideo>) -> laravel::Result<Redirect> {
    ensure_lesson_in(&course, &lesson).await?;
    let previous_key = lesson.video_asset_key.clone();

    if let Some(file) = input.video {
        let stored = media::store(&file, &format!("courses/{}/videos", course.id)).await?;

        update!(lesson {
            video_url: stored.url,
            video_provider: "upload",
            video_asset_key: stored.key,
            video_mime_type: stored.mime_type,
            video_bytes: stored.size,
        })
        .await?;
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
