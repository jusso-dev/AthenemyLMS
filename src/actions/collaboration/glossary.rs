//! Glossary: terms with aliases and categories, an approval workflow, ratings, Moodle XML
//! export/import, and opt-in auto-linking of terms in lesson content.

use std::collections::HashMap;

use laravel::db;
use laravel::model::{create, update};
use quick_xml::events::Event;
use quick_xml::reader::Reader;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::record_event;
use crate::models::{CollaborativeActivity, Course, CourseModule, GlossaryCategory, GlossaryEntry, User};

pub const MAX_IMPORT_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_IMPORT_ENTRIES: usize = 2000;
const MAX_LINK_TERMS: usize = 500;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Learner entries wait for a teacher's approval before others see them.
    pub approval_required: bool,
    /// Link this glossary's terms wherever they appear in the course's lessons and pages.
    pub auto_link: bool,
    pub allow_ratings: bool,
    pub allow_comments: bool,
    /// Learners may add entries (otherwise only teachers do).
    pub learner_entries: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            approval_required: true,
            auto_link: false,
            allow_ratings: false,
            allow_comments: true,
            learner_entries: true,
        }
    }
}

pub struct NewEntry {
    pub concept: String,
    pub definition: String,
    pub aliases: Vec<String>,
    pub category_ids: Vec<i64>,
}

/// Cleans user-supplied aliases: trimmed, deduplicated, no empties, at most 20.
pub fn clean_aliases(raw: &str) -> Vec<String> {
    let mut aliases: Vec<String> = Vec::new();
    for alias in raw.split([',', '\n']) {
        let alias: String = alias.trim().chars().take(255).collect();
        if !alias.is_empty() && !aliases.iter().any(|seen| seen.eq_ignore_ascii_case(&alias)) {
            aliases.push(alias);
        }
    }
    aliases.truncate(20);
    aliases
}

pub async fn add_entry(
    course: &Course,
    activity: &CollaborativeActivity,
    author: &User,
    manages: bool,
    entry: NewEntry,
) -> laravel::Result<GlossaryEntry> {
    let settings: Settings = activity.config();
    let approved = manages || !settings.approval_required;
    let category_ids = valid_categories(activity.id, &entry.category_ids).await?;
    let now = laravel::now().timestamp();

    let created = create!(GlossaryEntry {
        activity_id: activity.id,
        author_id: author.id,
        concept: entry.concept.trim(),
        definition: entry.definition,
        aliases: json!(entry.aliases),
        category_ids: json!(category_ids),
        approved,
        approved_at: approved.then_some(now),
        approved_by_id: approved.then_some(author.id),
    })
    .await?;

    if approved {
        approved_event(course, activity, &created, author).await?;
        super::progress_changed(created.author_id, course).await?;
    }
    Ok(created)
}

pub async fn update_entry(
    activity: &CollaborativeActivity,
    mut entry: GlossaryEntry,
    changes: NewEntry,
) -> laravel::Result<GlossaryEntry> {
    let category_ids = valid_categories(activity.id, &changes.category_ids).await?;
    update!(entry {
        concept: changes.concept.trim(),
        definition: changes.definition,
        aliases: json!(changes.aliases),
        category_ids: json!(category_ids),
    })
    .await?;
    Ok(entry)
}

pub async fn approve(
    course: &Course,
    activity: &CollaborativeActivity,
    actor: &User,
    mut entry: GlossaryEntry,
    approved: bool,
) -> laravel::Result<()> {
    if entry.approved == approved {
        return Ok(());
    }
    let now = laravel::now().timestamp();
    update!(entry {
        approved,
        approved_at: approved.then_some(now),
        approved_by_id: approved.then_some(actor.id),
    })
    .await?;
    if approved {
        approved_event(course, activity, &entry, actor).await?;
    }
    refresh_grade(activity, entry.author_id).await?;
    super::progress_changed(entry.author_id, course).await
}

async fn approved_event(
    course: &Course,
    activity: &CollaborativeActivity,
    entry: &GlossaryEntry,
    actor: &User,
) -> laravel::Result<()> {
    record_event(
        "glossary.entry_approved",
        course,
        activity,
        Some(entry.author_id),
        json!({ "entry": { "id": entry.id, "concept": entry.concept }, "approved_by": actor.id }),
        format!("{}", entry.id),
    )
    .await
}

