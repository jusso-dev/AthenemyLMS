//! The unified course outline. Every activity a learner meets — lessons, assessments, SCORM
//! packages, live sessions, forums, links, pages, and kinds added by later batches — is a
//! `course_modules` row that points at the record its kind owns.
//!
//! A kind registers by implementing [`Activity`] on a unit struct and appending
//! `Kind::of::<MyActivity>()` to [`REGISTRY`].

pub mod availability;
pub mod builtin;
pub mod completion;
pub mod criteria;
pub mod outline;

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;

use serde::Serialize;

use crate::models::Course;

/// Every activity kind the outline knows, in the order the activity chooser lists them.
pub const REGISTRY: &[Kind] = &[
    Kind::of::<builtin::LessonActivity>(),
    Kind::of::<builtin::PageActivityKind>(),
    Kind::of::<builtin::UrlActivityKind>(),
    Kind::of::<builtin::AssessmentActivity>(),
    Kind::of::<builtin::ScormActivity>(),
    Kind::of::<builtin::LiveSessionActivity>(),
    Kind::of::<builtin::ForumActivity>(),
    Kind::of::<crate::actions::lti_activity::LtiActivity>(),
    Kind::of::<crate::actions::collaboration::WorkshopActivity>(),
    Kind::of::<crate::actions::collaboration::GlossaryActivity>(),
    Kind::of::<crate::actions::collaboration::WikiActivity>(),
    Kind::of::<crate::actions::collaboration::ChoiceActivity>(),
    Kind::of::<crate::actions::collaboration::FeedbackActivity>(),
    Kind::of::<crate::actions::collaboration::DatabaseActivity>(),
    Kind::of::<crate::actions::collaboration::H5pActivity>(),
];

pub fn kind(key: &str) -> Option<&'static Kind> {
    REGISTRY.iter().find(|kind| kind.key == key)
}

/// Progress signals an activity kind can report, which decide the completion rules teachers may pick.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Signal {
    /// The learner opened the activity.
    View,
    /// The activity has its own notion of "done" (a SCORM package reporting completed).
    Native,
    /// The learner received a grade.
    Grade,
    /// The learner reached the pass mark.
    Pass,
    /// The learner posted in the course discussions.
    Posts,
    /// The learner attended a live session.
    Attendance,
    /// The learner contributed enough entries (glossary terms, database records, wiki edits).
    Entries,
}

/// How teachers add an activity of this kind from the chooser.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Creation {
    /// A title (and kind-specific fields) posted to the outline creates it in place.
    Inline,
    /// The kind has its own authoring screen; the chooser links to it.
    Screen,
}

/// What the outline shows for one activity record.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Summary {
    pub title: String,
    pub detail: Option<String>,
    /// Hidden by the activity's own settings (an invisible lesson, a cancelled session).
    pub hidden: bool,
}

/// What a learner has done in one activity. Kinds fill in the signals they support.
#[derive(Clone, Debug, Default)]
pub struct Evidence {
    pub user_id: i64,
    pub ref_id: Option<i64>,
    pub viewed: bool,
    pub native_complete: bool,
    pub manual_complete: bool,
    /// Best grade as a percentage.
    pub grade: Option<f64>,
    pub passed: Option<bool>,
    pub posts: i64,
    pub attended: bool,
    pub entries: i64,
}

/// A record the kind owns in a course, so the outline can add and prune modules on its own.
pub struct Source {
    pub ref_id: i64,
    /// The section the record itself says it belongs to; `pinned` sources always follow it.
    pub section_id: Option<i64>,
    pub pinned: bool,
}

pub type Boxed<T> = Pin<Box<dyn Future<Output = laravel::Result<T>> + Send>>;
type EvidenceFn = fn(i64, Vec<i64>, Vec<i64>) -> Boxed<Vec<Evidence>>;
type SummariesFn = fn(i64, Vec<i64>) -> Boxed<HashMap<i64, Summary>>;

/// An activity kind. Implement it on a unit struct, then register `Kind::of::<YourKind>()`.
pub trait Activity: 'static {
    /// Stored in `course_modules.kind`; never rename once data exists.
    const KEY: &'static str;
    const LABEL: &'static str;
    /// One sentence for the activity chooser.
    const DESCRIPTION: &'static str;
    /// A lucide icon name, e.g. `"file-text"`.
    const ICON: &'static str;
    const SIGNALS: &'static [Signal];
    const CREATION: Creation;

    /// Titles for the given records of this kind in a course.
    fn summaries(
        course_id: i64,
        ref_ids: Vec<i64>,
    ) -> impl Future<Output = laravel::Result<HashMap<i64, Summary>>> + Send;

    /// Where a learner opens the activity.
    fn learner_url(course: &Course, ref_id: Option<i64>) -> String;

    /// Where course staff edit the activity's content, if it has its own editor.
    fn teacher_url(_course: &Course, _ref_id: Option<i64>) -> Option<String> {
        None
    }

    /// The learners' progress in these records (only the signals the kind supports).
    fn evidence(
        _course_id: i64,
        _user_ids: Vec<i64>,
        _ref_ids: Vec<i64>,
    ) -> impl Future<Output = laravel::Result<Vec<Evidence>>> + Send {
        async { Ok(Vec::new()) }
    }

    /// The records of this kind in a course, when the kind's own tables are the source of truth.
    /// Returning `None` means modules are only created and removed through the outline.
    fn sources(_course_id: i64) -> impl Future<Output = laravel::Result<Option<Vec<Source>>>> + Send {
        async { Ok(None) }
    }

    /// Called when a teacher moves the activity to another section in the outline.
    fn relocate(_ref_id: i64, _section_id: i64) -> impl Future<Output = laravel::Result<()>> + Send {
        async { Ok(()) }
    }

    /// Called after its module is deleted from the outline, to remove a record only the outline owns.
    fn remove(_ref_id: i64) -> impl Future<Output = laravel::Result<()>> + Send {
        async { Ok(()) }
    }

    /// The completion rule a new module of this kind starts with.
    fn default_completion() -> completion::Rule {
        completion::Rule::manual()
    }
}

