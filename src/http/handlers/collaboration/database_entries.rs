//! Adding, approving, rating, commenting on and downloading files from database entries.

use std::collections::HashMap;

use laravel::http::UploadedFile;
use laravel::prelude::*;
use laravel::storage::{self, FileResponse};
use laravel::validation::invalid;
use serde_json::{Value, json};

use super::{back_to, field_error, toast};
use crate::actions::collaboration::{self, database, ratings};
use crate::models::{CollaborativeActivity, Course, DatabaseEntry, DatabaseField, User};
use crate::support::storage as private_storage;

#[laravel::input]
#[validate(authenticated)]
pub struct EntryForm {
    /// Field id → value for text-like fields.
    #[serde(default)]
    pub fields: HashMap<String, String>,
    /// Field id → uploaded file for file and image fields.
    #[serde(default)]
    #[validate(each(max_kilobytes(10240)))]
    pub files: HashMap<String, UploadedFile>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    Valid(input): Valid<EntryForm>,
) -> laravel::Result<Redirect> {
    let (activity, viewer) = collaboration::open(user, &course, "database", collaborative_activity, false).await?;
    laravel::abort_unless(viewer.enrolled || viewer.manages, 403)?;
    let settings: database::Settings = activity.config();
    if let Some(max) = settings.max_entries
        && !viewer.manages
    {
        let mine = database::visible_entries(activity.id, viewer.id(), false)
            .await?
            .iter()
            .filter(|entry| entry.user_id == viewer.id())
            .count() as i64;
        if mine >= max {
            invalid!(fields => format!("You can add at most {max} entries."));
        }
    }
    let fields = database::fields(activity.id).await?;
    let mut content = match database::clean_content(&fields, &input.fields) {
        Ok(content) => content,
        Err((field, message)) => return Err(field_error(&field, message)),
    };
    store_files(&activity, &fields, &input.files, &mut content).await?;

    let entry = database::add_entry(&course, &activity, &viewer.user, viewer.manages, content).await?;
    toast(if entry.approved {
        "Entry added."
    } else {
        "Entry added. Others see it once a teacher approves it."
    })?;
    Ok(back_to(&course, &activity))
}

/// Saves file and image uploads to private storage and records their paths in the entry.
async fn store_files(
    activity: &CollaborativeActivity,
    fields: &[DatabaseField],
    files: &HashMap<String, UploadedFile>,
    content: &mut Value,
) -> laravel::Result<()> {
    for field in fields
        .iter()
        .filter(|field| matches!(field.kind.as_str(), "file" | "image"))
    {
        let key = field.id.to_string();
        let Some(file) = files.get(&key) else {
            if field.required {
                return Err(field_error(
                    &format!("files.{key}"),
                    format!("{} is required.", field.name),
                ));
            }
            continue;
        };
        let extension = file.extension().unwrap_or_default().to_ascii_lowercase();
        let allowed: &[&str] = if field.kind == "image" {
            &["png", "jpg", "jpeg", "gif", "webp"]
        } else {
            &[
                "pdf", "png", "jpg", "jpeg", "gif", "webp", "txt", "csv", "docx", "xlsx", "pptx", "zip", "mp3", "mp4",
            ]
        };
        if !allowed.contains(&extension.as_str()) {
            return Err(field_error(
                &format!("files.{key}"),
                format!("{} must be one of: {}.", field.name, allowed.join(", ")),
            ));
        }
        let path = file
            .store(format!("collaboration/database/{}", activity.id))
            .disk(private_storage::private())
            .await?;
        if let Value::Object(map) = content {
            map.insert(key, json!(path));
        }
    }
    Ok(())
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    database_entry: DatabaseEntry,
) -> laravel::Result<Redirect> {
    let (activity, viewer) = collaboration::open(user, &course, "database", collaborative_activity, false).await?;
    laravel::abort_unless(
        database_entry.activity_id == activity.id && (database_entry.user_id == viewer.id() || viewer.manages),
        404,
    )?;
    let author = database_entry.user_id;
    database_entry.delete().await?;
    database::refresh_grade(&activity, author).await?;
    collaboration::progress_changed(author, &course).await?;
    toast("Entry deleted.")?;
    Ok(back_to(&course, &activity))
}

