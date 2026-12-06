use laravel::crypt::Encrypted;
use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use crate::models::Organization;

#[model]
pub struct ApiKey {
    pub id: i64,
    pub organization_id: i64,
    pub name: String,
    pub key_prefix: String,
    #[serde(skip)]
    pub key_hash: String,
    #[default]
    pub scopes: serde_json::Value,
    pub created_by_id: Option<i64>,
    pub expires_at: Option<Timestamp>,
    pub revoked_at: Option<Timestamp>,
    pub last_used_at: Option<Timestamp>,
    #[default]
    pub rate_limit_per_minute: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub organization: BelongsTo<Organization>,
}

impl ApiKey {
    pub fn has_scope(&self, scope: &str) -> bool {
        self.scopes
            .as_array()
            .is_some_and(|scopes| scopes.iter().any(|granted| granted == scope || granted == "*"))
    }
}

#[model]
pub struct WebhookEndpoint {
    pub id: i64,
    pub organization_id: i64,
    pub url: String,
    #[serde(skip)]
    pub signing_secret: Encrypted<String>,
    #[default]
    pub event_types: serde_json::Value,
    #[default]
    pub active: bool,
    pub created_by_id: Option<i64>,
    pub last_delivery_at: Option<Timestamp>,
    pub description: Option<String>,
    pub secret_hint: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl WebhookEndpoint {
    pub fn subscribes_to(&self, event_type: &str) -> bool {
        self.event_types.as_array().is_some_and(|types| {
            types.is_empty()
                || types
                    .iter()
                    .any(|subscribed| subscribed == event_type || subscribed == "*")
        })
    }
}

#[model]
pub struct WebhookDelivery {
    pub id: i64,
    pub webhook_endpoint_id: i64,
    pub event_type: String,
    pub event_key: String,
    pub payload: serde_json::Value,
    #[default]
    pub status: String,
    pub status_code: Option<i32>,
    pub response_summary: Option<String>,
    #[default]
    pub attempts: i32,
    pub duration_ms: Option<i32>,
    pub next_retry_at: Option<Timestamp>,
    pub learning_event_id: Option<i64>,
    pub delivered_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub webhook_endpoint: BelongsTo<WebhookEndpoint>,
}

#[model]
pub struct WebhookDeliveryAttempt {
    pub id: i64,
    pub webhook_delivery_id: i64,
    pub attempt: i32,
    pub status_code: Option<i32>,
    pub error: Option<String>,
    pub duration_ms: Option<i32>,
    pub signed_at: Option<i64>,
    #[default]
    pub created_at: Timestamp,
}

#[model]
pub struct LearningEvent {
    pub id: i64,
    pub organization_id: Option<i64>,
    pub user_id: Option<i64>,
    pub course_id: Option<i64>,
    #[serde(rename = "type")]
    #[column("type")]
    pub kind: String,
    #[default]
    pub payload: serde_json::Value,
    pub idempotency_key: Option<String>,
    pub dispatched_at: Option<Timestamp>,
    #[default]
    pub created_at: Timestamp,
}

#[model]
pub struct AutomationRule {
    pub id: i64,
    pub organization_id: i64,
    pub name: String,
    pub event_type: String,
    pub action_type: String,
    #[default]
    pub enabled: bool,
    #[default]
    pub config: serde_json::Value,
    pub created_by_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct AutomationRun {
    pub id: i64,
    pub organization_id: i64,
    pub automation_rule_id: Option<i64>,
    pub learning_event_id: Option<i64>,
    #[default]
    pub status: String,
    #[default]
    pub attempts: i32,
    pub error: Option<String>,
    pub metadata: Option<serde_json::Value>,
    pub next_retry_at: Option<Timestamp>,
    pub finished_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub automation_rule: BelongsTo<Option<AutomationRule>>,
}

#[model]
pub struct NotificationDelivery {
    pub id: i64,
    pub organization_id: Option<i64>,
    pub automation_run_id: Option<i64>,
    pub user_id: Option<i64>,
    pub channel: String,
    pub recipient: String,
    pub template: String,
    pub subject: Option<String>,
    #[default]
    pub status: String,
    pub error: Option<String>,
    pub metadata: Option<serde_json::Value>,
    pub idempotency_key: Option<String>,
    pub read_at: Option<Timestamp>,
    pub sent_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct ExternalPackage {
    pub id: i64,
    pub organization_id: Option<i64>,
    pub course_id: i64,
    pub lesson_id: Option<i64>,
    pub uploaded_by_id: i64,
    #[default]
    #[serde(rename = "type")]
    #[column("type")]
    pub kind: String,
    #[default]
    pub status: String,
    pub title: String,
    pub identifier: Option<String>,
    pub version: Option<String>,
    #[serde(skip)]
    pub storage_key: Option<String>,
    pub launch_path: Option<String>,
    pub manifest: Option<serde_json::Value>,
    pub validation_log: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct ExternalPackageAttempt {
    pub id: i64,
    pub external_package_id: i64,
    pub user_id: i64,
    pub course_id: i64,
    #[default]
    pub completion_status: String,
    pub success_status: Option<String>,
    pub score_raw: Option<f64>,
    pub score_scaled: Option<f64>,
    #[default]
    pub total_time_seconds: i32,
    pub suspend_data: Option<String>,
    pub lesson_location: Option<String>,
    #[default]
    pub cmi: serde_json::Value,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl ExternalPackageAttempt {
    pub fn is_complete(&self) -> bool {
        matches!(self.completion_status.as_str(), "completed" | "passed")
    }
}

#[model]
pub struct ExternalPackageSession {
    pub id: i64,
    pub external_package_attempt_id: i64,
    #[serde(skip)]
    pub token_hash: String,
    pub expires_at: Timestamp,
    #[default]
    pub sequence: i32,
    #[default]
    pub session_time_seconds: i32,
    #[default]
    pub created_at: Timestamp,
}
