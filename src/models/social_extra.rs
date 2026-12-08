use laravel::model::model;
use laravel::time::Timestamp;

/// A user's private calendar subscription. Only a hash of the URL token is stored, so rotating it
/// invalidates every copy of the old link.
#[model]
pub struct CalendarFeed {
    pub id: i64,
    pub user_id: i64,
    #[serde(skip)]
    pub token_hash: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct DiscussionSubscription {
    pub id: i64,
    pub discussion_thread_id: i64,
    pub user_id: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct DiscussionRead {
    pub id: i64,
    pub discussion_thread_id: i64,
    pub user_id: i64,
    pub last_read_at: Timestamp,
}

#[model]
pub struct LiveSessionAttendance {
    pub id: i64,
    pub live_session_id: i64,
    pub user_id: i64,
    pub joined_at: Option<Timestamp>,
    #[default]
    pub attended: bool,
    pub marked_by_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
