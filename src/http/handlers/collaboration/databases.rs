//! Browsing a database activity, plus the teacher's field designer and CSV export/import.

use laravel::http::{Download, UploadedFile};
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use super::activities::managed;
use super::{frame, toast};
use crate::actions::collaboration::{self, activity_ref, course_ref, database, ratings};
use crate::models::{CollaborativeActivity, Course, DatabaseEntry, DatabaseField, User};

#[laravel::query]
pub struct DatabaseFilters {
    pub search: Option<String>,
    pub entry: Option<i64>,
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    Query(filters): Query<DatabaseFilters>,
) -> laravel::Result<Page> {
    let (activity, viewer) = collaboration::open(user, &course, "database", collaborative_activity, true).await?;
    let settings: database::Settings = activity.config();
    let fields = database::fields(activity.id).await?;
    let all = database::visible_entries(activity.id, viewer.id(), viewer.manages).await?;
    let search = filters
        .search
        .as_deref()
        .map(str::trim)
        .filter(|search| !search.is_empty());
    let entries: Vec<&DatabaseEntry> = all
        .iter()
        .filter(|entry| filters.entry.is_none_or(|id| entry.id == id))
        .filter(|entry| search.is_none_or(|needle| database::matches(&fields, entry, needle)))
        .take(200)
        .collect();
    let single = filters.entry.is_some();
    let order = if single {
        &settings.single_fields
    } else {
        &settings.list_fields
    };
    let shown: Vec<&DatabaseField> = database::ordered(&fields, order);

    let ids: Vec<i64> = entries.iter().map(|entry| entry.id).collect();
    let authors: Vec<i64> = entries.iter().map(|entry| entry.user_id).collect();
    let names = collaboration::names(&authors).await?;
    let aggregates = ratings::aggregates("database_entry", &ids).await?;
    let mine = ratings::mine("database_entry", &ids, viewer.id()).await?;
    let comments = if settings.allow_comments && single {
        ratings::comments("database_entry", &ids).await?
    } else {
        Vec::new()
    };
    let commenter_ids: Vec<i64> = comments.iter().map(|comment| comment.user_id).collect();
    let commenters = collaboration::names(&commenter_ids).await?;
    let my_count = all.iter().filter(|entry| entry.user_id == viewer.id()).count() as i64;
    let base = collaboration::learner_url(&course, &activity);

    Ok(inertia::render(
        "collaboration/Database",
        props! {
            course => course_ref(&course),
            activity => activity_ref(&course, &activity),
            settings => json!({ "allow_comments": settings.allow_comments, "allow_ratings": settings.allow_ratings, "approval_required": settings.approval_required }),
            fields => fields.iter().map(field_json).collect::<Vec<_>>(),
            columns => shown.iter().map(|field| field.id).collect::<Vec<_>>(),
            entries => entries.iter().map(|entry| json!({
                "id": entry.id,
                "author": names.get(&entry.user_id),
                "mine": entry.user_id == viewer.id(),
                "approved": entry.approved,
                "created_at": entry.created_at,
                "values": shown.iter().map(|field| value_json(&base, field, entry)).collect::<Vec<_>>(),
                "raw": entry.content,
                "rating": aggregates.get(&entry.id),
                "my_rating": mine.get(&entry.id),
                "comments": comments.iter().filter(|comment| comment.item_id == entry.id).map(|comment| json!({
                    "id": comment.id, "author": commenters.get(&comment.user_id), "body": comment.body, "created_at": comment.created_at,
                })).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            single,
            filters => json!({ "search": filters.search, "entry": filters.entry }),
            can_add => (viewer.enrolled || viewer.manages) && settings.max_entries.is_none_or(|max| my_count < max || viewer.manages),
            export_url => viewer.manages.then(|| format!("/dashboard/courses/{}/collaboration/{}/database-export", course.slug, activity.id)),
            frame => frame(&course, &viewer).await?,
        },
    ))
}

pub fn field_json(field: &DatabaseField) -> Value {
    json!({
        "id": field.id,
        "name": field.name,
        "kind": field.kind,
        "description": field.description,
        "required": field.required,
        "options": field.option_list(),
    })
}

/// One displayed value. Files and images become links to the guarded file route; everything else
/// is plain text the page renders as text (never HTML).
fn value_json(base: &str, field: &DatabaseField, entry: &DatabaseEntry) -> Value {
    let value = entry.content.get(field.id.to_string());
    let text = database::display(field, value);
    match field.kind.as_str() {
        "file" | "image" if !text.is_empty() => json!({
            "field_id": field.id,
            "kind": field.kind,
            "text": text,
            "url": format!("{base}/entries/{}/files/{}", entry.id, field.id),
        }),
        "url" if !text.is_empty() => json!({ "field_id": field.id, "kind": "url", "text": text, "url": text }),
        _ => json!({ "field_id": field.id, "kind": field.kind, "text": text }),
    }
}

#[laravel::input]
#[validate(authenticated)]
pub struct FieldForm {
    #[validate(required, min_length(1), max_length(255))]
    pub name: String,
    #[validate(
        required,
        one_of("text", "textarea", "number", "date", "menu", "checkbox", "url", "file", "image")
    )]
    pub kind: String,
    #[validate(max_length(2000))]
    pub description: Option<String>,
    #[serde(default)]
    pub required: bool,
    /// Menu options, one per line.
    #[validate(max_length(5000))]
    pub options: Option<String>,
}

pub async fn store_field(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    Valid(input): Valid<FieldForm>,
) -> laravel::Result<Redirect> {
    let activity = database_of(&user, &course, collaborative_activity).await?;
    let options: Vec<String> = input
        .options
        .as_deref()
        .unwrap_or_default()
        .lines()
        .map(|line| line.trim().chars().take(255).collect::<String>())
        .filter(|line| !line.is_empty())
        .take(100)
        .collect();
    if input.kind == "menu" && options.is_empty() {
        invalid!(options => "List the menu options, one per line.");
    }
    let position = database::fields(activity.id).await?.len() as i32;
    create!(DatabaseField {
        activity_id: activity.id,
        name: input.name.trim(),
        kind: input.kind.as_str(),
        description: input.description.filter(|description| !description.trim().is_empty()),
        required: input.required,
        options: json!(options),
        position,
    })
    .await?;
    toast("Field added.")?;
    Ok(Redirect::to(collaboration::teacher_url(&course, &activity)))
}

pub async fn destroy_field(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    database_field: DatabaseField,
) -> laravel::Result<Redirect> {
    let activity = database_of(&user, &course, collaborative_activity).await?;
    laravel::abort_unless(database_field.activity_id == activity.id, 404)?;
    database_field.delete().await?;
    toast("Field removed.")?;
    Ok(Redirect::to(collaboration::teacher_url(&course, &activity)))
}

pub async fn export(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
) -> laravel::Result<Download> {
    let activity = database_of(&user, &course, collaborative_activity).await?;
    let fields = database::fields(activity.id).await?;
    let entries = database::visible_entries(activity.id, user.id, true).await?;
    let ids: Vec<i64> = entries.iter().map(|entry| entry.user_id).collect();
    let names = collaboration::names(&ids).await?;
    let csv = database::to_csv(&database::csv_rows(&fields, &entries, &names));
    Ok(Download::new(format!("database-{}.csv", activity.id), csv).content_type("text/csv; charset=utf-8"))
}

#[laravel::input]
#[validate(authenticated)]
pub struct ImportForm {
    #[validate(required, extensions("csv", "txt"), max_kilobytes(2048))]
    pub file: UploadedFile,
}

pub async fn import(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    Valid(input): Valid<ImportForm>,
) -> laravel::Result<Redirect> {
    let activity = database_of(&user, &course, collaborative_activity).await?;
    let fields = database::fields(activity.id).await?;
    let bytes = tokio::fs::read(input.file.path()).await?;
    let Ok(text) = String::from_utf8(bytes) else {
        invalid!(file => "The file must be UTF-8 CSV.");
    };
    let contents = match database::parse_csv(&fields, text.trim_start_matches('\u{feff}')) {
        Ok(contents) => contents,
        Err(message) => invalid!(file => message),
    };
    let count = contents.len();
    for content in contents {
        database::add_entry(&course, &activity, &user, true, content).await?;
    }
    toast(format!("Imported {count} entries."))?;
    Ok(Redirect::to(collaboration::teacher_url(&course, &activity)))
}

async fn database_of(
    user: &User,
    course: &Course,
    activity: CollaborativeActivity,
) -> laravel::Result<CollaborativeActivity> {
    let activity = managed(user, course, activity).await?;
    laravel::abort_unless(activity.kind == "database", 404)?;
    Ok(activity)
}
