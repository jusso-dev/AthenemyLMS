use laravel::prelude::*;
use serde::Serialize;

use crate::actions::activities::outline::{self as activities, LearnerActivity, LearnerSection, Viewer};
use crate::models::{Course, Lesson};

/// A lesson row in the outline. Kept alongside `activities` so lesson-only views (the catalogue
/// preview list, lesson navigation) stay simple.
#[derive(Clone, Serialize)]
pub struct OutlineLesson {
    pub id: i64,
    pub title: String,
    pub duration_minutes: i32,
    pub preview: bool,
    pub has_video: bool,
    pub completed: bool,
    pub available: bool,
}

#[derive(Serialize)]
pub struct OutlineSection {
    pub id: i64,
    pub title: String,
    pub summary: Option<String>,
    pub starts_at: Option<laravel::time::Timestamp>,
    pub ends_at: Option<laravel::time::Timestamp>,
    pub available: bool,
    pub reason: Option<String>,
    pub tracked: usize,
    pub completed: usize,
    pub lessons: Vec<OutlineLesson>,
    pub activities: Vec<LearnerActivity>,
}

/// The unified outline for a learner (restrictions and completion applied), course staff, or a
/// catalogue visitor, in display order.
pub async fn for_viewer(course: &Course, viewer: Viewer<'_>) -> laravel::Result<Vec<OutlineSection>> {
    let sections = activities::for_viewer(course, viewer).await?;

    Ok(sections.into_iter().map(section_view).collect())
}

fn section_view(section: LearnerSection) -> OutlineSection {
    OutlineSection {
        lessons: section
            .activities
            .iter()
            .filter(|activity| activity.kind == "lesson")
            .filter_map(|activity| {
                Some(OutlineLesson {
                    id: activity.ref_id?,
                    title: activity.title.clone(),
                    duration_minutes: activity.duration_minutes,
                    preview: activity.preview,
                    has_video: activity.has_video,
                    completed: activity.completed,
                    available: activity.available,
                })
            })
            .collect(),
        id: section.id,
        title: section.title,
        summary: section.summary,
        starts_at: section.starts_at,
        ends_at: section.ends_at,
        available: section.available,
        reason: section.reason,
        tracked: section.tracked,
        completed: section.completed,
        activities: section.activities,
    }
}

pub fn lessons(outline: &[OutlineSection]) -> impl Iterator<Item = &OutlineLesson> {
    outline.iter().flat_map(|section| section.lessons.iter())
}

pub fn activities(outline: &[OutlineSection]) -> impl Iterator<Item = &LearnerActivity> {
    outline.iter().flat_map(|section| section.activities.iter())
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
