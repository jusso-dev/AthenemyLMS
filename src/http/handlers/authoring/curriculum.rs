use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::ValidatesRequest;
use serde::Serialize;

use crate::actions::authoring::curriculum::{self as outline, Placement};
use crate::actions::authoring::readiness;
use crate::models::{Course, CourseAuthoringPolicy, CourseSection, Lesson, User};

#[derive(Serialize)]
struct SectionOutline {
    id: i64,
    title: String,
    summary: Option<String>,
    visible: bool,
    lessons: Vec<LessonOutline>,
}

#[derive(Serialize)]
struct LessonOutline {
    id: i64,
    title: String,
    slug: String,
    duration_minutes: i32,
    preview: bool,
    visible: bool,
    has_content: bool,
    has_video: bool,
    resources: u64,
    available_from: Option<laravel::time::Timestamp>,
}

pub async fn show(Authenticated(user): Authenticated<User>, course: Course) -> laravel::Result<Page> {
    user.authorize(CourseAuthoringPolicy::manage, &course).await?;

    let sections: Vec<SectionOutline> = CourseSection::query()
        .filter(CourseSection::course_id.eq(course.id))
        .order_by(CourseSection::position)
        .order_by(CourseSection::id)
        .with(CourseSection::lessons.query(|lessons| {
            lessons
                .with_count(Lesson::resources)
                .order_by(Lesson::position)
                .order_by(Lesson::id)
        }))
        .get()
        .await?
        .into_iter()
        .map(|section| SectionOutline {
            id: section.id,
            lessons: section
                .lessons
                .iter()
                .map(|lesson| LessonOutline {
                    id: lesson.id,
                    title: lesson.title.clone(),
                    slug: lesson.slug.clone(),
                    duration_minutes: lesson.duration_minutes,
                    preview: lesson.preview,
                    visible: lesson.visible,
                    has_content: lesson
                        .content
                        .as_deref()
                        .is_some_and(|content| !content.trim().is_empty()),
                    has_video: lesson.video_url.is_some() || lesson.video_asset_key.is_some(),
                    resources: lesson.resources.count(),
                    available_from: lesson.available_from,
                })
                .collect(),
            title: section.title,
            summary: section.summary,
            visible: section.visible,
        })
        .collect();
    let readiness = readiness::evaluate(&course).await?;

    Ok(inertia::render(
        "authoring/Curriculum/Show",
        props! { course, sections, readiness },
    ))
}

#[laravel::input]
pub struct SectionOrder {
    pub id: i64,
    #[serde(default)]
    pub lessons: Vec<i64>,
}

#[laravel::input]
pub struct ReorderCurriculum {
    #[validate(bail, required, max_items(200))]
    pub sections: Vec<SectionOrder>,
}

impl ValidatesRequest for ReorderCurriculum {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        let Some(user) = request.user::<User>().await? else {
            return Ok(false);
        };
        let course: Course = request.model("course").await?;
        user.authorize(CourseAuthoringPolicy::manage, &course).await?;

        Ok(true)
    }
}

/// Saves a whole outline order (sections, lessons, and lesson moves between sections) at once.
pub async fn update(course: Course, Valid(input): Valid<ReorderCurriculum>) -> laravel::Result<Redirect> {
    let placements = input
        .sections
        .into_iter()
        .map(|section| Placement {
            section_id: section.id,
            lesson_ids: section.lessons,
        })
        .collect();

    outline::apply_order(&course, placements).await?;
    inertia::flash("toast", "Outline order saved.")?;

    Ok(redirect!(show, &course))
}
