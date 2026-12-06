use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct ApiRequestLog {
    pub id: i64,
    pub organization_id: i64,
    pub api_key_id: Option<i64>,
    pub method: String,
    pub path: String,
    pub status: i32,
    pub duration_ms: i32,
    pub request_id: Option<String>,
    #[default]
    pub idempotent_replay: bool,
    #[default]
    pub created_at: Timestamp,
}

#[model]
pub struct ApiIdempotencyKey {
    pub id: i64,
    pub api_key_id: i64,
    pub key: String,
    pub method: String,
    pub path: String,
    pub request_hash: String,
    pub status: Option<i32>,
    pub response_body: Option<String>,
    pub expires_at: Timestamp,
    #[default]
    pub created_at: Timestamp,
}

#[model]
pub struct NotificationPreference {
    pub id: i64,
    pub user_id: i64,
    pub category: String,
    #[default]
    pub email: bool,
    #[default]
    pub in_app: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
