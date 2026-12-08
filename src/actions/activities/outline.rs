//! Building, ordering and gating the unified course outline.

use std::collections::HashMap;

use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde::Serialize;
use serde_json::json;

use super::availability::{self, Availability, Context, Restriction};
use super::completion::{self, Rule, State};
use super::{REGISTRY, Summary, kind};
use crate::actions::events::{self, NewEvent};
use crate::actions::groups;
use crate::models::{Course, CourseModule, CoursePolicy, CourseSection, Enrollment, User};

/// Every module of a course in outline order.
pub async fn modules(course_id: i64) -> laravel::Result<Vec<CourseModule>> {
    reconcile(course_id).await?;

    let section_order = CourseSection::query()
        .filter(CourseSection::course_id.eq(course_id))
        .order_by(CourseSection::position)
        .order_by(CourseSection::id)
        .pluck(CourseSection::id)
        .await?;
    let mut modules = CourseModule::query()
        .filter(CourseModule::course_id.eq(course_id))
        .get()
        .await?;
    modules.sort_by_key(|module| {
        (
            section_order.iter().position(|id| *id == module.section_id),
            module.position,
            module.id,
        )
    });

    Ok(modules)
}

/// Brings `course_modules` in line with the records each kind owns: adds modules for new records,
/// drops modules whose record is gone, and keeps pinned records (lessons, section-bound
/// assessments) in the section their own row names.
pub async fn reconcile(course_id: i64) -> laravel::Result<()> {
    let sections = CourseSection::query()
        .filter(CourseSection::course_id.eq(course_id))
        .order_by(CourseSection::position)
        .order_by(CourseSection::id)
        .pluck(CourseSection::id)
        .await?;
    let Some(last_section) = sections.last().copied() else {
        return Ok(());
    };

    let existing = CourseModule::query()
        .filter(CourseModule::course_id.eq(course_id))
        .get()
        .await?;

    for kind in REGISTRY {
        let Some(sources) = kind.sources(course_id).await? else {
            continue;
        };
        let modules: Vec<&CourseModule> = existing.iter().filter(|module| module.kind == kind.key).collect();

        for module in &modules {
            let Some(ref_id) = module.ref_id else { continue };
            match sources.iter().find(|source| source.ref_id == ref_id) {
                None => {
                    CourseModule::query()
                        .filter(CourseModule::id.eq(module.id))
                        .delete()
                        .await?;
                }
                Some(source) if source.pinned && source.section_id.is_some_and(|id| id != module.section_id) => {
                    let section_id = source.section_id.unwrap_or(module.section_id);
                    let position = next_position(section_id).await?;
                    update!(CourseModule::query().filter(CourseModule::id.eq(module.id)) {
                        section_id,
                        position,
                    })
                    .await?;
                }
                Some(_) => {}
            }
        }

        for source in sources {
            if modules.iter().any(|module| module.ref_id == Some(source.ref_id)) {
                continue;
            }
            let section_id = source
                .section_id
                .filter(|id| sections.contains(id))
                .unwrap_or(last_section);
            let position = match kind.key {
                "lesson" => lesson_position(source.ref_id).await?,
                _ => next_position(section_id).await?,
            };
            let completion = serde_json::to_value(kind.default_completion()).map_err(laravel::Error::from)?;
            let (kind_key, ref_id) = (kind.key, source.ref_id);
            db::query!(
                "INSERT INTO course_modules (course_id, section_id, kind, ref_id, position, completion, created_at, updated_at)
                 VALUES ({course_id}, {section_id}, {kind_key}, {ref_id}, {position}, {completion}, now(), now())
                 ON CONFLICT (course_id, kind, ref_id) DO NOTHING"
            )
            .statement()
            .await?;
        }
    }

    Ok(())
}

