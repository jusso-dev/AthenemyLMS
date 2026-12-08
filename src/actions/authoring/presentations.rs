use std::path::Path;

use laravel::db;
use laravel::model::create;
use laravel::storage;
use serde_json::json;

use crate::actions::authoring::{self, lifecycle};
use crate::models::{Course, CourseSection, CourseStatus, Lesson, User};
use crate::support::presentation::{self, SlideDraft};
use crate::support::storage::PUBLIC;

/// Turns a .pptx into a draft course: one section, one lesson per slide with its text, bullets,
/// speaker notes, and embedded images (stored on the public disk so lesson Markdown can show them).
pub async fn import(
    pptx_path: &Path,
    file_name: &str,
    instructor: &User,
    organization_id: Option<i64>,
) -> laravel::Result<Result<Course, String>> {
    let title = presentation::title_from_file_name(file_name);
    let (path, deck_title) = (pptx_path.to_path_buf(), title.clone());
    let slides = laravel::task::spawn_blocking(move || -> Result<Vec<SlideDraft>, String> {
        let file = std::fs::File::open(&path).map_err(|_| "The presentation couldn't be read.".to_string())?;
        presentation::parse(std::io::BufReader::new(file), &deck_title)
    })
    .await?;
    let slides = match slides {
        Ok(slides) => slides,
        Err(message) => return Ok(Err(message)),
    };

    let slug = authoring::unique_course_slug(&title).await?;
    let lesson_contents = store_images(&slug, &slides).await?;

    let course = db::transaction(async |_| {
        let course = create!(Course {
            instructor_id: instructor.id,
            organization_id,
            title: &title,
            slug: &slug,
            subtitle: format!("Imported from {}", truncate(file_name, 200)),
            description: "Draft course generated from an uploaded presentation. Review each lesson before publishing.",
            duration_minutes: (slides.len() as i32 * 5).max(5),
            status: CourseStatus::Draft,
        })
        .await?;
        let section = create!(CourseSection {
            course_id: course.id,
            title: "Slides",
            visible: true,
            position: 0,
        })
        .await?;

        let mut used: Vec<String> = Vec::new();
        for (position, (slide, content)) in slides.iter().zip(&lesson_contents).enumerate() {
            let mut lesson_slug = format!("{}-{}", authoring::slugify(&slide.title, "slide"), position + 1);
            lesson_slug.truncate(140);
            if used.contains(&lesson_slug) {
                lesson_slug = format!("slide-{}", position + 1);
            }
            used.push(lesson_slug.clone());

            create!(Lesson {
                section_id: section.id,
                title: truncate(&slide.title, 255),
                slug: lesson_slug,
                content: content.clone(),
                duration_minutes: 5,
                visible: true,
                position: position as i32,
            })
            .await?;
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
        json!({ "format": "pptx", "slides": slides.len() }),
    )
    .await?;

    Ok(Ok(course))
}

async fn store_images(slug: &str, slides: &[SlideDraft]) -> laravel::Result<Vec<String>> {
    let disk = storage::disk(PUBLIC)?;
    let directory = format!("presentations/{slug}-{}", laravel::str::random(8).to_lowercase());
    let mut contents = Vec::with_capacity(slides.len());

    for (index, slide) in slides.iter().enumerate() {
        let mut urls = Vec::new();
        for (image_index, image) in slide.images.iter().enumerate() {
            let path = format!(
                "{directory}/slide-{}-{}.{}",
                index + 1,
                image_index + 1,
                image.extension
            );
            disk.put(&path, image.bytes.as_slice()).await?;
            urls.push(disk.url(&path).await?);
        }
        contents.push(presentation::to_markdown(slide, &urls));
    }

    Ok(contents)
}

fn truncate(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}
