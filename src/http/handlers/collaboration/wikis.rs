//! Reading and editing wiki pages, with history, diffs and restore.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use super::{frame, toast};
use crate::actions::collaboration::wiki::{self, Lease, SaveError};
use crate::actions::collaboration::{self, Viewer, activity_ref, course_ref};
use crate::actions::groups::Directory;
use crate::models::{CollaborativeActivity, Course, User, WikiPage, WikiSubwiki, WikiVersion};
use crate::support::lesson_content::render_markdown;

#[laravel::query]
pub struct WikiQuery {
    pub page: Option<String>,
    pub user: Option<i64>,
    pub group: Option<i64>,
    #[serde(default)]
    pub new: Option<u8>,
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    Query(query): Query<WikiQuery>,
) -> laravel::Result<Page> {
    let (activity, viewer) = collaboration::open(user, &course, "wiki", collaborative_activity, true).await?;
    let settings: wiki::Settings = activity.config();
    let scope = wiki::scope(&activity, &viewer, query.user, query.group).await?;
    let title = wiki::normalise_title(query.page.as_deref().unwrap_or(&settings.first_page));
    let title = if title.is_empty() {
        settings.first_page.clone()
    } else {
        title
    };
    let pages = wiki::pages(scope.subwiki.id).await?;
    let current = pages.iter().find(|page| page.title.eq_ignore_ascii_case(&title));
    let base = base_url(&course, &activity, &scope.subwiki);
    let titles: Vec<String> = pages.iter().map(|page| page.title.clone()).collect();
    let names = collaboration::names(
        &current
            .and_then(|page| page.updated_by_id)
            .into_iter()
            .collect::<Vec<_>>(),
    )
    .await?;

    Ok(inertia::render(
        "collaboration/Wiki",
        props! {
            course => course_ref(&course),
            activity => activity_ref(&course, &activity),
            page => current.map(|page| json!({
                "id": page.id,
                "title": page.title,
                "html": render_markdown(&wiki::expand_links(&page.body, &base, &titles)),
                "version": page.version,
                "updated_at": page.updated_at,
                "updated_by": page.updated_by_id.and_then(|id| names.get(&id).cloned()),
            })),
            title,
            pages => pages.iter().map(|page| json!({ "id": page.id, "title": page.title })).collect::<Vec<_>>(),
            edit_url => format!("{}/s/{}/edit", collaboration::learner_url(&course, &activity), scope.subwiki.id),
            history_url => current.map(|page| format!("{}/s/{}/pages/{}/history", collaboration::learner_url(&course, &activity), scope.subwiki.id, page.id)),
            base,
            editable => scope.editable,
            subwikis => subwikis(&course, &activity, &viewer, &scope.subwiki).await?,
            frame => frame(&course, &viewer).await?,
        },
    ))
}

/// The other wikis this viewer may switch to (groups' wikis, or learners' individual wikis for staff).
async fn subwikis(
    course: &Course,
    activity: &CollaborativeActivity,
    viewer: &Viewer,
    current: &WikiSubwiki,
) -> laravel::Result<Vec<serde_json::Value>> {
    let settings: wiki::Settings = activity.config();
    let base = collaboration::learner_url(course, activity);
    if settings.mode == "individual" {
        if !viewer.manages {
            return Ok(Vec::new());
        }
        return Ok(collaboration::learners(course.id)
            .await?
            .into_iter()
            .map(|learner| json!({ "label": learner.name, "url": format!("{base}?user={}", learner.id), "current": current.user_id == learner.id }))
            .collect());
    }
    if viewer.mode == crate::actions::groups::GroupMode::None {
        return Ok(Vec::new());
    }
    let directory = Directory::load(course.id).await?;
    Ok(directory
        .groups
        .iter()
        .filter(|group| wiki::access(activity, viewer, group.id, 0).0)
        .map(|group| json!({ "label": group.name, "url": format!("{base}?group={}", group.id), "current": current.group_id == group.id }))
        .collect())
}

fn base_url(course: &Course, activity: &CollaborativeActivity, subwiki: &WikiSubwiki) -> String {
    let base = collaboration::learner_url(course, activity);
    if subwiki.user_id == 0 && subwiki.group_id == 0 {
        base
    } else {
        format!("{base}/s/{}", subwiki.id)
    }
}

