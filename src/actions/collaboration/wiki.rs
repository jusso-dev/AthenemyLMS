//! Wiki: collaborative or individual wikis (per learner, or per group under group mode), pages
//! linked with `[[Page title]]`, full version history with line diffs and restore, and a short
//! edit lease so two people don't overwrite each other.

use laravel::db;
use laravel::model::{create, update};
use laravel::time::{Timestamp, ToSpan};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{Viewer, record_event};
use crate::actions::groups::GroupMode;
use crate::models::{CollaborativeActivity, Course, User, WikiPage, WikiSubwiki, WikiVersion};

pub const LEASE_MINUTES: i64 = 10;
pub const MAX_BODY: usize = 200_000;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// `collaborative` (one wiki everyone edits) or `individual` (one per learner).
    pub mode: String,
    pub first_page: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mode: "collaborative".to_owned(),
            first_page: "Home".to_owned(),
        }
    }
}

/// Which subwiki a viewer is looking at, and whether they may edit it.
pub struct Scope {
    pub subwiki: WikiSubwiki,
    pub editable: bool,
}

/// Resolves the subwiki for a request. Individual wikis belong to one learner (staff may open
/// any); in separate or visible group mode a collaborative wiki belongs to one group.
pub async fn scope(
    activity: &CollaborativeActivity,
    viewer: &Viewer,
    requested_user: Option<i64>,
    requested_group: Option<i64>,
) -> laravel::Result<Scope> {
    let settings: Settings = activity.config();
    let individual = settings.mode == "individual";
    let grouped = viewer.mode != GroupMode::None && !individual;

    let user_id = if individual {
        requested_user.unwrap_or(viewer.id())
    } else {
        0
    };
    let group_id = if grouped {
        requested_group.unwrap_or_else(|| viewer.own_groups.first().copied().unwrap_or(0))
    } else {
        0
    };
    let subwiki = subwiki(activity.id, group_id, user_id).await?;
    let (readable, editable) = access(activity, viewer, subwiki.group_id, subwiki.user_id);
    laravel::abort_unless(readable, 404)?;

    Ok(Scope { subwiki, editable })
}

/// Whether a viewer may read and edit the subwiki for `group_id` / `user_id`.
pub fn access(activity: &CollaborativeActivity, viewer: &Viewer, group_id: i64, user_id: i64) -> (bool, bool) {
    let settings: Settings = activity.config();
    if settings.mode == "individual" {
        let own = user_id == viewer.id();
        return (own || viewer.manages, own || viewer.manages);
    }
    if viewer.mode == GroupMode::None {
        return (group_id == 0, group_id == 0);
    }

    let member = viewer.own_groups.contains(&group_id) || (group_id == 0 && viewer.own_groups.is_empty());
    let readable = member
        || viewer.mode == GroupMode::Visible
        || viewer
            .visible_groups
            .as_ref()
            .is_none_or(|groups| groups.contains(&group_id));
    (readable, member || (viewer.manages && readable))
}

pub async fn subwiki(activity_id: i64, group_id: i64, user_id: i64) -> laravel::Result<WikiSubwiki> {
    let now = laravel::now().timestamp();
    db::query!(
        "INSERT INTO wiki_subwikis (activity_id, group_id, user_id, created_at, updated_at)
         VALUES ({activity_id}, {group_id}, {user_id}, {now}, {now})
         ON CONFLICT (activity_id, group_id, user_id) DO NOTHING"
    )
    .statement()
    .await?;
    WikiSubwiki::query()
        .filter(
            WikiSubwiki::activity_id.eq(activity_id)
                & WikiSubwiki::group_id.eq(group_id)
                & WikiSubwiki::user_id.eq(user_id),
        )
        .first_or_fail()
        .await
}

pub async fn pages(subwiki_id: i64) -> laravel::Result<Vec<WikiPage>> {
    WikiPage::query()
        .filter(WikiPage::subwiki_id.eq(subwiki_id))
        .order_by(WikiPage::title)
        .get()
        .await
}

