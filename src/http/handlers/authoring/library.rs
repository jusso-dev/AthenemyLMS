use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::actions::authoring;
use crate::models::{Course, CourseAuthoringPolicy, CourseStatus, CourseTemplate, User};

#[laravel::query]
#[derive(Serialize)]
pub struct LibraryFilters {
    #[default]
    #[validate(max_length(100))]
    pub q: String,
    pub category: Option<String>,
}

#[derive(Serialize)]
struct TemplateCard {
    template: CourseTemplate,
    adopted_course_slugs: Vec<String>,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<LibraryFilters>,
) -> laravel::Result<Page> {
    user.authorize(CourseAuthoringPolicy::create, ()).await?;

    let search = Some(filters.q.trim()).filter(|q| !q.is_empty());
    let templates = CourseTemplate::query()
        .filter(search.map(|q| CourseTemplate::title.contains(q) | CourseTemplate::summary.contains(q)))
        .filter(
            filters
                .category
                .as_deref()
                .map(|category| CourseTemplate::category.eq(category)),
        )
        .order_by(CourseTemplate::category)
        .order_by(CourseTemplate::title)
        .get()
        .await?;
    let categories = CourseTemplate::query()
        .order_by(CourseTemplate::category)
        .pluck(CourseTemplate::category)
        .await?
        .into_iter()
        .fold(Vec::<String>::new(), |mut unique, category| {
            if !unique.contains(&category) {
                unique.push(category);
            }
            unique
        });

    let mut cards = Vec::with_capacity(templates.len());
    for template in templates {
        let adopted_course_slugs = Course::query()
            .filter(Course::source_template_id.eq(template.id.as_str()))
            .filter(Course::instructor_id.eq(user.id))
            .filter(Course::status.ne(CourseStatus::Archived))
            .pluck(Course::slug)
            .await?;
        cards.push(TemplateCard {
            template,
            adopted_course_slugs,
        });
    }
    let organizations = authoring::authorable_organizations(&user).await?;

    Ok(inertia::render(
        "authoring/Library/Index",
        props! { templates => cards, categories, organizations, filters },
    ))
}