/// Writes an author's rating-based grade into the glossary's gradebook column.
pub async fn refresh_grade(activity: &CollaborativeActivity, author_id: i64) -> laravel::Result<()> {
    let settings: Settings = activity.config();
    if !settings.allow_ratings {
        return Ok(());
    }
    let grade = super::ratings::author_grade(activity, "glossary_entry", author_id).await?;
    super::record_grade(activity.assessment_id, author_id, grade).await
}

async fn valid_categories(activity_id: i64, ids: &[i64]) -> laravel::Result<Vec<i64>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    GlossaryCategory::query()
        .filter(GlossaryCategory::activity_id.eq(activity_id) & GlossaryCategory::id.is_in(ids.to_vec()))
        .pluck(GlossaryCategory::id)
        .await
}

/// Entries a viewer may read: approved ones, their own pending ones, and everything for staff.
pub async fn visible_entries(activity_id: i64, viewer_id: i64, manages: bool) -> laravel::Result<Vec<GlossaryEntry>> {
    let mut query = GlossaryEntry::query().filter(GlossaryEntry::activity_id.eq(activity_id));
    if !manages {
        query = query.filter(GlossaryEntry::approved.eq(true) | GlossaryEntry::author_id.eq(viewer_id));
    }
    let mut entries = query.get().await?;
    entries.sort_by_key(|entry| (entry.concept.to_lowercase(), entry.id));
    Ok(entries)
}

/// The letter an entry files under in the A–Z browser: its first letter, or `#` for anything else.
pub fn letter_of(concept: &str) -> String {
    concept
        .trim()
        .chars()
        .next()
        .filter(|c| c.is_alphabetic())
        .map_or_else(|| "#".to_owned(), |c| c.to_uppercase().collect())
}

pub fn matches(entry: &GlossaryEntry, needle: &str) -> bool {
    let needle = needle.to_lowercase();
    entry.concept.to_lowercase().contains(&needle)
        || entry.definition.to_lowercase().contains(&needle)
        || entry
            .alias_list()
            .iter()
            .any(|alias| alias.to_lowercase().contains(&needle))
}

// --- Moodle XML -------------------------------------------------------------------------------

/// Exports a glossary in Moodle's glossary XML format.
pub async fn export_xml(activity: &CollaborativeActivity) -> laravel::Result<String> {
    let entries = GlossaryEntry::query()
        .filter(GlossaryEntry::activity_id.eq(activity.id) & GlossaryEntry::approved.eq(true))
        .order_by(GlossaryEntry::concept)
        .get()
        .await?;
    let categories: HashMap<i64, String> = GlossaryCategory::query()
        .filter(GlossaryCategory::activity_id.eq(activity.id))
        .get()
        .await?
        .into_iter()
        .map(|category| (category.id, category.name))
        .collect();

    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<GLOSSARY><INFO>\n");
    xml.push_str(&format!("<NAME>{}</NAME>\n", escape(&activity.title)));
    xml.push_str(&format!(
        "<INTRO>{}</INTRO>\n<INTROFORMAT>4</INTROFORMAT>\n<ALLOWDUPLICATEDENTRIES>1</ALLOWDUPLICATEDENTRIES>\n<DISPLAYFORMAT>dictionary</DISPLAYFORMAT>\n<SHOWSPECIAL>1</SHOWSPECIAL>\n<SHOWALPHABET>1</SHOWALPHABET>\n<SHOWALL>1</SHOWALL>\n<ALLOWCOMMENTS>0</ALLOWCOMMENTS>\n<USEDYNALINK>{}</USEDYNALINK>\n<DEFAULTAPPROVAL>1</DEFAULTAPPROVAL>\n<GLOBALGLOSSARY>0</GLOBALGLOSSARY>\n<ENTBYPAGE>10</ENTBYPAGE>\n<ENTRIES>\n",
        escape(activity.intro.as_deref().unwrap_or_default()),
        u8::from(activity.config::<Settings>().auto_link),
    ));
    for entry in &entries {
        xml.push_str("<ENTRY>\n");
        xml.push_str(&format!("<CONCEPT>{}</CONCEPT>\n", escape(&entry.concept)));
        xml.push_str(&format!("<DEFINITION>{}</DEFINITION>\n", escape(&entry.definition)));
        xml.push_str("<FORMAT>4</FORMAT>\n<USEDYNALINK>1</USEDYNALINK>\n<CASESENSITIVE>0</CASESENSITIVE>\n<FULLMATCH>1</FULLMATCH>\n<TEACHERENTRY>1</TEACHERENTRY>\n");
        let aliases = entry.alias_list();
        if !aliases.is_empty() {
            xml.push_str("<ALIASES>\n");
            for alias in aliases {
                xml.push_str(&format!("<ALIAS><NAME>{}</NAME></ALIAS>\n", escape(&alias)));
            }
            xml.push_str("</ALIASES>\n");
        }
        let names: Vec<&String> = entry
            .category_list()
            .iter()
            .filter_map(|id| categories.get(id))
            .collect();
        if !names.is_empty() {
            xml.push_str("<CATEGORIES>\n");
            for name in names {
                xml.push_str(&format!(
                    "<CATEGORY><NAME>{}</NAME><USEDYNALINK>0</USEDYNALINK></CATEGORY>\n",
                    escape(name)
                ));
            }
            xml.push_str("</CATEGORIES>\n");
        }
        xml.push_str("</ENTRY>\n");
    }
    xml.push_str("</ENTRIES>\n</INFO></GLOSSARY>\n");
    Ok(xml)
}

