use laravel::prelude::*;
use laravel::validation::ValidatesRequest;
use serde_json::{Value, json};

use super::sections::authorize_course;
use crate::models::Course;
use crate::support::lesson_content;

#[laravel::input]
pub struct LessonPreview {
    #[validate(max_length(100000))]
    pub content: Option<String>,
}

impl ValidatesRequest for LessonPreview {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        authorize_course(request).await
    }
}

/// Renders draft lesson Markdown with the learner view's renderer, so the preview matches it.
pub async fn store(_course: Course, Valid(input): Valid<LessonPreview>) -> laravel::Result<Json<Value>> {
    let html = lesson_content::render_markdown(input.content.as_deref().unwrap_or_default());

    Ok(Json(json!({ "html": html })))
}
