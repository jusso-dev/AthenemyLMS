pub mod api;
pub mod openapi;
pub mod organizations;
pub mod signing;
pub mod webhook_url;

use laravel::str;
use sha2::{Digest, Sha256};

/// Scopes an API key may be granted; `*` is never issued from the UI.
pub const SCOPES: &[(&str, &str)] = &[
    ("courses:read", "List and read courses and the public portal catalogue"),
    ("enrollments:read", "List enrolments"),
    ("enrollments:write", "Create and cancel enrolments"),
    ("progress:read", "Read learner progress"),
    ("certificates:read", "List and verify certificates"),
    ("webhooks:write", "Manage webhook endpoints"),
    ("portal:read", "Read the published portal"),
];

/// Event types a webhook endpoint or automation rule may subscribe to.
pub const EVENT_TYPES: &[&str] = &[
    "enrollment.created",
    "lesson.completed",
    "course.completed",
    "assessment.submitted",
    "assessment.graded",
    "certificate.issued",
    "payment.succeeded",
    "payment.refunded",
    "member.joined",
    "learner.inactive",
    "enrollment.due_soon",
    "course.overdue",
    "subscription.payment_failed",
];

pub fn is_scope(scope: &str) -> bool {
    SCOPES.iter().any(|(name, _)| *name == scope)
}

pub fn is_event_type(event_type: &str) -> bool {
    EVENT_TYPES.contains(&event_type)
}

/// A fresh API key; only its SHA-256 hash and display prefix are stored.
pub fn generate_api_key() -> String {
    format!("ath_live_{}", str::random(40))
}

pub fn generate_signing_secret() -> String {
    format!("whsec_{}", str::random(40))
}

pub fn hash_key(raw: &str) -> String {
    hex::encode(Sha256::digest(raw.as_bytes()))
}

pub fn key_prefix(raw: &str) -> String {
    raw.chars().take(13).collect()
}
