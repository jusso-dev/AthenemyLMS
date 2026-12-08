pub mod course_archives;
pub mod course_assignments;
pub mod course_duplicates;
pub mod course_exports;
pub mod course_imports;
pub mod course_publications;
pub mod courses;
pub mod curriculum;
pub mod lesson_previews;
pub mod lesson_resources;
pub mod lesson_video_uploads;
pub mod lesson_videos;
pub mod lessons;
pub mod library;
pub mod participants;
pub mod presentation_imports;
pub mod progress_resets;
pub mod sections;
pub mod template_adoptions;
pub mod template_resets;

use laravel::time::{Timestamp, civil::Date};

use crate::models::{Course, CourseSection, Lesson};

/// Treats a section from another course like a missing record.
fn ensure_section_in(course: &Course, section: &CourseSection) -> laravel::Result<()> {
    if section.course_id != course.id {
        return Err(laravel::abort(404));
    }

    Ok(())
}

/// Treats a lesson from another course like a missing record.
async fn ensure_lesson_in(course: &Course, lesson: &Lesson) -> laravel::Result<CourseSection> {
    let section = CourseSection::find_or_fail(lesson.section_id).await?;
    ensure_section_in(course, &section)?;

    Ok(section)
}

fn start_of_day(date: Option<Date>) -> laravel::Result<Option<Timestamp>> {
    date.map(|date| Ok(date.in_tz("UTC")?.timestamp())).transpose()
}
