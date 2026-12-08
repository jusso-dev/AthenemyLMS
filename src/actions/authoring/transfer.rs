use laravel::db;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::actions::authoring::{self, lifecycle, media};
use crate::models::{Course, CourseSection, CourseStatus, Lesson, LessonResource, User};

pub const FORMAT: &str = "athenemy.course.v1";
const MAX_SECTIONS: usize = 200;
const MAX_LESSONS: usize = 2_000;

#[derive(Debug, Serialize, Deserialize)]
pub struct CourseExport {
    pub format: String,
    #[serde(alias = "exportedAt")]
    pub exported_at: String,
    pub course: ExportedCourse,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ExportedCourse {
    pub title: String,
    pub slug: String,
    pub subtitle: Option<String>,
    pub description: Option<String>,
    #[serde(alias = "thumbnailUrl")]
    pub thumbnail_url: Option<String>,
    #[serde(default, alias = "priceCents")]
    pub price_cents: i32,
    #[serde(default = "default_currency")]
    pub currency: String,
    #[serde(default = "default_level")]
    pub level: String,
    #[serde(default = "default_format")]
    pub format: String,
    #[serde(default, alias = "durationMinutes")]
    pub duration_minutes: i32,
    #[serde(default = "yes", alias = "certificatesEnabled")]
    pub certificates_enabled: bool,
    #[serde(default)]
    pub sections: Vec<ExportedSection>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ExportedSection {
    pub title: String,
    pub summary: Option<String>,
    #[serde(default = "yes")]
    pub visible: bool,
    #[serde(default)]
    pub lessons: Vec<ExportedLesson>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ExportedLesson {
    pub title: String,
    pub slug: String,
    pub content: Option<String>,
    #[serde(alias = "videoUrl")]
    pub video_url: Option<String>,
    #[serde(default, alias = "durationMinutes")]
    pub duration_minutes: i32,
    #[serde(default)]
    pub preview: bool,
    #[serde(default = "yes")]
    pub visible: bool,
    #[serde(default)]
    pub resources: Vec<ExportedResource>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ExportedResource {
    pub title: String,
    #[serde(alias = "fileUrl")]
    pub file_url: String,
    #[serde(alias = "fileType")]
    pub file_type: Option<String>,
    #[serde(alias = "fileSize")]
    pub file_size: Option<i64>,
}

pub async fn export(course: &Course) -> laravel::Result<CourseExport> {
    let sections = CourseSection::query()
        .filter(CourseSection::course_id.eq(course.id))
        .order_by(CourseSection::position)
        .order_by(CourseSection::id)
        .with(
            CourseSection::lessons
                .query(|lessons| lessons.order_by(Lesson::position).order_by(Lesson::id))
                .with(Lesson::resources),
        )
        .get()
        .await?;

    Ok(CourseExport {
        format: FORMAT.to_owned(),
        exported_at: laravel::now().timestamp().to_string(),
        course: ExportedCourse {
            title: course.title.clone(),
            slug: course.slug.clone(),
            subtitle: course.subtitle.clone(),
            description: course.description.clone(),
            thumbnail_url: course.thumbnail_url.clone(),
            price_cents: course.price_cents,
            currency: course.currency.clone(),
            level: course.level.clone(),
            format: course.format.clone(),
            duration_minutes: course.duration_minutes,
            certificates_enabled: course.certificates_enabled,
            sections: sections.iter().map(export_section).collect(),
        },
    })
}

/// Creates a draft course from an export, owned by `instructor` and optionally an organisation.
pub async fn import(export: CourseExport, instructor: &User, organization_id: Option<i64>) -> laravel::Result<Course> {
    validate(&export)?;

    let source = export.course;
    let slug = authoring::unique_course_slug(&source.slug).await?;

    let course = db::transaction(async |_| {
        let course = create!(Course {
            instructor_id: instructor.id,
            organization_id,
            title: source.title.trim(),
            slug: &slug,
            subtitle: source.subtitle.clone(),
            description: source.description.clone(),
            thumbnail_url: safe_url(source.thumbnail_url.as_deref()),
            price_cents: source.price_cents.max(0),
            currency: source.currency.to_ascii_lowercase(),
            level: source.level.clone(),
            format: source.format.clone(),
            duration_minutes: source.duration_minutes.max(0),
            certificates_enabled: source.certificates_enabled,
            status: CourseStatus::Draft,
        })
        .await?;

        for (position, section) in source.sections.iter().enumerate() {
            import_section(course.id, position as i32, section).await?;
        }

        Ok(course)
    })
    .await?;

    lifecycle::record(
        &course,
        instructor,
        "imported",
        None,
        Some(CourseStatus::Draft),
        json!({ "format": FORMAT }),
    )
    .await?;

    Ok(course)
}

fn validate(export: &CourseExport) -> laravel::Result<()> {
    if export.format != FORMAT {
        invalid!(file => format!("Unsupported export format. Expected {FORMAT}."));
    }

    let title_length = export.course.title.trim().chars().count();
    if !(3..=255).contains(&title_length) {
        invalid!(file => "The exported course needs a title between 3 and 255 characters.");
    }

    let lessons: usize = export.course.sections.iter().map(|section| section.lessons.len()).sum();
    if export.course.sections.len() > MAX_SECTIONS || lessons > MAX_LESSONS {
        invalid!(file => "This export is too large to import.");
    }

    Ok(())
}

async fn import_section(course_id: i64, position: i32, section: &ExportedSection) -> laravel::Result<()> {
    let created = create!(CourseSection {
        course_id,
        title: truncate(&section.title, 255),
        summary: section.summary.clone(),
        visible: section.visible,
        position,
    })
    .await?;

    let mut used = Vec::new();
    for (position, lesson) in section.lessons.iter().enumerate() {
        let mut slug = authoring::slugify(&lesson.slug, "lesson");
        if used.contains(&slug) {
            slug = format!("{slug}-{}", position + 1);
        }
        used.push(slug.clone());

        let video_url = safe_url(lesson.video_url.as_deref());
        let video_provider = video_url.as_deref().and_then(media::video_provider);

        let created_lesson = create!(Lesson {
            section_id: created.id,
            title: truncate(&lesson.title, 255),
            slug,
            content: lesson.content.clone(),
            video_url: video_provider.and(video_url),
            video_provider,
            duration_minutes: lesson.duration_minutes.max(0),
            preview: lesson.preview,
            visible: lesson.visible,
            position: position as i32,
        })
        .await?;

        for resource in &lesson.resources {
            let Some(file_url) = safe_url(Some(&resource.file_url)) else {
                continue;
            };
            create!(LessonResource {
                lesson_id: created_lesson.id,
                title: truncate(&resource.title, 255),
                file_url,
                file_type: resource.file_type.clone(),
                file_size: resource.file_size,
            })
            .await?;
        }
    }

    Ok(())
}

fn export_section(section: &CourseSection) -> ExportedSection {
    ExportedSection {
        title: section.title.clone(),
        summary: section.summary.clone(),
        visible: section.visible,
        lessons: section
            .lessons
            .iter()
            .map(|lesson| ExportedLesson {
                title: lesson.title.clone(),
                slug: lesson.slug.clone(),
                content: lesson.content.clone(),
                video_url: lesson.video_url.clone(),
                duration_minutes: lesson.duration_minutes,
                preview: lesson.preview,
                visible: lesson.visible,
                resources: lesson
                    .resources
                    .iter()
                    .map(|resource| ExportedResource {
                        title: resource.title.clone(),
                        file_url: resource.file_url.clone(),
                        file_type: resource.file_type.clone(),
                        file_size: resource.file_size,
                    })
                    .collect(),
            })
            .collect(),
    }
}

/// Only http(s) URLs survive an import so a crafted file can't smuggle `javascript:` links.
fn safe_url(url: Option<&str>) -> Option<String> {
    url.map(str::trim)
        .filter(|url| url.starts_with("https://") || url.starts_with("http://"))
        .filter(|url| url.len() <= 2048)
        .map(str::to_owned)
}

fn truncate(text: &str, max: usize) -> String {
    let text = text.trim();
    let truncated: String = text.chars().take(max).collect();

    if truncated.is_empty() {
        "Untitled".to_owned()
    } else {
        truncated
    }
}

fn default_currency() -> String {
    "usd".to_owned()
}

fn default_level() -> String {
    "Beginner".to_owned()
}

fn default_format() -> String {
    "topics".to_owned()
}

fn yes() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::safe_url;

    #[test]
    fn legacy_camel_case_exports_still_parse() {
        let legacy = serde_json::json!({
            "format": "athenemy.course.v1",
            "exportedAt": "2026-01-01T00:00:00Z",
            "course": {
                "title": "Legacy", "slug": "legacy", "priceCents": 500, "status": "DRAFT",
                "sections": [{ "title": "One", "position": 0, "lessons": [{
                    "title": "L", "slug": "l", "videoUrl": null, "durationMinutes": 5,
                    "preview": true, "position": 0,
                    "resources": [{ "title": "R", "fileUrl": "https://cdn.test/r.pdf", "fileKey": "k" }]
                }]}]
            }
        });

        let export: super::CourseExport = serde_json::from_value(legacy).expect("legacy export parses");
        assert_eq!(export.course.price_cents, 500);
        assert_eq!(export.course.sections[0].lessons[0].duration_minutes, 5);
        assert_eq!(
            export.course.sections[0].lessons[0].resources[0].file_url,
            "https://cdn.test/r.pdf"
        );
    }

    #[test]
    fn only_http_urls_survive_import() {
        assert_eq!(
            safe_url(Some(" https://cdn.test/a.pdf ")).as_deref(),
            Some("https://cdn.test/a.pdf")
        );
        assert_eq!(safe_url(Some("javascript:alert(1)")), None);
        assert_eq!(safe_url(None), None);
    }
}
