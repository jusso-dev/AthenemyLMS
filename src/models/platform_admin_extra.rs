use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use crate::models::User;

#[model]
pub struct Conversation {
    pub id: i64,
    #[default]
    pub kind: String,
    pub title: Option<String>,
    pub created_by_id: Option<i64>,
    pub last_message_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Conversation {
    pub fn is_group(&self) -> bool {
        self.kind == "group"
    }
}

#[model]
pub struct ConversationParticipant {
    pub id: i64,
    pub conversation_id: i64,
    pub user_id: i64,
    pub last_read_at: Option<Timestamp>,
    pub digested_at: Option<Timestamp>,
    pub left_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

#[model]
pub struct Message {
    pub id: i64,
    pub conversation_id: i64,
    pub user_id: i64,
    pub body: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

#[model]
pub struct UserBlock {
    pub id: i64,
    pub blocker_id: i64,
    pub blocked_id: i64,
    #[default]
    pub created_at: Timestamp,
}

#[model]
pub struct MessageReport {
    pub id: i64,
    pub conversation_id: i64,
    pub reporter_id: i64,
    pub reported_user_id: Option<i64>,
    pub reason: String,
    #[default]
    pub status: String,
    pub resolved_by_id: Option<i64>,
    pub resolved_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to(foreign_key = "reporter_id")]
    pub reporter: BelongsTo<User>,
    #[belongs_to(foreign_key = "reported_user_id")]
    pub reported_user: BelongsTo<Option<User>>,
}

#[model]
pub struct LtiPlatformKey {
    pub id: i64,
    pub kid: String,
    #[serde(skip)]
    pub private_key: laravel::crypt::Encrypted<String>,
    pub public_jwk: serde_json::Value,
    #[default]
    pub active: bool,
    pub retired_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct LtiTool {
    pub id: i64,
    pub organization_id: Option<i64>,
    pub name: String,
    pub client_id: String,
    pub issuer: String,
    pub jwks_url: String,
    pub login_url: String,
    pub launch_url: String,
    pub deep_link_url: Option<String>,
    pub deployment_id: String,
    #[default]
    pub services: serde_json::Value,
    pub created_by_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl LtiTool {
    pub fn offers(&self, service: &str) -> bool {
        self.services
            .as_array()
            .is_some_and(|services| services.iter().any(|offered| offered == service))
    }
}

#[model]
pub struct LtiLink {
    pub id: i64,
    pub lti_tool_id: i64,
    pub course_id: i64,
    pub section_id: Option<i64>,
    #[default]
    pub position: i32,
    pub title: String,
    pub description: Option<String>,
    pub url: Option<String>,
    #[default]
    pub custom: serde_json::Value,
    pub resource_link_id: String,
    pub created_by_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub lti_tool: BelongsTo<LtiTool>,
}

#[model]
pub struct LtiLaunch {
    pub id: i64,
    pub lti_tool_id: i64,
    pub lti_link_id: Option<i64>,
    pub user_id: i64,
    pub course_id: i64,
    pub message_type: String,
    pub message_hint: String,
    pub nonce: Option<String>,
    pub consumed_at: Option<Timestamp>,
    pub expires_at: Timestamp,
    #[default]
    pub created_at: Timestamp,
}

#[model]
pub struct LtiAccessToken {
    pub id: i64,
    pub lti_tool_id: i64,
    #[serde(skip)]
    pub token_hash: String,
    #[default]
    pub scopes: serde_json::Value,
    pub expires_at: Timestamp,
    #[default]
    pub created_at: Timestamp,
}

impl LtiAccessToken {
    pub fn allows(&self, scope: &str) -> bool {
        self.scopes
            .as_array()
            .is_some_and(|scopes| scopes.iter().any(|granted| granted == scope))
    }
}

#[model]
pub struct LtiLineItem {
    pub id: i64,
    pub lti_tool_id: i64,
    pub course_id: i64,
    pub lti_link_id: Option<i64>,
    pub assessment_id: i64,
    pub label: String,
    pub score_maximum: f64,
    pub resource_id: Option<String>,
    pub tag: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct LtiScore {
    pub id: i64,
    pub lti_line_item_id: i64,
    pub user_id: i64,
    pub score_given: Option<f64>,
    pub score_maximum: Option<f64>,
    pub activity_progress: String,
    pub grading_progress: String,
    pub comment: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct BulkImport {
    pub id: i64,
    pub organization_id: Option<i64>,
    pub user_id: i64,
    pub kind: String,
    pub filename: String,
    #[serde(skip)]
    pub storage_path: String,
    #[default]
    pub status: String,
    #[default]
    pub total_rows: i32,
    #[default]
    pub processed_rows: i32,
    #[default]
    pub created_count: i32,
    #[default]
    pub updated_count: i32,
    #[default]
    pub error_count: i32,
    #[default]
    pub errors: serde_json::Value,
    pub finished_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct CourseBackup {
    pub id: i64,
    pub course_id: Option<i64>,
    pub user_id: i64,
    pub kind: String,
    #[default]
    pub status: String,
    #[default]
    pub include_user_data: bool,
    pub filename: String,
    #[serde(skip)]
    pub storage_path: Option<String>,
    pub size_bytes: Option<i64>,
    #[default]
    pub report: serde_json::Value,
    pub error: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct RequestLog {
    pub id: i64,
    pub user_id: Option<i64>,
    pub method: String,
    pub path: String,
    pub status: i32,
    pub duration_ms: i32,
    pub ip_address: Option<String>,
    #[default]
    pub created_at: Timestamp,
}
