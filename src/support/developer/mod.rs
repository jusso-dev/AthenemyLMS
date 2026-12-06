pub mod api;
pub mod openapi;
pub mod organizations;
pub mod signing;
pub mod webhook_url;

use laravel::str;
use sha2::{Digest, Sha256};

/// Scopes an API key may be granted; `*` is never issued from the UI.
pub const SCOPES: &[(&str, &str)] = &[
    ("courses:read", "List and read courses and categories"),
    ("enrollments:read", "List enrolments"),
    ("enrollments:write", "Create and cancel enrolments"),
    ("progress:read", "Read learner progress"),
    ("certificates:read", "List and verify certificates"),
    ("members:read", "List organisation members and invitations"),
    ("members:write", "Invite, remove, and change the role of members"),
    ("assessments:read", "Read assessments, submissions, and grades"),
    ("analytics:read", "Read organisation and course analytics summaries"),
    ("cohorts:read", "List cohorts and their members"),
    ("live_sessions:read", "List scheduled live sessions"),
    ("webhooks:write", "Manage webhook endpoints"),
    ("portal:read", "Read the published portal"),
    ("badges:read", "Read badge classes and learners' badge awards"),
    ("competencies:read", "Read competency frameworks and learning plans"),
    ("lti:read", "List registered LTI 1.3 external tools"),
    (
        "activities:read",
        "Read collaborative activities: glossary entries, choice results, wiki pages",
    ),
];

/// Event types a webhook endpoint or automation rule may subscribe to.
pub const EVENT_TYPES: &[&str] = &[
    "user.registered",
    "user.invited",
    "member.joined",
    "member.removed",
    "enrollment.created",
    "enrollment.cancelled",
    "required_course.assigned",
    "lesson.completed",
    "course.completed",
    "certificate.issued",
    "assessment.submitted",
    "assessment.graded",
    "payment.succeeded",
    "payment.failed",
    "payment.refunded",
    "discussion.replied",
    "live_session.scheduled",
    "learner.inactive",
    "enrollment.due_soon",
    "course.overdue",
    "subscription.payment_failed",
    "submission.released",
    "grade.overridden",
    "badge.awarded",
    "learning_plan.completed",
    "message.sent",
    "lti.score_received",
    "bulk_import.completed",
    "course.backup_created",
    "course.restored",
    "activity.completed",
    "course_module.created",
    "group.member_added",
    "workshop.phase_changed",
    "glossary.entry_approved",
    "wiki.page_updated",
    "choice.answered",
    "feedback.submitted",
    "database.entry_added",
    "h5p.completed",
];

/// Notification categories learners can opt out of, per channel.
pub const NOTIFICATION_CATEGORIES: &[(&str, &str)] = &[
    ("enrollment", "Enrolments and assigned courses"),
    ("progress", "Completions and certificates"),
    ("assessments", "Assessment submissions and grades"),
    ("reminders", "Reminders about inactivity and due dates"),
    ("community", "Discussion replies and live sessions"),
    ("billing", "Payments and refunds"),
    ("account", "Account and organisation membership"),
    ("messages", "Private and group messages"),
];

/// The notification category an event belongs to, for per-user preferences.
pub fn notification_category(event_type: &str) -> &'static str {
    match event_type {
        "enrollment.created" | "enrollment.cancelled" | "required_course.assigned" => "enrollment",
        "lesson.completed"
        | "activity.completed"
        | "h5p.completed"
        | "course.completed"
        | "certificate.issued"
        | "badge.awarded"
        | "learning_plan.completed" => "progress",
        "assessment.submitted" | "assessment.graded" | "submission.released" | "grade.overridden" => "assessments",
        "learner.inactive" | "enrollment.due_soon" | "course.overdue" => "reminders",
        "discussion.replied" | "live_session.scheduled" | "group.member_added" => "community",
        "payment.succeeded" | "payment.failed" | "payment.refunded" => "billing",
        "message.sent" => "messages",
        _ => "account",
    }
}

pub fn is_notification_category(category: &str) -> bool {
    NOTIFICATION_CATEGORIES.iter().any(|(name, _)| *name == category)
}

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