/// A registered activity kind: the trait's constants and boxed entry points.
pub struct Kind {
    pub key: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub icon: &'static str,
    pub signals: &'static [Signal],
    pub creation: Creation,
    summaries: SummariesFn,
    evidence: EvidenceFn,
    sources: fn(i64) -> Boxed<Option<Vec<Source>>>,
    relocate: fn(i64, i64) -> Boxed<()>,
    remove: fn(i64) -> Boxed<()>,
    default_completion: fn() -> completion::Rule,
    learner_url: fn(&Course, Option<i64>) -> String,
    teacher_url: fn(&Course, Option<i64>) -> Option<String>,
}

impl Kind {
    pub const fn of<A: Activity>() -> Self {
        Self {
            key: A::KEY,
            label: A::LABEL,
            description: A::DESCRIPTION,
            icon: A::ICON,
            signals: A::SIGNALS,
            creation: A::CREATION,
            summaries: summaries_of::<A>,
            evidence: evidence_of::<A>,
            sources: sources_of::<A>,
            relocate: relocate_of::<A>,
            remove: remove_of::<A>,
            default_completion: A::default_completion,
            learner_url: A::learner_url,
            teacher_url: A::teacher_url,
        }
    }

    /// Skipped when there's nothing to describe, so kinds never see an empty `IN ()` list.
    pub async fn summaries(&self, course_id: i64, ref_ids: Vec<i64>) -> laravel::Result<HashMap<i64, Summary>> {
        if ref_ids.is_empty() {
            return Ok(HashMap::new());
        }
        (self.summaries)(course_id, ref_ids).await
    }

    /// `ref_ids` is empty only for kinds whose modules carry no record (like the forum).
    pub async fn evidence(
        &self,
        course_id: i64,
        user_ids: Vec<i64>,
        ref_ids: Vec<i64>,
    ) -> laravel::Result<Vec<Evidence>> {
        if user_ids.is_empty() {
            return Ok(Vec::new());
        }
        (self.evidence)(course_id, user_ids, ref_ids).await
    }

    pub async fn sources(&self, course_id: i64) -> laravel::Result<Option<Vec<Source>>> {
        (self.sources)(course_id).await
    }

    pub async fn relocate(&self, ref_id: i64, section_id: i64) -> laravel::Result<()> {
        (self.relocate)(ref_id, section_id).await
    }

    pub async fn remove(&self, ref_id: i64) -> laravel::Result<()> {
        (self.remove)(ref_id).await
    }

    pub fn learner_url(&self, course: &Course, ref_id: Option<i64>) -> String {
        (self.learner_url)(course, ref_id)
    }

    pub fn teacher_url(&self, course: &Course, ref_id: Option<i64>) -> Option<String> {
        (self.teacher_url)(course, ref_id)
    }

    pub fn default_completion(&self) -> completion::Rule {
        (self.default_completion)()
    }

    pub fn supports(&self, signal: Signal) -> bool {
        self.signals.contains(&signal)
    }
}

fn summaries_of<A: Activity>(course_id: i64, ref_ids: Vec<i64>) -> Boxed<HashMap<i64, Summary>> {
    Box::pin(A::summaries(course_id, ref_ids))
}

fn evidence_of<A: Activity>(course_id: i64, user_ids: Vec<i64>, ref_ids: Vec<i64>) -> Boxed<Vec<Evidence>> {
    Box::pin(A::evidence(course_id, user_ids, ref_ids))
}

fn sources_of<A: Activity>(course_id: i64) -> Boxed<Option<Vec<Source>>> {
    Box::pin(A::sources(course_id))
}

fn relocate_of<A: Activity>(ref_id: i64, section_id: i64) -> Boxed<()> {
    Box::pin(A::relocate(ref_id, section_id))
}

fn remove_of<A: Activity>(ref_id: i64) -> Boxed<()> {
    Box::pin(A::remove(ref_id))
}

/// The chooser's view of every registered kind.
#[derive(Serialize)]
pub struct ChooserEntry {
    pub kind: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub icon: &'static str,
    pub signals: &'static [Signal],
    pub creation: Creation,
    pub create_url: Option<String>,
}

pub fn chooser(course: &Course) -> Vec<ChooserEntry> {
    REGISTRY
        .iter()
        .map(|kind| ChooserEntry {
            kind: kind.key,
            label: kind.label,
            description: kind.description,
            icon: kind.icon,
            signals: kind.signals,
            creation: kind.creation,
            create_url: match kind.creation {
                Creation::Screen => kind.teacher_url(course, None),
                Creation::Inline => None,
            },
        })
        .collect()
}