/// New lessons slot in after the module of the lesson before them, so the outline keeps the
/// order teachers set in the lesson editor.
async fn lesson_position(lesson_id: i64) -> laravel::Result<i32> {
    let row = db::query!(
        "SELECT COALESCE(MAX(m.position) + 1, 0) AS position
         FROM lessons l
         JOIN lessons prior ON prior.section_id = l.section_id AND (prior.position, prior.id) < (l.position, l.id)
         JOIN course_modules m ON m.kind = 'lesson' AND m.ref_id = prior.id AND m.section_id = l.section_id
         WHERE l.id = {lesson_id}"
    )
    .scalar::<i32>()
    .await?
    .unwrap_or(0);

    let section_id = db::query!("SELECT section_id FROM lessons WHERE id = {lesson_id}")
        .scalar::<i64>()
        .await?
        .unwrap_or_default();
    db::query!(
        "UPDATE course_modules SET position = position + 1
         WHERE section_id = {section_id} AND position >= {row}"
    )
    .update()
    .await?;

    Ok(row)
}

pub async fn next_position(section_id: i64) -> laravel::Result<i32> {
    let max: Option<i32> = CourseModule::query()
        .filter(CourseModule::section_id.eq(section_id))
        .max(CourseModule::position)
        .await?;

    Ok(max.map_or(0, |position| position + 1))
}

/// Adds a module for a record the outline owns (pages, links, forums) at the end of a section.
pub async fn add(
    actor: &User,
    course: &Course,
    section: &CourseSection,
    kind_key: &str,
    ref_id: Option<i64>,
    name: Option<String>,
) -> laravel::Result<CourseModule> {
    let kind = kind(kind_key).or_abort(404)?;
    let position = next_position(section.id).await?;
    let completion = serde_json::to_value(kind.default_completion()).map_err(laravel::Error::from)?;

    let module = create!(CourseModule {
        course_id: course.id,
        section_id: section.id,
        kind: kind.key,
        ref_id,
        name,
        position,
        completion,
    })
    .await?;

    module_created(actor, course, &module).await?;

    Ok(module)
}

pub async fn module_created(actor: &User, course: &Course, module: &CourseModule) -> laravel::Result<()> {
    let title = title_of(course, module).await?;
    events::record(NewEvent {
        kind: "course_module.created",
        organization_id: course.organization_id,
        user_id: Some(actor.id),
        course_id: Some(course.id),
        payload: json!({
            "course": { "id": course.id, "title": course.title, "slug": course.slug },
            "activity": { "id": module.id, "kind": module.kind, "ref_id": module.ref_id, "title": title, "section_id": module.section_id },
        }),
        idempotency_key: Some(format!("course_module.created:{}", module.id)),
    })
    .await
}

pub async fn title_of(course: &Course, module: &CourseModule) -> laravel::Result<String> {
    if let Some(name) = &module.name {
        return Ok(name.clone());
    }
    let Some(kind) = kind(&module.kind) else {
        return Ok(module.kind.clone());
    };
    let summaries = kind.summaries(course.id, module.ref_id.into_iter().collect()).await?;

    Ok(module
        .ref_id
        .and_then(|id| summaries.get(&id))
        .map_or_else(|| kind.label.to_owned(), |summary| summary.title.clone()))
}

/// Titles and details for every module, looked up kind by kind.
pub async fn summaries(course_id: i64, modules: &[CourseModule]) -> laravel::Result<HashMap<i64, Summary>> {
    let mut by_kind: HashMap<&str, Vec<i64>> = HashMap::new();
    for module in modules {
        if let Some(ref_id) = module.ref_id {
            by_kind.entry(module.kind.as_str()).or_default().push(ref_id);
        }
    }
    let mut by_ref: HashMap<(&str, i64), Summary> = HashMap::new();
    for (key, ids) in by_kind {
        let Some(kind) = kind(key) else { continue };
        for (id, summary) in kind.summaries(course_id, ids).await? {
            by_ref.insert((kind.key, id), summary);
        }
    }

    Ok(modules
        .iter()
        .map(|module| {
            let found = module
                .ref_id
                .and_then(|id| by_ref.get(&(module.kind.as_str(), id)))
                .cloned();
            let label = kind(&module.kind).map_or("Activity", |kind| kind.label);
            let mut summary = found.unwrap_or_else(|| Summary {
                title: label.to_owned(),
                ..Summary::default()
            });
            if let Some(name) = &module.name {
                summary.title = name.clone();
            }
            (module.id, summary)
        })
        .collect())
}