pub async fn page(subwiki_id: i64, title: &str) -> laravel::Result<Option<WikiPage>> {
    WikiPage::query()
        .filter(WikiPage::subwiki_id.eq(subwiki_id) & WikiPage::title.eq(normalise_title(title)))
        .first()
        .await
}

pub fn normalise_title(title: &str) -> String {
    title
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(200)
        .collect()
}

/// Replaces `[[Title]]` and `[[Title|label]]` with Markdown links to wiki pages before rendering.
/// Titles are URL-encoded and labels have Markdown punctuation escaped, so a link can't smuggle
/// markup; the shared renderer sanitises the result anyway.
pub fn expand_links(body: &str, base: &str, existing: &[String]) -> String {
    let mut out = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(start) = rest.find("[[") {
        let Some(end) = rest[start + 2..].find("]]") else { break };
        out.push_str(&rest[..start]);
        let inner = &rest[start + 2..start + 2 + end];
        let (title, label) = match inner.split_once('|') {
            Some((title, label)) => (title, label),
            None => (inner, inner),
        };
        let title = normalise_title(title);
        if title.is_empty() || inner.contains('\n') {
            out.push_str(&rest[start..start + 2 + end + 2]);
        } else {
            let exists = existing.iter().any(|page| page.eq_ignore_ascii_case(&title));
            let href = format!(
                "{base}?page={}",
                url::form_urlencoded::byte_serialize(title.as_bytes()).collect::<String>()
            );
            let label = escape_markdown(label.trim());
            if exists {
                out.push_str(&format!("[{label}]({href})"));
            } else {
                out.push_str(&format!("[{label} (new page)]({href}&new=1)"));
            }
        }
        rest = &rest[start + 2 + end + 2..];
    }
    out.push_str(rest);
    out
}

fn escape_markdown(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(c, '[' | ']' | '(' | ')' | '\\' | '<' | '>' | '*' | '_' | '`' | '!') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

#[derive(Debug, PartialEq, Eq)]
pub enum Lease {
    Granted(Timestamp),
    Held { by: i64, until: Timestamp },
}

/// Takes (or renews) the edit lease on a page for `user`. Expired leases are free to take.
pub async fn acquire(page: &mut WikiPage, user: &User) -> laravel::Result<Lease> {
    let now = laravel::now().timestamp();
    if let (Some(by), Some(until)) = (page.locked_by_id, page.locked_until)
        && by != user.id
        && until > now
    {
        return Ok(Lease::Held { by, until });
    }
    let until = now.checked_add((LEASE_MINUTES * 60).seconds()).unwrap_or(now);
    let (page_id, user_id) = (page.id, user.id);
    let taken = db::query!(
        "UPDATE wiki_pages SET locked_by_id = {user_id}, locked_until = {until}
         WHERE id = {page_id} AND (locked_by_id IS NULL OR locked_by_id = {user_id} OR locked_until IS NULL OR locked_until <= {now})"
    )
    .update()
    .await?;
    if taken == 0 {
        let fresh = WikiPage::find_or_fail(page.id).await?;
        return Ok(Lease::Held {
            by: fresh.locked_by_id.unwrap_or_default(),
            until: fresh.locked_until.unwrap_or(now),
        });
    }
    page.locked_by_id = Some(user.id);
    page.locked_until = Some(until);
    Ok(Lease::Granted(until))
}

pub async fn release(page: &WikiPage, user: &User) -> laravel::Result<()> {
    let (page_id, user_id) = (page.id, user.id);
    db::query!("UPDATE wiki_pages SET locked_by_id = NULL, locked_until = NULL WHERE id = {page_id} AND locked_by_id = {user_id}")
        .update()
        .await?;
    Ok(())
}

pub async fn create_page(subwiki: &WikiSubwiki, title: &str) -> laravel::Result<WikiPage> {
    create!(WikiPage {
        subwiki_id: subwiki.id,
        title: normalise_title(title),
        body: "",
    })
    .await
}

#[derive(Debug, PartialEq, Eq)]
pub enum SaveError {
    Locked,
    Stale,
}

/// Saves a new version. The editor must hold the lease (or the page must be free) and must have
/// started from the current version, so concurrent edits are never silently lost.
pub async fn save(
    course: &Course,
    activity: &CollaborativeActivity,
    page: &mut WikiPage,
    user: &User,
    body: &str,
    base_version: i32,
    note: Option<String>,
) -> laravel::Result<Result<WikiVersion, SaveError>> {
    let now = laravel::now().timestamp();
    if page.locked_by_id.is_some_and(|by| by != user.id) && page.locked_until.is_some_and(|until| until > now) {
        return Ok(Err(SaveError::Locked));
    }
    if base_version != page.version {
        return Ok(Err(SaveError::Stale));
    }

    let version = page.version + 1;
    let created = create!(WikiVersion {
        page_id: page.id,
        version,
        body,
        author_id: Some(user.id),
        note,
    })
    .await?;
    update!(page {
        body,
        version,
        updated_by_id: Some(user.id),
        locked_by_id: None::<i64>,
        locked_until: None::<Timestamp>,
    })
    .await?;

    record_event(
        "wiki.page_updated",
        course,
        activity,
        Some(user.id),
        json!({ "page": { "id": page.id, "title": page.title, "version": version } }),
        format!("{}:{}", page.id, version),
    )
    .await?;
    super::progress_changed(user.id, course).await?;

    Ok(Ok(created))
}

pub async fn versions(page_id: i64) -> laravel::Result<Vec<WikiVersion>> {
    WikiVersion::query()
        .filter(WikiVersion::page_id.eq(page_id))
        .order_by(WikiVersion::version.desc())
        .get()
        .await
}

/// One line of a diff between two versions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DiffLine {
    /// `same`, `added` or `removed`.
    pub kind: &'static str,
    pub text: String,
}