#[laravel::input]
#[validate(authenticated)]
pub struct ApprovalForm {
    #[serde(default)]
    pub approved: bool,
}

pub async fn approve(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    database_entry: DatabaseEntry,
    Valid(input): Valid<ApprovalForm>,
) -> laravel::Result<Redirect> {
    let (activity, viewer) = collaboration::open(user, &course, "database", collaborative_activity, false).await?;
    laravel::abort_unless(viewer.manages && database_entry.activity_id == activity.id, 404)?;
    database::set_approved(&course, &activity, database_entry, input.approved).await?;
    toast(if input.approved {
        "Entry approved."
    } else {
        "Entry hidden until approved."
    })?;
    Ok(back_to(&course, &activity))
}

#[laravel::input]
#[validate(authenticated)]
pub struct RatingForm {
    #[validate(required, min_value(1), max_value(5))]
    pub rating: i32,
}

pub async fn rate(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    database_entry: DatabaseEntry,
    Valid(input): Valid<RatingForm>,
) -> laravel::Result<Redirect> {
    let (activity, viewer) = collaboration::open(user, &course, "database", collaborative_activity, false).await?;
    let settings: database::Settings = activity.config();
    let entry = readable(&activity, &viewer, database_entry)?;
    laravel::abort_unless(settings.allow_ratings, 404)?;
    if entry.user_id == viewer.id() {
        invalid!(rating => "You can't rate your own entry.");
    }
    ratings::rate(&activity, "database_entry", entry.id, viewer.id(), input.rating).await?;
    database::refresh_grade(&activity, entry.user_id).await?;
    toast("Rating saved.")?;
    Ok(back_to(&course, &activity))
}

#[laravel::input]
#[validate(authenticated)]
pub struct CommentForm {
    #[validate(required, min_length(1), max_length(5000))]
    pub body: String,
}

pub async fn comment(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    database_entry: DatabaseEntry,
    Valid(input): Valid<CommentForm>,
) -> laravel::Result<Redirect> {
    let (activity, viewer) = collaboration::open(user, &course, "database", collaborative_activity, false).await?;
    let settings: database::Settings = activity.config();
    let entry = readable(&activity, &viewer, database_entry)?;
    laravel::abort_unless(settings.allow_comments, 404)?;
    ratings::comment(&activity, "database_entry", entry.id, viewer.id(), &input.body).await?;
    toast("Comment added.")?;
    Ok(Redirect::to(format!(
        "{}?entry={}",
        collaboration::learner_url(&course, &activity),
        entry.id
    )))
}

/// Streams a file or image stored in an entry to anyone who may read the entry.
pub async fn file(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    database_entry: DatabaseEntry,
    database_field: DatabaseField,
) -> laravel::Result<FileResponse> {
    let (activity, viewer) = collaboration::open(user, &course, "database", collaborative_activity, false).await?;
    let entry = readable(&activity, &viewer, database_entry)?;
    laravel::abort_unless(database_field.activity_id == activity.id, 404)?;
    let path = entry
        .content
        .get(database_field.id.to_string())
        .and_then(Value::as_str)
        .filter(|path| path.starts_with(&format!("collaboration/database/{}/", activity.id)))
        .or_abort(404)?
        .to_owned();
    let name = format!(
        "entry-{}-{}.{}",
        entry.id,
        database_field.id,
        path.rsplit('.').next().unwrap_or("bin")
    );
    Ok(storage::disk(&private_storage::private())?.download(&path)?.name(name))
}

fn readable(
    activity: &CollaborativeActivity,
    viewer: &collaboration::Viewer,
    entry: DatabaseEntry,
) -> laravel::Result<DatabaseEntry> {
    laravel::abort_unless(
        entry.activity_id == activity.id && (entry.approved || entry.user_id == viewer.id() || viewer.manages),
        404,
    )?;
    Ok(entry)
}
