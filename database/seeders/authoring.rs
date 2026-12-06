use laravel::db::seeder;
use laravel::model::create;
use serde::Deserialize;
use serde_json::Value;

use crate::models::CourseTemplate;

const TEMPLATES: &str = include_str!("authoring_templates.json");

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TemplateDefinition {
    id: String,
    category: String,
    title: String,
    slug: String,
    summary: String,
    lessons: Value,
    assessment: Value,
    suggested_duration_minutes: i32,
    version: i32,
    locale: String,
    tags: Value,
}

/// Upserts the default course library so re-running refreshes template content in place.
#[seeder]
pub async fn course_templates() -> laravel::Result<()> {
    let definitions: Vec<TemplateDefinition> = serde_json::from_str(TEMPLATES)?;

    for template in definitions {
        CourseTemplate::update_or_create(
            CourseTemplate::id.eq(template.id.as_str()),
            create!(CourseTemplate {
                category: template.category,
                title: template.title,
                slug: template.slug,
                summary: template.summary,
                lessons: template.lessons,
                assessment: template.assessment,
                certificates_enabled: true,
                suggested_duration_minutes: template.suggested_duration_minutes,
                version: template.version,
                locale: template.locale,
                tags: template.tags,
                required_suggestion: true,
                ..
            }),
        )
        .await?;
    }

    Ok(())
}
