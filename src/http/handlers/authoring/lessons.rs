use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::{ValidatesRequest, invalid};

use super::sections::authorize_course;
use super::{curriculum, ensure_lesson_in};
use crate::actions::authoring::{self, curriculum::next_lesson_position, media};
use crate::models::{Course, CourseAuthoringPolicy, CourseSection, Lesson, LessonResource, User};

#[laravel::input]
pub struct NewLesson {
    #[validate(required)]
    pub section_id: i64,
    #[validate(required, min_length(2), max_length(255))]
    pub title: String,
}

impl ValidatesRequest for NewLesson {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        authorize_course(request).await
    }
}

#[laravel::input]
pub struct LessonDetails {
    #[validate(required, min_length(2), max_length(255))]
    pub title: String,
    #[validate(required, max_length(140), regex(r"\A[a-z0-9]+(?:-[a-z0-9]+)*\z").message("Use lowercase letters, numbers, and single dashes."))]
    pub slug: String,
    #[validate(max_length(100000))]
    pub content: Option<String>,
    #[validate(min_value(0), max_value(1440))]
    pub duration_minutes: Option<i32>,
    #[serde(default)]
    pub preview: bool,
    #[serde(default)]
    pub visible: bool,
    pub available_from: Option<Timestamp>,
}

impl ValidatesRequest for LessonDetails {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        authorize_course(request).await
    }
}

pub async fn store(course: Course, Valid(input): Valid<NewLesson>) -> laravel::Result<Redirect> {
    let section = match authoring::section_of(&course, input.section_id).await {
        Ok(section) => section,
        Err(_) => invalid!(section_id => "Choose a section from this course."),
    };
    let slug = authoring::unique_lesson_slug(section.id, &input.title, None).await?;
    let position = next_lesson_position(section.id).await?;

    let lesson = create!(Lesson {
        section_id: section.id,
        title: input.title.trim(),
        slug,
        position,
    })
    .await?;
    inertia::flash("toast", "Lesson added. Write its content below.")?;

    Ok(redirect!(edit, &course, &lesson))
}

pub async fn edit(Authenticated(user): Authenticated<User>, course: Course, lesson: Lesson) -> laravel::Result<Page> {
    user.authorize(CourseAuthoringPolicy::manage, &course).await?;
    let section = ensure_lesson_in(&course, &lesson).await?;

    let resources = LessonResource::query()
        .filter(LessonResource::lesson_id.eq(lesson.id))
        .order_by(LessonResource::created_at)
        .order_by(LessonResource::id)
        .get()
        .await?;
    let sections = CourseSection::query()
        .filter(CourseSection::course_id.eq(course.id))
        .order_by(CourseSection::position)
        .order_by(CourseSection::id)
        .get()
        .await?;

    let video_src = match lesson.video_asset_key {
        Some(_) => Some(route!(
            crate::http::handlers::learning::lesson_media::video,
            &course,
            lesson.id
        )?),
        None => lesson.video_url.clone(),
    };
    let direct_video_upload = media::supports_direct_upload();

    Ok(inertia::render(
        "authoring/Lessons/Edit",
        props! { course, section, lesson, resources, sections, video_src, direct_video_upload },
    ))
}

pub async fn update(
    course: Course,
    mut lesson: Lesson,
    Valid(input): Valid<LessonDetails>,
) -> laravel::Result<Redirect> {
    ensure_lesson_in(&course, &lesson).await?;

    if input.slug != lesson.slug {
        let free = authoring::unique_lesson_slug(lesson.section_id, &input.slug, Some(lesson.id)).await?;
        if free != input.slug {
            invalid!(slug => "Another lesson in this section already uses this URL.");
        }
    }

    update!(lesson {
        title: input.title.trim(),
        slug: &input.slug,
        content: input.content,
        duration_minutes: input.duration_minutes.unwrap_or(0),
        preview: input.preview,
        visible: input.visible,
        available_from: input.available_from,
    })
    .await?;
    inertia::flash("toast", "Lesson saved.")?;

    Ok(redirect!(edit, &course, &lesson))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    course: Course,
    lesson: Lesson,
) -> laravel::Result<Redirect> {
    user.authorize(CourseAuthoringPolicy::manage, &course).await?;
    ensure_lesson_in(&course, &lesson).await?;

    let resource_keys = LessonResource::query()
        .filter(LessonResource::lesson_id.eq(lesson.id))
        .pluck(LessonResource::file_key)
        .await?;
    let video_key = lesson.video_asset_key.clone();

    lesson.delete().await?;

    media::delete(video_key.as_deref()).await?;
    for key in resource_keys.iter().flatten() {
        media::delete(Some(key)).await?;
    }
    inertia::flash("toast", "Lesson deleted.")?;

    Ok(redirect!(curriculum::show, &course))
}