#[derive(Debug, Default, PartialEq)]
pub struct ImportedEntry {
    pub concept: String,
    pub definition: String,
    pub aliases: Vec<String>,
    pub categories: Vec<String>,
}

/// Parses Moodle glossary XML. Unknown elements are ignored; entries without a concept or
/// definition are skipped. DTDs and entity declarations are rejected.
pub fn parse_xml(xml: &str) -> Result<Vec<ImportedEntry>, String> {
    if xml.len() > MAX_IMPORT_BYTES {
        return Err("Glossary files must be 2 MB or smaller.".into());
    }
    if xml.contains("<!DOCTYPE") || xml.contains("<!ENTITY") {
        return Err("The file contains a DTD, which isn't allowed.".into());
    }
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut entries = Vec::new();
    let mut path: Vec<String> = Vec::new();
    let mut current: Option<ImportedEntry> = None;
    let mut text = String::new();
    let mut saw_glossary = false;

    loop {
        match reader.read_event() {
            Ok(Event::Start(start)) => {
                let name = String::from_utf8_lossy(start.name().as_ref()).to_ascii_uppercase();
                if name == "GLOSSARY" {
                    saw_glossary = true;
                }
                if name == "ENTRY" {
                    current = Some(ImportedEntry::default());
                }
                path.push(name);
                text.clear();
            }
            Ok(Event::Text(value)) => {
                let decoded = value
                    .decode()
                    .map_err(|_| "The file isn't valid UTF-8 XML.".to_string())?;
                let unescaped = quick_xml::escape::unescape(&decoded)
                    .map_err(|_| "The file contains an unknown XML entity.".to_string())?;
                text.push_str(&unescaped);
            }
            Ok(Event::CData(value)) => text.push_str(&String::from_utf8_lossy(&value)),
            Ok(Event::GeneralRef(reference)) => {
                let name = String::from_utf8_lossy(&reference).to_string();
                let resolved = match name.as_str() {
                    "amp" => "&".to_owned(),
                    "lt" => "<".to_owned(),
                    "gt" => ">".to_owned(),
                    "quot" => "\"".to_owned(),
                    "apos" => "'".to_owned(),
                    _ => match reference.resolve_char_ref() {
                        Ok(Some(c)) => c.to_string(),
                        _ => return Err("The file contains an unknown XML entity.".into()),
                    },
                };
                text.push_str(&resolved);
            }
            Ok(Event::End(_)) => {
                let name = path.pop().unwrap_or_default();
                let parent = path.last().map(String::as_str);
                if let Some(entry) = current.as_mut() {
                    let value = text.trim().to_owned();
                    match (name.as_str(), parent) {
                        ("CONCEPT", Some("ENTRY")) => entry.concept = value.chars().take(255).collect(),
                        ("DEFINITION", Some("ENTRY")) => entry.definition = value.chars().take(100_000).collect(),
                        ("NAME", Some("ALIAS")) if !value.is_empty() => {
                            entry.aliases.push(value.chars().take(255).collect())
                        }
                        ("NAME", Some("CATEGORY")) if !value.is_empty() => {
                            entry.categories.push(value.chars().take(255).collect())
                        }
                        _ => {}
                    }
                }
                if name == "ENTRY"
                    && let Some(entry) = current.take()
                    && !entry.concept.is_empty()
                    && !entry.definition.is_empty()
                {
                    entries.push(entry);
                    if entries.len() > MAX_IMPORT_ENTRIES {
                        return Err(format!("Import at most {MAX_IMPORT_ENTRIES} entries at a time."));
                    }
                }
                text.clear();
            }
            Ok(Event::DocType(_)) => return Err("The file contains a DTD, which isn't allowed.".into()),
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(_) => return Err("The file isn't valid glossary XML.".into()),
        }
    }

    if !saw_glossary {
        return Err("The file isn't a Moodle glossary export (no <GLOSSARY> element).".into());
    }
    Ok(entries)
}