#[derive(Clone, Debug, Serialize)]
pub struct LearnerActivity {
    pub id: i64,
    pub kind: String,
    pub icon: &'static str,
    pub kind_label: &'static str,
    pub ref_id: Option<i64>,
    pub title: String,
    pub detail: Option<String>,
    pub url: String,
    pub indent: i32,
    pub tracked: bool,
    pub manual: bool,
    pub completed: bool,
    pub completion_hint: Option<String>,
    pub expected_at: Option<Timestamp>,
    pub overdue: bool,
    pub available: bool,
    pub reason: Option<String>,
    /// Kept for lesson rows so older clients and fixtures keep working.
    pub preview: bool,
    pub has_video: bool,
    pub duration_minutes: i32,
}

#[derive(Clone, Debug, Serialize)]
pub struct LearnerSection {
    pub id: i64,
    pub title: String,
    pub summary: Option<String>,
    pub starts_at: Option<Timestamp>,
    pub ends_at: Option<Timestamp>,
    pub available: bool,
    pub reason: Option<String>,
    pub tracked: usize,
    pub completed: usize,
    pub activities: Vec<LearnerActivity>,
}

/// Who is looking at the outline: a learner (restrictions apply), course staff (everything open,
/// restrictions described), or a guest browsing the catalogue.
#[derive(Clone, Copy, Debug)]
pub enum Viewer<'a> {
    Learner(&'a User),
    Staff,
    Guest,
}

/// A learner-facing outline: visible sections and activities in order, each with its completion
/// state and whether it is open to this learner.
pub async fn for_viewer(course: &Course, viewer: Viewer<'_>) -> laravel::Result<Vec<LearnerSection>> {
    let modules = modules(course.id).await?;
    let sections = CourseSection::query()
        .filter(CourseSection::course_id.eq(course.id) & CourseSection::visible.eq(true))
        .order_by(CourseSection::position)
        .order_by(CourseSection::id)
        .get()
        .await?;
    let summaries = summaries(course.id, &modules).await?;
    let lessons = lesson_details(course.id).await?;

    let states: HashMap<i64, State> = match viewer {
        Viewer::Learner(user) => completion::sync(user, course).await?,
        _ => HashMap::new(),
    };
    let snapshot = match viewer {
        Viewer::Learner(user) => Some(Snapshot::load(course, user, &modules, &summaries, &states).await?),
        _ => None,
    };
    let week_dates = section_dates(course, &sections);

    let mut outline = Vec::new();
    for (index, section) in sections.iter().enumerate() {
        let section_rule = Restriction::parse(section.restrictions.as_ref());
        let section_access = match &snapshot {
            Some(snapshot) => availability::check_section(section_rule.as_ref(), &snapshot.context()),
            None => Availability::open(),
        };
        if !section_access.visible {
            continue;
        }

        let mut activities = Vec::new();
        for module in modules.iter().filter(|module| module.section_id == section.id) {
            let summary = summaries.get(&module.id).cloned().unwrap_or_default();
            if !module.visible || summary.hidden {
                continue;
            }
            let Some(kind) = kind(&module.kind) else { continue };
            let access = match &snapshot {
                Some(snapshot) => availability::check(module, section_rule.as_ref(), &snapshot.context()),
                None => Availability::open(),
            };
            if !access.visible {
                continue;
            }

            let rule = Rule::of(module);
            let state = states.get(&module.id).cloned().unwrap_or_default();
            let lesson = (module.kind == "lesson")
                .then(|| module.ref_id.and_then(|id| lessons.get(&id)))
                .flatten();
            let now = laravel::now().timestamp();
            activities.push(LearnerActivity {
                id: module.id,
                kind: module.kind.clone(),
                icon: kind.icon,
                kind_label: kind.label,
                ref_id: module.ref_id,
                title: summary.title,
                detail: summary.detail,
                url: kind.learner_url(course, module.ref_id),
                indent: module.indent,
                tracked: rule.is_tracked(),
                manual: rule.mode == completion::Mode::Manual,
                completed: state.complete,
                completion_hint: rule.describe(),
                expected_at: module.completion_expected_at,
                overdue: module
                    .completion_expected_at
                    .is_some_and(|at| at < now && rule.is_tracked() && !state.complete),
                available: access.available,
                reason: access.reason,
                preview: lesson.is_some_and(|lesson| lesson.preview),
                has_video: lesson.is_some_and(|lesson| lesson.has_video),
                duration_minutes: lesson.map_or(0, |lesson| lesson.duration_minutes),
            });
        }

        let (starts_at, ends_at) = week_dates.get(index).copied().unwrap_or((None, None));
        outline.push(LearnerSection {
            id: section.id,
            title: section.title.clone(),
            summary: section.summary.clone(),
            starts_at,
            ends_at,
            available: section_access.available,
            reason: section_access.reason,
            tracked: activities.iter().filter(|activity| activity.tracked).count(),
            completed: activities
                .iter()
                .filter(|activity| activity.tracked && activity.completed)
                .count(),
            activities,
        });
    }

    Ok(outline)
}

