use laravel::prelude::*;
use serde::Serialize;

use crate::models::{Course, CourseSection, Lesson};

#[derive(Clone, Serialize)]
pub struct OutlineLesson {
    pub id: i64,
    pub title: String,
    pub duration_minutes: i32,
    pub preview: bool,
    pub has_video: bool,
    pub completed: bool,
}

#[derive(Serialize)]
pub struct OutlineSection {
    pub id: i64,
    pub title: String,
    pub summary: Option<String>,
    pub lessons: Vec<OutlineLesson>,
}

/// The visible curriculum of a course in display order, with the learner's completion ticks.
pub async fn for_course(course: &Course, completed: &[i64]) -> laravel::Result<Vec<OutlineSection>> {
    let sections = CourseSection::query()
        .filter(CourseSection::course_id.eq(course.id) & CourseSection::visible.eq(true))
        .with(CourseSection::lessons.query(|lessons| {
            lessons
                .filter(Lesson::visible.eq(true))
                .order_by(Lesson::position)
                .order_by(Lesson::id)
        }))
        .order_by(CourseSection::position)
        .order_by(CourseSection::id)
        .get()
        .await?;

    Ok(sections
        .into_iter()
        .map(|section| OutlineSection {
            lessons: section
                .lessons
                .iter()
                .map(|lesson| OutlineLesson {
                    id: lesson.id,
                    title: lesson.title.clone(),
                    duration_minutes: lesson.duration_minutes,
                    preview: lesson.preview,
                    has_video: lesson.video_url.is_some() || lesson.video_asset_key.is_some(),
                    completed: completed.contains(&lesson.id),
                })
                .collect(),
            id: section.id,
            title: section.title,
            summary: section.summary,
        })
        .collect())
}

pub fn lessons(outline: &[OutlineSection]) -> impl Iterator<Item = &OutlineLesson> {
    outline.iter().flat_map(|section| section.lessons.iter())
}

/// The lesson's course, or a 404 when the lesson is hidden or belongs to another course.
pub async fn course_lesson(course: &Course, lesson_id: i64) -> laravel::Result<Lesson> {
    let lesson = Lesson::query()
        .with(Lesson::section)
        .filter(Lesson::id.eq(lesson_id) & Lesson::visible.eq(true))
        .first()
        .await?
        .or_abort(404)?;

    if lesson.section.course_id != course.id || !lesson.section.visible {
        laravel::abort!(404);
    }

    Ok(lesson)
}