/// Imports parsed entries as the importer (a teacher), creating categories by name.
pub async fn import(
    course: &Course,
    activity: &CollaborativeActivity,
    actor: &User,
    entries: Vec<ImportedEntry>,
) -> laravel::Result<usize> {
    let mut categories: HashMap<String, i64> = GlossaryCategory::query()
        .filter(GlossaryCategory::activity_id.eq(activity.id))
        .get()
        .await?
        .into_iter()
        .map(|category| (category.name.to_lowercase(), category.id))
        .collect();
    let mut count = 0;
    for entry in entries {
        let mut category_ids = Vec::new();
        for name in &entry.categories {
            let id = match categories.get(&name.to_lowercase()) {
                Some(id) => *id,
                None => {
                    let category = create!(GlossaryCategory {
                        activity_id: activity.id,
                        name: name.as_str(),
                    })
                    .await?;
                    categories.insert(name.to_lowercase(), category.id);
                    category.id
                }
            };
            category_ids.push(id);
        }
        add_entry(
            course,
            activity,
            actor,
            true,
            NewEntry {
                concept: entry.concept,
                definition: entry.definition,
                aliases: entry.aliases.into_iter().take(20).collect(),
                category_ids,
            },
        )
        .await?;
        count += 1;
    }
    Ok(count)
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

// --- Auto-linking -----------------------------------------------------------------------------

/// A term to link and where it points.
#[derive(Clone, Debug)]
pub struct LinkTerm {
    pub term: String,
    pub href: String,
    pub concept: String,
}

/// Terms from the course's auto-linking glossaries that are visible in the outline.
pub async fn link_terms(course: &Course) -> laravel::Result<Vec<LinkTerm>> {
    let course_id = course.id;
    let glossaries = CollaborativeActivity::query()
        .filter(CollaborativeActivity::course_id.eq(course_id) & CollaborativeActivity::kind.eq("glossary"))
        .get()
        .await?
        .into_iter()
        .filter(|activity| activity.config::<Settings>().auto_link)
        .collect::<Vec<_>>();
    if glossaries.is_empty() {
        return Ok(Vec::new());
    }
    let ids: Vec<i64> = glossaries.iter().map(|glossary| glossary.id).collect();
    let visible: Vec<i64> = CourseModule::query()
        .filter(
            CourseModule::course_id.eq(course_id)
                & CourseModule::kind.eq("glossary")
                & CourseModule::visible.eq(true)
                & CourseModule::ref_id.is_in(ids.clone()),
        )
        .pluck(CourseModule::ref_id)
        .await?
        .into_iter()
        .flatten()
        .collect();
    if visible.is_empty() {
        return Ok(Vec::new());
    }

    let entries = GlossaryEntry::query()
        .filter(GlossaryEntry::activity_id.is_in(visible) & GlossaryEntry::approved.eq(true))
        .order_by(GlossaryEntry::id)
        .get()
        .await?;
    let mut terms = Vec::new();
    for entry in entries {
        let href = format!(
            "/learn/{}/glossaries/{}?entry={}",
            course.slug, entry.activity_id, entry.id
        );
        for term in std::iter::once(entry.concept.clone()).chain(entry.alias_list()) {
            if term.chars().count() >= 2 {
                terms.push(LinkTerm {
                    term,
                    href: href.clone(),
                    concept: entry.concept.clone(),
                });
            }
        }
    }
    // Longest first so "learning outcome" wins over "outcome"...
    terms.sort_by_key(|term| std::cmp::Reverse(term.term.chars().count()));
    terms.truncate(MAX_LINK_TERMS);
    Ok(terms)
}

/// Links the first whole-word, case-insensitive occurrence of each term in already-sanitised
/// HTML. Text inside links, code, preformatted blocks and headings is left alone. Matching runs on
/// decoded text and every inserted piece is re-escaped, so the output stays as safe as the input.
pub fn autolink(html: &str, terms: &[LinkTerm]) -> String {
    if terms.is_empty() {
        return html.to_owned();
    }
    let lowered: Vec<(String, &LinkTerm)> = terms.iter().map(|term| (term.term.to_lowercase(), term)).collect();
    let mut linked: Vec<bool> = vec![false; terms.len()];
    let mut out = String::with_capacity(html.len() + 256);
    let mut skip_depth = 0usize;
    let mut rest = html;

    while !rest.is_empty() {
        if rest.starts_with('<') {
            let end = rest.find('>').map_or(rest.len(), |index| index + 1);
            let tag = &rest[..end];
            let name: String = tag
                .trim_start_matches('<')
                .trim_start_matches('/')
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric())
                .collect::<String>()
                .to_ascii_lowercase();
            if matches!(
                name.as_str(),
                "a" | "code" | "pre" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "script" | "style"
            ) {
                if tag.starts_with("</") {
                    skip_depth = skip_depth.saturating_sub(1);
                } else if !tag.ends_with("/>") {
                    skip_depth += 1;
                }
            }
            out.push_str(tag);
            rest = &rest[end..];
            continue;
        }

        let end = rest.find('<').unwrap_or(rest.len());
        let segment = &rest[..end];
        rest = &rest[end..];
        if skip_depth > 0 {
            out.push_str(segment);
            continue;
        }
        out.push_str(&link_text(&unescape(segment), &lowered, &mut linked));
    }

    out
}

