//! Browsing a glossary (search, A–Z, category) plus its teacher tools: categories, export, import.

use laravel::http::{Download, UploadedFile};
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use super::activities::managed;
use super::{frame, toast};
use crate::actions::collaboration::{self, activity_ref, course_ref, glossary, ratings};
use crate::models::{CollaborativeActivity, Course, GlossaryCategory, User};
use crate::support::lesson_content::render_markdown;

#[laravel::query]
pub struct GlossaryFilters {
    pub search: Option<String>,
    pub letter: Option<String>,
    pub category: Option<i64>,
    pub entry: Option<i64>,
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    Query(filters): Query<GlossaryFilters>,
) -> laravel::Result<Page> {
    let (activity, viewer) = collaboration::open(user, &course, "glossary", collaborative_activity, true).await?;
    let settings: glossary::Settings = activity.config();
    let all = glossary::visible_entries(activity.id, viewer.id(), viewer.manages).await?;
    let letters = glossary::letters(&all);
    let search = filters
        .search
        .as_deref()
        .map(str::trim)
        .filter(|search| !search.is_empty());

    let entries: Vec<_> = all
        .iter()
        .filter(|entry| filters.entry.is_none_or(|id| entry.id == id))
        .filter(|entry| search.is_none_or(|needle| glossary::matches(entry, needle)))
        .filter(|entry| {
            filters
                .letter
                .as_deref()
                .is_none_or(|letter| glossary::letter_of(&entry.concept) == letter)
        })
        .filter(|entry| {
            filters
                .category
                .is_none_or(|category| entry.category_list().contains(&category))
        })
        .take(200)
        .collect();
    let ids: Vec<i64> = entries.iter().map(|entry| entry.id).collect();
    let authors: Vec<i64> = entries.iter().map(|entry| entry.author_id).collect();
    let names = collaboration::names(&authors).await?;
    let aggregates = ratings::aggregates("glossary_entry", &ids).await?;
    let mine = ratings::mine("glossary_entry", &ids, viewer.id()).await?;
    let comments = if settings.allow_comments {
        ratings::comments("glossary_entry", &ids).await?
    } else {
        Vec::new()
    };
    let commenters: Vec<i64> = comments.iter().map(|comment| comment.user_id).collect();
    let commenter_names = collaboration::names(&commenters).await?;
    let categories = glossary::categories(activity.id).await?;

    Ok(inertia::render(
        "collaboration/Glossary",
        props! {
            course => course_ref(&course),
            activity => activity_ref(&course, &activity),
            settings => json!({ "allow_ratings": settings.allow_ratings, "allow_comments": settings.allow_comments, "approval_required": settings.approval_required, "can_add": viewer.manages || (settings.learner_entries && viewer.enrolled) }),
            entries => entries.iter().map(|entry| json!({
                "id": entry.id,
                "concept": entry.concept,
                "html": render_markdown(&entry.definition),
                "definition": entry.definition,
                "aliases": entry.alias_list(),
                "category_ids": entry.category_list(),
                "author": names.get(&entry.author_id),
                "mine": entry.author_id == viewer.id(),
                "approved": entry.approved,
                "rating": aggregates.get(&entry.id),
                "my_rating": mine.get(&entry.id),
                "comments": comments.iter().filter(|comment| comment.item_id == entry.id).map(|comment| json!({
                    "id": comment.id,
                    "author": commenter_names.get(&comment.user_id),
                    "body": comment.body,
                    "created_at": comment.created_at,
                })).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            letters => letters.iter().map(|(letter, count)| json!({ "letter": letter, "count": count })).collect::<Vec<_>>(),
            categories => categories.iter().map(|category| json!({ "id": category.id, "name": category.name })).collect::<Vec<_>>(),
            filters => json!({ "search": filters.search, "letter": filters.letter, "category": filters.category, "entry": filters.entry }),
            total => all.len(),
            frame => frame(&course, &viewer).await?,
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct CategoryForm {
    #[validate(required, min_length(1), max_length(255))]
    pub name: String,
}

pub async fn store_category(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    Valid(input): Valid<CategoryForm>,
) -> laravel::Result<Redirect> {
    let activity = glossary_of(&user, &course, collaborative_activity).await?;
    let name = input.name.trim().to_owned();
    if GlossaryCategory::query()
        .filter(GlossaryCategory::activity_id.eq(activity.id) & GlossaryCategory::name.eq(name.as_str()))
        .exists()
        .await?
    {
        invalid!(name => "That category already exists.");
    }
    create!(GlossaryCategory {
        activity_id: activity.id,
        name,
    })
    .await?;
    toast("Category added.")?;
    Ok(Redirect::to(collaboration::teacher_url(&course, &activity)))
}

/// Moodle-compatible XML export of the approved entries.
pub async fn export(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
) -> laravel::Result<Download> {
    let activity = glossary_of(&user, &course, collaborative_activity).await?;
    let xml = glossary::export_xml(&activity).await?;
    Ok(Download::new(format!("glossary-{}.xml", activity.id), xml).content_type("application/xml; charset=utf-8"))
}

#[laravel::input]
#[validate(authenticated)]
pub struct ImportForm {
    #[validate(required, extensions("xml"), max_kilobytes(2048))]
    pub file: UploadedFile,
}

pub async fn import(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    Valid(input): Valid<ImportForm>,
) -> laravel::Result<Redirect> {
    let activity = glossary_of(&user, &course, collaborative_activity).await?;
    let bytes = tokio::fs::read(input.file.path()).await?;
    let Ok(xml) = String::from_utf8(bytes) else {
        invalid!(file => "The file must be UTF-8 XML.");
    };
    let entries = match glossary::parse_xml(&xml) {
        Ok(entries) => entries,
        Err(message) => invalid!(file => message),
    };
    let count = glossary::import(&course, &activity, &user, entries).await?;
    toast(format!("Imported {count} entries."))?;
    Ok(Redirect::to(collaboration::teacher_url(&course, &activity)))
}

async fn glossary_of(
    user: &User,
    course: &Course,
    activity: CollaborativeActivity,
) -> laravel::Result<CollaborativeActivity> {
    let activity = managed(user, course, activity).await?;
    laravel::abort_unless(activity.kind == "glossary", 404)?;
    Ok(activity)
}