/// Weekly courses date each section a week at a time from the course start.
fn section_dates(course: &Course, sections: &[CourseSection]) -> Vec<(Option<Timestamp>, Option<Timestamp>)> {
    let Some(start) = course.starts_at.filter(|_| course.format == "weekly") else {
        return Vec::new();
    };

    (0..sections.len())
        .map(|week| {
            let from = start.checked_add((7 * 24 * week as i64).hours()).ok();
            let to = from.and_then(|from| from.checked_add((7 * 24).hours()).ok());
            (from, to)
        })
        .collect()
}

struct LessonDetail {
    preview: bool,
    has_video: bool,
    duration_minutes: i32,
}

async fn lesson_details(course_id: i64) -> laravel::Result<HashMap<i64, LessonDetail>> {
    let rows = db::query!(
        "SELECT l.id, l.preview, l.duration_minutes, l.video_url IS NOT NULL OR l.video_asset_key IS NOT NULL AS has_video
         FROM lessons l JOIN course_sections s ON s.id = l.section_id
         WHERE s.course_id = {course_id} AND l.visible"
    )
    .select()
    .await?;

    rows.into_iter()
        .map(|row| {
            Ok((
                row.try_get("id")?,
                LessonDetail {
                    preview: row.try_get("preview")?,
                    has_video: row.try_get("has_video")?,
                    duration_minutes: row.try_get("duration_minutes")?,
                },
            ))
        })
        .collect()
}

/// Everything a restriction check needs about one learner, loaded once per request.
pub struct Snapshot<'a> {
    user: &'a User,
    states: HashMap<i64, State>,
    titles: HashMap<i64, String>,
    group_ids: Vec<i64>,
    groupings: HashMap<i64, Vec<i64>>,
    group_names: HashMap<i64, String>,
    grouping_names: HashMap<i64, String>,
}

impl<'a> Snapshot<'a> {
    pub async fn load(
        course: &Course,
        user: &'a User,
        modules: &[CourseModule],
        summaries: &HashMap<i64, Summary>,
        states: &HashMap<i64, State>,
    ) -> laravel::Result<Self> {
        let directory = groups::Directory::load(course.id).await?;

        Ok(Self {
            user,
            states: states.clone(),
            titles: modules
                .iter()
                .map(|module| {
                    let title = summaries
                        .get(&module.id)
                        .map_or_else(|| module.kind.clone(), |summary| summary.title.clone());
                    (module.id, title)
                })
                .collect(),
            group_ids: directory.groups_of(user.id),
            groupings: directory.grouping_members(),
            group_names: directory.group_names(),
            grouping_names: directory.grouping_names(),
        })
    }

    pub fn context(&self) -> Context<'_> {
        Context {
            profile: self.user.into(),
            now: laravel::now().timestamp(),
            states: &self.states,
            titles: &self.titles,
            group_ids: &self.group_ids,
            groupings: &self.groupings,
            group_names: &self.group_names,
            grouping_names: &self.grouping_names,
        }
    }
}

/// The verdict for one activity a learner is trying to open.
pub struct Gate {
    pub module: Option<CourseModule>,
    pub access: Availability,
}