fn link_text(text: &str, terms: &[(String, &LinkTerm)], linked: &mut [bool]) -> String {
    let lower = text.to_lowercase();
    // Lowercasing can change byte lengths for some scripts; only link when offsets line up...
    if lower.len() != text.len() {
        return escape_text(text);
    }

    let mut spans: Vec<(usize, usize, usize)> = Vec::new();
    for (index, (term, _)) in terms.iter().enumerate() {
        if linked[index] {
            continue;
        }
        let mut from = 0;
        while let Some(found) = lower[from..].find(term.as_str()) {
            let start = from + found;
            let end = start + term.len();
            let before = lower[..start].chars().next_back();
            let after = lower[end..].chars().next();
            let whole = before.is_none_or(|c| !c.is_alphanumeric()) && after.is_none_or(|c| !c.is_alphanumeric());
            let overlaps = spans.iter().any(|(s, e, _)| start < *e && end > *s);
            if whole && !overlaps {
                spans.push((start, end, index));
                linked[index] = true;
                break;
            }
            from = start + term.len().max(1);
            if from >= lower.len() {
                break;
            }
        }
    }
    if spans.is_empty() {
        return escape_text(text);
    }
    spans.sort_by_key(|(start, _, _)| *start);

    let mut out = String::new();
    let mut cursor = 0;
    for (start, end, index) in spans {
        out.push_str(&escape_text(&text[cursor..start]));
        let term = terms[index].1;
        out.push_str(&format!(
            "<a class=\"glossary-link\" href=\"{}\" title=\"Glossary: {}\">{}</a>",
            escape_attr(&term.href),
            escape_attr(&term.concept),
            escape_text(&text[start..end])
        ));
        cursor = end;
    }
    out.push_str(&escape_text(&text[cursor..]));
    out
}

fn unescape(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&nbsp;", "\u{a0}")
        .replace("&amp;", "&")
}

fn escape_text(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\u{a0}', "&nbsp;")
}