/// The subwiki-scoped URL form `/wikis/{id}/s/{subwiki}` used by links inside non-shared wikis.
pub async fn show_subwiki(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    wiki_subwiki: WikiSubwiki,
    Query(query): Query<WikiQuery>,
) -> laravel::Result<Page> {
    laravel::abort_unless(wiki_subwiki.activity_id == collaborative_activity.id, 404)?;
    let query = WikiQuery {
        user: (wiki_subwiki.user_id != 0).then_some(wiki_subwiki.user_id),
        group: (wiki_subwiki.group_id != 0).then_some(wiki_subwiki.group_id),
        ..query
    };
    show(Authenticated(user), course, collaborative_activity, Query(query)).await
}

/// Opens the editor: creates the page on first edit and takes the edit lease.
pub async fn edit(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    wiki_subwiki: WikiSubwiki,
    Query(query): Query<WikiQuery>,
) -> laravel::Result<Page> {
    let (activity, viewer) = collaboration::open(user, &course, "wiki", collaborative_activity, false).await?;
    let subwiki = editable_subwiki(&activity, &viewer, wiki_subwiki)?;
    let settings: wiki::Settings = activity.config();
    let title = wiki::normalise_title(query.page.as_deref().unwrap_or(&settings.first_page));
    if title.is_empty() {
        laravel::abort!(404);
    }
    let mut page = match wiki::page(subwiki.id, &title).await? {
        Some(page) => page,
        None => wiki::create_page(&subwiki, &title).await?,
    };
    let lease = wiki::acquire(&mut page, &viewer.user).await?;
    let holder = match &lease {
        Lease::Held { by, until } => {
            let names = collaboration::names(&[*by]).await?;
            Some(json!({ "name": names.get(by), "until": until }))
        }
        Lease::Granted(_) => None,
    };

    Ok(inertia::render(
        "collaboration/WikiEdit",
        props! {
            course => course_ref(&course),
            activity => activity_ref(&course, &activity),
            page => json!({ "id": page.id, "title": page.title, "body": page.body, "version": page.version }),
            locked_by => holder,
            lease_until => match lease { Lease::Granted(until) => Some(until), Lease::Held { .. } => None },
            back => format!("{}?page={}", base_url(&course, &activity, &subwiki), url::form_urlencoded::byte_serialize(page.title.as_bytes()).collect::<String>()),
            save_url => format!("{}/s/{}/pages/{}", collaboration::learner_url(&course, &activity), subwiki.id, page.id),
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct PageForm {
    #[validate(max_length(200000))]
    pub body: Option<String>,
    #[validate(required, min_value(0))]
    pub version: i32,
    #[validate(max_length(255))]
    pub note: Option<String>,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    wiki_subwiki: WikiSubwiki,
    wiki_page: WikiPage,
    Valid(input): Valid<PageForm>,
) -> laravel::Result<Redirect> {
    let (activity, viewer) = collaboration::open(user, &course, "wiki", collaborative_activity, false).await?;
    let subwiki = editable_subwiki(&activity, &viewer, wiki_subwiki)?;
    laravel::abort_unless(wiki_page.subwiki_id == subwiki.id, 404)?;
    let mut page = wiki_page;
    let body = input.body.unwrap_or_default();
    match wiki::save(
        &course,
        &activity,
        &mut page,
        &viewer.user,
        &body,
        input.version,
        input.note,
    )
    .await?
    {
        Ok(_) => {}
        Err(SaveError::Locked) => invalid!(body => "Someone else is editing this page. Try again when they finish."),
        Err(SaveError::Stale) => {
            invalid!(body => "This page changed while you were editing. Copy your text, reload, and apply your changes again.")
        }
    }
    toast("Page saved.")?;
    Ok(Redirect::to(format!(
        "{}?page={}",
        base_url(&course, &activity, &subwiki),
        url::form_urlencoded::byte_serialize(page.title.as_bytes()).collect::<String>()
    )))
}

/// Releases the edit lease when the editor is cancelled.
pub async fn destroy_lock(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    wiki_subwiki: WikiSubwiki,
    wiki_page: WikiPage,
) -> laravel::Result<Redirect> {
    let (activity, viewer) = collaboration::open(user, &course, "wiki", collaborative_activity, false).await?;
    let subwiki = editable_subwiki(&activity, &viewer, wiki_subwiki)?;
    laravel::abort_unless(wiki_page.subwiki_id == subwiki.id, 404)?;
    wiki::release(&wiki_page, &viewer.user).await?;
    Ok(Redirect::to(format!(
        "{}?page={}",
        base_url(&course, &activity, &subwiki),
        url::form_urlencoded::byte_serialize(wiki_page.title.as_bytes()).collect::<String>()
    )))
}

#[laravel::query]
pub struct HistoryQuery {
    pub from: Option<i32>,
    pub to: Option<i32>,
}

pub async fn history(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    wiki_subwiki: WikiSubwiki,
    wiki_page: WikiPage,
    Query(query): Query<HistoryQuery>,
) -> laravel::Result<Page> {
    let (activity, viewer) = collaboration::open(user, &course, "wiki", collaborative_activity, false).await?;
    laravel::abort_unless(
        wiki_subwiki.activity_id == activity.id && wiki_page.subwiki_id == wiki_subwiki.id,
        404,
    )?;
    let (readable, editable) = wiki::access(&activity, &viewer, wiki_subwiki.group_id, wiki_subwiki.user_id);
    laravel::abort_unless(readable, 404)?;
    let versions = wiki::versions(wiki_page.id).await?;
    let authors: Vec<i64> = versions.iter().filter_map(|version| version.author_id).collect();
    let names = collaboration::names(&authors).await?;

    let to = query.to.unwrap_or(wiki_page.version);
    let from = query.from.unwrap_or(to - 1);
    let body_of = |number: i32| {
        versions
            .iter()
            .find(|version| version.version == number)
            .map_or("", |version| version.body.as_str())
    };
    let diff = (to > 0).then(|| wiki::diff(body_of(from), body_of(to)));

    Ok(inertia::render(
        "collaboration/WikiHistory",
        props! {
            course => course_ref(&course),
            activity => activity_ref(&course, &activity),
            page => json!({ "id": wiki_page.id, "title": wiki_page.title, "version": wiki_page.version }),
            versions => versions.iter().map(|version| json!({
                "version": version.version,
                "author": version.author_id.and_then(|id| names.get(&id).cloned()),
                "note": version.note,
                "created_at": version.created_at,
            })).collect::<Vec<_>>(),
            from,
            to,
            diff,
            editable,
            back => format!("{}?page={}", base_url(&course, &activity, &wiki_subwiki), url::form_urlencoded::byte_serialize(wiki_page.title.as_bytes()).collect::<String>()),
            base => format!("{}/s/{}/pages/{}", collaboration::learner_url(&course, &activity), wiki_subwiki.id, wiki_page.id),
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct RestoreForm {
    #[validate(required, min_value(1))]
    pub version: i32,
}

/// Restores an old version by saving its text as a new version, so history is never rewritten.
pub async fn restore(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    wiki_subwiki: WikiSubwiki,
    wiki_page: WikiPage,
    Valid(input): Valid<RestoreForm>,
) -> laravel::Result<Redirect> {
    let (activity, viewer) = collaboration::open(user, &course, "wiki", collaborative_activity, false).await?;
    let subwiki = editable_subwiki(&activity, &viewer, wiki_subwiki)?;
    laravel::abort_unless(wiki_page.subwiki_id == subwiki.id, 404)?;
    let old = WikiVersion::query()
        .filter(WikiVersion::page_id.eq(wiki_page.id) & WikiVersion::version.eq(input.version))
        .first()
        .await?
        .or_abort(404)?;
    let mut page = wiki_page;
    let version = page.version;
    match wiki::save(
        &course,
        &activity,
        &mut page,
        &viewer.user,
        &old.body,
        version,
        Some(format!("Restored version {}", old.version)),
    )
    .await?
    {
        Ok(_) => {}
        Err(SaveError::Locked) => invalid!(version => "Someone is editing this page right now. Try again shortly."),
        Err(SaveError::Stale) => invalid!(version => "The page changed. Reload and try again."),
    }
    toast(format!("Version {} restored.", old.version))?;
    Ok(Redirect::to(format!(
        "{}?page={}",
        base_url(&course, &activity, &subwiki),
        url::form_urlencoded::byte_serialize(page.title.as_bytes()).collect::<String>()
    )))
}

fn editable_subwiki(
    activity: &CollaborativeActivity,
    viewer: &Viewer,
    subwiki: WikiSubwiki,
) -> laravel::Result<WikiSubwiki> {
    laravel::abort_unless(subwiki.activity_id == activity.id, 404)?;
    let (readable, editable) = wiki::access(activity, viewer, subwiki.group_id, subwiki.user_id);
    laravel::abort_unless(readable, 404)?;
    laravel::abort_unless(editable, 403)?;
    Ok(subwiki)
}