/// Server-side restrict-access check for a learner opening an activity. Course staff are never
/// restricted. Learners get 404 when the activity is hidden from them and 403 with the reason when
/// it is shown but locked.
pub async fn authorize(user: &User, course: &Course, kind_key: &str, ref_id: Option<i64>) -> laravel::Result<Gate> {
    let gate = check(user, course, kind_key, ref_id).await?;
    if !gate.access.available {
        if !gate.access.visible {
            laravel::abort!(404);
        }
        return Err(laravel::abort_with(
            403,
            gate.access
                .reason
                .clone()
                .unwrap_or_else(|| "Not available yet.".to_owned()),
        ));
    }

    Ok(gate)
}

pub async fn check(user: &User, course: &Course, kind_key: &str, ref_id: Option<i64>) -> laravel::Result<Gate> {
    let modules = modules(course.id).await?;
    let module = modules
        .iter()
        .find(|module| module.kind == kind_key && (ref_id.is_none() || module.ref_id == ref_id))
        .cloned();
    let Some(module) = module else {
        return Ok(Gate {
            module: None,
            access: Availability::open(),
        });
    };

    if user.can(CoursePolicy::manage, course).await? {
        return Ok(Gate {
            module: Some(module),
            access: Availability::open(),
        });
    }

    let section = CourseSection::find(module.section_id).await?;
    if !module.visible || section.as_ref().is_some_and(|section| !section.visible) {
        return Ok(Gate {
            module: Some(module),
            access: Availability {
                available: false,
                visible: false,
                reason: None,
            },
        });
    }

    let summaries = summaries(course.id, &modules).await?;
    let all = completion::states(course.id, &modules, &[user.id]).await?;
    let states: HashMap<i64, State> = all
        .into_iter()
        .map(|((module_id, _), state)| (module_id, state))
        .collect();
    let snapshot = Snapshot::load(course, user, &modules, &summaries, &states).await?;
    let section_rule = section.and_then(|section| Restriction::parse(section.restrictions.as_ref()));
    let access = availability::check(&module, section_rule.as_ref(), &snapshot.context());

    Ok(Gate {
        module: Some(module),
        access,
    })
}

/// Records a learner's visit to an activity once they are allowed in.
pub async fn visited(user: &User, course: &Course, gate: &Gate) -> laravel::Result<()> {
    let Some(module) = &gate.module else {
        return Ok(());
    };
    if !Enrollment::has_access(user.id, course.id).await? {
        return Ok(());
    }

    completion::record_view(user, course, module).await
}

/// Saves a full outline order: every section's modules in order, moving modules across sections.
pub async fn apply_order(course: &Course, placements: Vec<(i64, Vec<i64>)>) -> laravel::Result<()> {
    let modules = modules(course.id).await?;

    db::transaction(async |_| {
        for (section_id, module_ids) in &placements {
            for (position, module_id) in module_ids.iter().enumerate() {
                let Some(module) = modules.iter().find(|module| module.id == *module_id) else {
                    continue;
                };
                let position = position as i32;
                let section_id = *section_id;
                update!(CourseModule::query().filter(CourseModule::id.eq(module.id)) {
                    section_id,
                    position,
                })
                .await?;
                if module.section_id != section_id
                    && let (Some(kind), Some(ref_id)) = (kind(&module.kind), module.ref_id)
                {
                    kind.relocate(ref_id, section_id).await?;
                }
            }
        }

        Ok(())
    })
    .await?;

    sync_lesson_positions(course.id).await
}

/// Lessons keep a `position` of their own for older views; mirror the module order onto it.
async fn sync_lesson_positions(course_id: i64) -> laravel::Result<()> {
    db::query!(
        "UPDATE lessons l SET position = m.position
         FROM course_modules m
         WHERE m.course_id = {course_id} AND m.kind = 'lesson' AND m.ref_id = l.id AND l.position <> m.position"
    )
    .update()
    .await?;

    Ok(())
}

/// Removes a module and, for records only the outline owns, the record itself.
pub async fn remove(module: CourseModule) -> laravel::Result<()> {
    let (kind_key, ref_id) = (module.kind.clone(), module.ref_id);
    module.delete().await?;
    if let (Some(kind), Some(ref_id)) = (kind(&kind_key), ref_id) {
        kind.remove(ref_id).await?;
    }

    Ok(())
}
