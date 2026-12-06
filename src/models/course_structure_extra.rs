use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use crate::models::{Course, CourseSection, User};

/// One activity in a course outline: its place in a section and how it completes and unlocks.
/// `kind` names a registered activity type and `ref_id` the record that type owns.
#[model]
pub struct CourseModule {
    pub id: i64,
    pub course_id: i64,
    pub section_id: i64,
    pub kind: String,
    pub ref_id: Option<i64>,
    pub name: Option<String>,
    #[default]
    pub position: i32,
    #[default]
    pub visible: bool,
    #[default]
    pub indent: i32,
    pub available_from: Option<Timestamp>,
    pub available_until: Option<Timestamp>,
    #[default]
    pub completion: serde_json::Value,
    pub completion_expected_at: Option<Timestamp>,
    pub restrictions: Option<serde_json::Value>,
    pub group_mode: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub course: BelongsTo<Course>,
    #[belongs_to(foreign_key = "section_id")]
    pub section: BelongsTo<CourseSection>,
}

#[model]
pub struct CourseModuleCompletion {
    pub id: i64,
    pub course_module_id: i64,
    pub user_id: i64,
    #[default]
    pub state: String,
    pub viewed_at: Option<Timestamp>,
    pub manual_completed_at: Option<Timestamp>,
    pub completed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct PageActivity {
    pub id: i64,
    pub course_id: i64,
    pub title: String,
    pub intro: Option<String>,
    pub body: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct UrlActivity {
    pub id: i64,
    pub course_id: i64,
    pub title: String,
    pub intro: Option<String>,
    pub url: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct CourseGroup {
    pub id: i64,
    pub course_id: i64,
    pub name: String,
    pub description: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct CourseGroupMember {
    pub id: i64,
    pub course_group_id: i64,
    pub user_id: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

#[model]
pub struct CourseGrouping {
    pub id: i64,
    pub course_id: i64,
    pub name: String,
    pub description: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct CourseGroupingGroup {
    pub id: i64,
    pub course_grouping_id: i64,
    pub course_group_id: i64,
}

/// A manual course-completion criterion met for a learner: `self` when they mark the course
/// complete themselves, `teacher` when course staff do.
#[model]
pub struct CourseCompletionMark {
    pub id: i64,
    pub course_id: i64,
    pub user_id: i64,
    pub kind: String,
    pub marked_by_id: Option<i64>,
    #[default]
    pub created_at: Timestamp,
}
