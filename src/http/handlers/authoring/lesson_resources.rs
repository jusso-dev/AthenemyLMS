use laravel::http::UploadedFile;
use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::ValidatesRequest;

use super::sections::authorize_course;
use super::{ensure_lesson_in, lessons};
use crate::actions::authoring::media;
use crate::http::handlers::learning::lesson_media;
use crate::models::{Course, CourseAuthoringPolicy, Lesson, LessonResource, User};

#[laravel::input]
pub struct NewResource {
    #[validate(required, max_length(255))]
    pub title: String,
    #[validate(required_without(file), url, max_length(2048))]
    pub url: Option<String>,
    #[validate(
        required_without(url),
        mimes(
            "pdf", "docx", "xlsx", "pptx", "zip", "png", "jpg", "gif", "webp", "mp3", "mp4", "epub"
        ),
        max_kilobytes(51200)
    )]
    pub file: Option<UploadedFile>,
}

impl ValidatesRequest for NewResource {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        authorize_course(request).await
    }
}

pub async fn store(course: Course, lesson: Lesson, Valid(input): Valid<NewResource>) -> laravel::Result<Redirect> {
    ensure_lesson_in(&course, &lesson).await?;

    if let Some(file) = input.file {
        let stored = media::store(&file, &format!("courses/{}/resources", course.id)).await?;
        let mut resource = create!(LessonResource {
            lesson_id: lesson.id,
            title: input.title.trim(),
            file_url: "",
            file_key: stored.key,
            file_type: stored.mime_type,
            file_size: stored.size,
        })
        .await?;
        let file_url = route!(lesson_media::resource, &course, &lesson, &resource)?;
        update!(resource { file_url }).await?;
    } else if let Some(url) = input.url {
        create!(LessonResource {
            lesson_id: lesson.id,
            title: input.title.trim(),
            file_url: url,
            file_type: "link",
        })
        .await?;
    }
    inertia::flash("toast", "Resource added.")?;

    Ok(redirect!(lessons::edit, &course, &lesson))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    course: Course,
    lesson: Lesson,
    lesson_resource: LessonResource,
) -> laravel::Result<Redirect> {
    user.authorize(CourseAuthoringPolicy::manage, &course).await?;
    ensure_lesson_in(&course, &lesson).await?;
    if lesson_resource.lesson_id != lesson.id {
        return Err(laravel::abort(404));
    }

    let key = lesson_resource.file_key.clone();
    lesson_resource.delete().await?;
    media::delete(key.as_deref()).await?;
    inertia::flash("toast", "Resource removed.")?;

    Ok(redirect!(lessons::edit, &course, &lesson))
}
