//! Adding, editing, approving, rating and commenting on glossary entries.

use laravel::prelude::*;
use laravel::validation::invalid;

use super::{back_to, toast};
use crate::actions::collaboration::{self, glossary, ratings};
use crate::models::{CollaborativeActivity, Course, GlossaryEntry, User};

#[laravel::input]
#[validate(authenticated)]
pub struct EntryForm {
    #[validate(required, min_length(1), max_length(255))]
    pub concept: String,
    #[validate(required, max_length(50000))]
    pub definition: String,
    #[validate(max_length(5000))]
    pub aliases: Option<String>,
    #[serde(default)]
    #[validate(max_items(20))]
    pub category_ids: Vec<i64>,
}

impl EntryForm {
    fn into_entry(self) -> glossary::NewEntry {
        glossary::NewEntry {
            concept: self.concept.trim().to_owned(),
            definition: self.definition,
            aliases: glossary::clean_aliases(self.aliases.as_deref().unwrap_or_default()),
            category_ids: self.category_ids,
        }
    }
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    Valid(input): Valid<EntryForm>,
) -> laravel::Result<Redirect> {
    let (activity, viewer) = collaboration::open(user, &course, "glossary", collaborative_activity, false).await?;
    let settings: glossary::Settings = activity.config();
    if !viewer.manages && !(settings.learner_entries && viewer.enrolled) {
        laravel::abort!(403, "Only teachers add entries to this glossary.");
    }
    let entry = glossary::add_entry(&course, &activity, &viewer.user, viewer.manages, input.into_entry()).await?;
    toast(if entry.approved {
        "Entry added."
    } else {
        "Entry added. It appears to others once a teacher approves it."
    })?;
    Ok(back_to(&course, &activity))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    glossary_entry: GlossaryEntry,
    Valid(input): Valid<EntryForm>,
) -> laravel::Result<Redirect> {
    let (activity, viewer) = collaboration::open(user, &course, "glossary", collaborative_activity, false).await?;
    let entry = owned(&activity, &viewer, glossary_entry)?;
    glossary::update_entry(&activity, entry, input.into_entry()).await?;
    toast("Entry updated.")?;
    Ok(back_to(&course, &activity))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    glossary_entry: GlossaryEntry,
) -> laravel::Result<Redirect> {
    let (activity, viewer) = collaboration::open(user, &course, "glossary", collaborative_activity, false).await?;
    let entry = owned(&activity, &viewer, glossary_entry)?;
    let author = entry.author_id;
    entry.delete().await?;
    glossary::refresh_grade(&activity, author).await?;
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
    glossary_entry: GlossaryEntry,
    Valid(input): Valid<ApprovalForm>,
) -> laravel::Result<Redirect> {
    let (activity, viewer) = collaboration::open(user, &course, "glossary", collaborative_activity, false).await?;
    laravel::abort_unless(viewer.manages && glossary_entry.activity_id == activity.id, 404)?;
    glossary::approve(&course, &activity, &viewer.user, glossary_entry, input.approved).await?;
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
    glossary_entry: GlossaryEntry,
    Valid(input): Valid<RatingForm>,
) -> laravel::Result<Redirect> {
    let (activity, viewer) = collaboration::open(user, &course, "glossary", collaborative_activity, false).await?;
    let settings: glossary::Settings = activity.config();
    let entry = readable(&activity, &viewer, glossary_entry)?;
    laravel::abort_unless(settings.allow_ratings, 404)?;
    if entry.author_id == viewer.id() {
        invalid!(rating => "You can't rate your own entry.");
    }
    ratings::rate(&activity, "glossary_entry", entry.id, viewer.id(), input.rating).await?;
    glossary::refresh_grade(&activity, entry.author_id).await?;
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
    glossary_entry: GlossaryEntry,
    Valid(input): Valid<CommentForm>,
) -> laravel::Result<Redirect> {
    let (activity, viewer) = collaboration::open(user, &course, "glossary", collaborative_activity, false).await?;
    let settings: glossary::Settings = activity.config();
    let entry = readable(&activity, &viewer, glossary_entry)?;
    laravel::abort_unless(settings.allow_comments, 404)?;
    ratings::comment(&activity, "glossary_entry", entry.id, viewer.id(), &input.body).await?;
    toast("Comment added.")?;
    Ok(back_to(&course, &activity))
}

/// Authors edit their own entries; staff edit any.
fn owned(
    activity: &CollaborativeActivity,
    viewer: &collaboration::Viewer,
    entry: GlossaryEntry,
) -> laravel::Result<GlossaryEntry> {
    laravel::abort_unless(
        entry.activity_id == activity.id && (entry.author_id == viewer.id() || viewer.manages),
        404,
    )?;
    Ok(entry)
}

fn readable(
    activity: &CollaborativeActivity,
    viewer: &collaboration::Viewer,
    entry: GlossaryEntry,
) -> laravel::Result<GlossaryEntry> {
    laravel::abort_unless(
        entry.activity_id == activity.id && (entry.approved || entry.author_id == viewer.id() || viewer.manages),
        404,
    )?;
    Ok(entry)
}