fn escape_attr(text: &str) -> String {
    escape_text(text).replace('"', "&quot;").replace('\'', "&#39;")
}

/// Links glossary terms into a lesson or page's rendered HTML for this course.
pub async fn link_course_html(course: &Course, html: String) -> laravel::Result<String> {
    let terms = link_terms(course).await?;
    Ok(autolink(&html, &terms))
}

/// Number of entries per letter, for the A–Z browser.
pub fn letters(entries: &[GlossaryEntry]) -> Vec<(String, usize)> {
    let mut counts: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for entry in entries {
        *counts.entry(letter_of(&entry.concept)).or_default() += 1;
    }
    counts.into_iter().collect()
}

pub async fn categories(activity_id: i64) -> laravel::Result<Vec<GlossaryCategory>> {
    GlossaryCategory::query()
        .filter(GlossaryCategory::activity_id.eq(activity_id))
        .order_by(GlossaryCategory::name)
        .get()
        .await
}

pub async fn entry_count(activity_id: i64) -> laravel::Result<i64> {
    db::query!("SELECT COUNT(*) FROM glossary_entries WHERE activity_id = {activity_id} AND approved")
        .scalar::<i64>()
        .await
        .map(Option::unwrap_or_default)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn term(term: &str) -> LinkTerm {
        LinkTerm {
            term: term.to_owned(),
            href: format!("/learn/c/glossaries/1?entry={term}"),
            concept: term.to_owned(),
        }
    }

    #[test]
    fn links_first_whole_word_occurrence_outside_code_and_links() {
        let html = "<p>Write a learning outcome. Every outcome matters.</p><pre><code>outcome</code></pre><p><a href=\"/x\">outcome</a></p>";
        let out = autolink(html, &[term("learning outcome"), term("outcome")]);
        assert_eq!(out.matches("glossary-link").count(), 2);
        assert!(out.contains("<code>outcome</code>"));
        assert!(out.contains("<a href=\"/x\">outcome</a>"));
        assert!(!autolink("<p>outcomes</p>", &[term("outcome")]).contains("glossary-link"));
    }

    #[test]
    fn linking_never_unescapes_markup() {
        let html = "<p>&lt;script&gt;alert(1)&lt;/script&gt; rubric &amp; more</p>";
        let out = autolink(html, &[term("script"), term("rubric")]);
        assert!(!out.contains("<script>"));
        assert!(out.contains("&lt;"));
        assert!(out.contains("&amp; more"));
        let hostile = LinkTerm {
            term: "rubric".into(),
            href: "/x\" onmouseover=\"alert(1)".into(),
            concept: "<img src=x onerror=alert(1)>".into(),
        };
        let out = autolink("<p>rubric</p>", &[hostile]);
        assert!(!out.contains("onmouseover=\"alert"));
        assert!(!out.contains("<img"));
    }

    #[test]
    fn parses_moodle_xml_and_rejects_dtds() {
        let xml = r#"<?xml version="1.0"?><GLOSSARY><INFO><NAME>G</NAME><ENTRIES>
            <ENTRY><CONCEPT>Rubric</CONCEPT><DEFINITION>&lt;p&gt;A scoring guide&lt;/p&gt;</DEFINITION>
            <ALIASES><ALIAS><NAME>Scoring guide</NAME></ALIAS></ALIASES>
            <CATEGORIES><CATEGORY><NAME>Assessment</NAME></CATEGORY></CATEGORIES></ENTRY>
            <ENTRY><CONCEPT></CONCEPT><DEFINITION>skip</DEFINITION></ENTRY>
            </ENTRIES></INFO></GLOSSARY>"#;
        let entries = parse_xml(xml).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].concept, "Rubric");
        assert_eq!(entries[0].definition, "<p>A scoring guide</p>");
        assert_eq!(entries[0].aliases, vec!["Scoring guide"]);
        assert_eq!(entries[0].categories, vec!["Assessment"]);
        assert!(parse_xml("<!DOCTYPE x [<!ENTITY a \"b\">]><GLOSSARY/>").is_err());
        assert!(parse_xml("<notglossary/>").is_err());
    }

    #[test]
    fn aliases_are_cleaned() {
        assert_eq!(clean_aliases(" a, B ,b,, c"), vec!["a", "B", "c"]);
    }
}
