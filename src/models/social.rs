use laravel::model::{BelongsTo, HasMany, model};
use laravel::time::Timestamp;

use crate::models::User;

#[model]
pub struct Cohort {
    pub id: i64,
    pub organization_id: Option<i64>,
    pub course_id: i64,
    pub name: String,
    pub starts_at: Option<Timestamp>,
    pub ends_at: Option<Timestamp>,
    pub capacity: Option<i32>,
    #[default]
    pub status: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct CohortMembership {
    pub id: i64,
    pub cohort_id: i64,
    pub user_id: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

#[model]
pub struct DiscussionThread {
    pub id: i64,
    pub course_id: i64,
    pub lesson_id: Option<i64>,
    pub cohort_id: Option<i64>,
    pub author_id: i64,
    pub title: String,
    #[default]
    pub pinned: bool,
    #[default]
    pub locked: bool,
    pub last_post_at: Option<Timestamp>,
    pub group_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to(foreign_key = "author_id")]
    pub author: BelongsTo<User>,
    #[has_many]
    pub posts: HasMany<DiscussionPost>,
}

#[model]
pub struct DiscussionPost {
    pub id: i64,
    pub discussion_thread_id: i64,
    pub author_id: i64,
    pub parent_id: Option<i64>,
    pub body: String,
    #[default]
    pub status: String,
    #[default]
    pub is_answer: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to(foreign_key = "author_id")]
    pub author: BelongsTo<User>,
}

#[model]
pub struct LiveSession {
    pub id: i64,
    pub course_id: i64,
    pub cohort_id: Option<i64>,
    pub instructor_id: Option<i64>,
    pub title: String,
    pub provider_url: String,
    pub starts_at: Timestamp,
    #[default]
    pub duration_minutes: i32,
    pub recording_url: Option<String>,
    #[default]
    pub status: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
