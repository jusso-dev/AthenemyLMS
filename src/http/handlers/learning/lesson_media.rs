use laravel::auth::Auth;
use laravel::prelude::*;
use laravel::time::ToSpan;

use super::outline;
use crate::actions::authoring::media;
use crate::models::{Course, CoursePolicy, Enrollment, Lesson, LessonResource, User};

/// Streams (local disk) or redirects to a short-lived signed URL for (object storage) a lesson's
/// uploaded video, for anyone who may open the lesson.
pub async fn video(auth: Auth<User>, course: Course, lesson: Lesson) -> laravel::Result<Response> {
    let lesson = viewable_lesson(auth, &course, lesson.id).await?;
    let key = lesson.video_asset_key.clone().or_abort(404)?;

    serve(&key, None, lesson.video_mime_type.as_deref()).await
}

/// Downloads a lesson resource file for anyone who may open the lesson.
pub async fn resource(
    auth: Auth<User>,
    course: Course,
    lesson: Lesson,
    lesson_resource: LessonResource,
) -> laravel::Result<Response> {
    let lesson = viewable_lesson(auth, &course, lesson.id).await?;
    laravel::abort_unless(lesson_resource.lesson_id == lesson.id, 404)?;
    let key = lesson_resource.file_key.clone().or_abort(404)?;
    let extension = key.rsplit_once('.').map_or("bin", |(_, extension)| extension);
    let name = format!(
        "{}.{extension}",
        crate::actions::authoring::slugify(&lesson_resource.title, "resource")
    );

    serve(&key, Some(name), lesson_resource.file_type.as_deref()).await
}

async fn serve(key: &str, download_name: Option<String>, content_type: Option<&str>) -> laravel::Result<Response> {
    let disk = media::disk()?;

    if media::supports_direct_upload() {
        let url = disk.temporary_url(key, 10.minutes()).await?;
        return Ok(Redirect::to(url).into_response());
    }

    let response = match download_name {
        Some(name) => disk.download(key)?.name(name),
        None => disk.response(key)?,
    };
    let response = match content_type.filter(|kind| !kind.is_empty() && *kind != "link") {
        Some(kind) => response.content_type(kind),
        None => response,
    };

    Ok(response.with_headers([
        ("cache-control", "private, max-age=300"),
        ("x-content-type-options", "nosniff"),
        (
            "content-security-policy",
            "default-src 'none'; media-src 'self'; sandbox",
        ),
    ]))
}

/// The same rule as the lesson player: course managers (hidden lessons included, for authoring
/// previews), enrolled learners once the lesson is available, and anyone who can see the course
/// for preview lessons.
async fn viewable_lesson(auth: Auth<User>, course: &Course, lesson_id: i64) -> laravel::Result<Lesson> {
    let user = auth.user().await?;

    if let Some(user) = &user
        && user.can(CoursePolicy::manage, course).await?
    {
        let lesson = Lesson::query()
            .with(Lesson::section)
            .filter(Lesson::id.eq(lesson_id))
            .first()
            .await?
            .or_abort(404)?;
        laravel::abort_unless(lesson.section.course_id == course.id, 404)?;
        return Ok(lesson);
    }

    let lesson = outline::course_lesson(course, lesson_id).await?;
    let allowed = match &user {
        Some(user) if Enrollment::has_access(user.id, course.id).await? => !lesson
            .available_from
            .is_some_and(|from| from > laravel::now().timestamp()),
        _ => lesson.preview && course.is_viewable_by(user.as_ref()).await?,
    };
    laravel::abort_unless(allowed, 404)?;

    Ok(lesson)
}