/// A line diff (longest common subsequence). Very large inputs fall back to a whole-text replace
/// so the comparison stays bounded.
pub fn diff(old: &str, new: &str) -> Vec<DiffLine> {
    let a: Vec<&str> = old.lines().collect();
    let b: Vec<&str> = new.lines().collect();
    if a.len() * b.len() > 4_000_000 {
        return a
            .iter()
            .map(|line| DiffLine {
                kind: "removed",
                text: (*line).to_owned(),
            })
            .chain(b.iter().map(|line| DiffLine {
                kind: "added",
                text: (*line).to_owned(),
            }))
            .collect();
    }

    let mut table = vec![vec![0u32; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            table[i][j] = if a[i] == b[j] {
                table[i + 1][j + 1] + 1
            } else {
                table[i + 1][j].max(table[i][j + 1])
            };
        }
    }

    let (mut i, mut j) = (0, 0);
    let mut lines = Vec::new();
    while i < a.len() && j < b.len() {
        if a[i] == b[j] {
            lines.push(DiffLine {
                kind: "same",
                text: a[i].to_owned(),
            });
            i += 1;
            j += 1;
        } else if table[i + 1][j] >= table[i][j + 1] {
            lines.push(DiffLine {
                kind: "removed",
                text: a[i].to_owned(),
            });
            i += 1;
        } else {
            lines.push(DiffLine {
                kind: "added",
                text: b[j].to_owned(),
            });
            j += 1;
        }
    }
    lines.extend(a[i..].iter().map(|line| DiffLine {
        kind: "removed",
        text: (*line).to_owned(),
    }));
    lines.extend(b[j..].iter().map(|line| DiffLine {
        kind: "added",
        text: (*line).to_owned(),
    }));
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diffs_mark_added_and_removed_lines() {
        let lines = diff("a\nb\nc", "a\nc\nd");
        let kinds: Vec<&str> = lines.iter().map(|line| line.kind).collect();
        assert_eq!(kinds, vec!["same", "removed", "same", "added"]);
    }

    #[test]
    fn links_expand_to_escaped_markdown() {
        let out = expand_links(
            "See [[Getting started]] and [[Missing|a](javascript:x)]]",
            "/w",
            &["Getting started".into()],
        );
        assert!(out.contains("[Getting started](/w?page=Getting+started)"));
        assert!(out.contains("\\]\\(javascript:x\\) (new page)"));
        assert!(!out.contains("](javascript"));
    }
}
