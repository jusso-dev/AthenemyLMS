use laravel::db;
use serde::Serialize;

use crate::actions::authoring::is_safe_slug;
use crate::models::Course;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckStatus {
    Complete,
    Warning,
    Blocked,
}

#[derive(Debug, Serialize)]
pub struct Check {
    pub id: &'static str,
    pub label: &'static str,
    pub status: CheckStatus,
    pub message: String,
}

#[derive(Debug, Serialize)]
pub struct Readiness {
    pub checks: Vec<Check>,
    pub score: u8,
    pub can_publish: bool,
}

impl Readiness {
    pub fn blockers(&self) -> impl Iterator<Item = &Check> {
        self.checks.iter().filter(|check| check.status == CheckStatus::Blocked)
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct Outline {
    pub sections: i64,
    pub lessons: i64,
    pub lessons_with_content: i64,
    pub required_assessments: i64,
}

/// Evaluates the publish checklist; blocked items prevent publishing, warnings only advise.
pub async fn evaluate(course: &Course) -> laravel::Result<Readiness> {
    Ok(assess(course, outline(course.id).await?))
}

pub fn assess(course: &Course, outline: Outline) -> Readiness {
    let details_ready = course.title.trim().chars().count() >= 3 && is_safe_slug(&course.slug);
    let has_copy = filled(&course.description) || filled(&course.subtitle);
    let dates_valid = match (course.starts_at, course.ends_at) {
        (Some(starts), Some(ends)) => ends > starts,
        _ => true,
    };

    let checks = vec![
        check(
            "details",
            "Course details",
            details_ready,
            CheckStatus::Blocked,
            "Title and URL slug are ready.",
            "Add a title of at least 3 characters and a URL-safe slug.",
        ),
        check(
            "description",
            "Catalogue description",
            has_copy,
            CheckStatus::Blocked,
            "Learners can see what the course covers.",
            "Add a description or subtitle so learners know what this course covers.",
        ),
        check(
            "outline",
            "Outline",
            outline.sections > 0 && outline.lessons > 0,
            CheckStatus::Blocked,
            &format!(
                "{} sections and {} lessons are ready.",
                outline.sections, outline.lessons
            ),
            "Add at least one section with one lesson.",
        ),
        lesson_content(outline),
        check(
            "schedule",
            "Schedule",
            dates_valid,
            CheckStatus::Blocked,
            "Course dates are consistent.",
            "The end date must be after the start date.",
        ),
        check(
            "thumbnail",
            "Thumbnail",
            filled(&course.thumbnail_url),
            CheckStatus::Warning,
            "A thumbnail is set.",
            "Add a thumbnail to improve catalogue presentation.",
        ),
        check(
            "assessment",
            "Assessment",
            outline.required_assessments > 0,
            CheckStatus::Warning,
            "A required assessment is configured.",
            "Consider a required assessment for stronger completion evidence.",
        ),
    ];

    let complete = checks
        .iter()
        .filter(|check| check.status == CheckStatus::Complete)
        .count();
    let can_publish = checks.iter().all(|check| check.status != CheckStatus::Blocked);
    let score = ((complete * 100) / checks.len()) as u8;

    Readiness {
        checks,
        score,
        can_publish,
    }
}

pub async fn outline(course_id: i64) -> laravel::Result<Outline> {
    let row = db::query!(
        "SELECT
            (SELECT COUNT(*) FROM course_sections WHERE course_id = {course_id}) AS sections,
            (SELECT COUNT(*) FROM lessons l JOIN course_sections s ON s.id = l.section_id
                WHERE s.course_id = {course_id}) AS lessons,
            (SELECT COUNT(*) FROM lessons l JOIN course_sections s ON s.id = l.section_id
                WHERE s.course_id = {course_id}
                AND (COALESCE(TRIM(l.content), '') <> '' OR COALESCE(l.video_url, '') <> ''
                     OR COALESCE(l.video_asset_key, '') <> '')) AS lessons_with_content,
            (SELECT COUNT(*) FROM assessments
                WHERE course_id = {course_id} AND required_for_completion) AS required_assessments"
    )
    .select_one()
    .await?;

    Ok(match row {
        Some(row) => Outline {
            sections: row.try_get("sections")?,
            lessons: row.try_get("lessons")?,
            lessons_with_content: row.try_get("lessons_with_content")?,
            required_assessments: row.try_get("required_assessments")?,
        },
        None => Outline::default(),
    })
}

fn lesson_content(outline: Outline) -> Check {
    let missing = outline.lessons - outline.lessons_with_content;
    let (status, message) = if outline.lessons == 0 {
        (CheckStatus::Warning, "Add lessons with notes or video.".to_owned())
    } else if missing == 0 {
        (CheckStatus::Complete, "Every lesson has notes or video.".to_owned())
    } else {
        (
            CheckStatus::Warning,
            format!("{missing} lessons still need notes or video."),
        )
    };

    Check {
        id: "lesson_content",
        label: "Lesson content",
        status,
        message,
    }
}

fn check(id: &'static str, label: &'static str, passed: bool, failure: CheckStatus, ok: &str, fix: &str) -> Check {
    Check {
        id,
        label,
        status: if passed { CheckStatus::Complete } else { failure },
        message: if passed { ok } else { fix }.to_owned(),
    }
}

fn filled(value: &Option<String>) -> bool {
    value.as_deref().is_some_and(|text| !text.trim().is_empty())
}
