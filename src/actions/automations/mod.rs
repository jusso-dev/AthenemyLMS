pub mod fanout;
pub mod preferences;
pub mod presets;
pub mod runs;
pub mod scans;

use serde_json::Value;

/// Actions an automation rule can perform.
pub const ACTIONS: &[(&str, &str)] = &[
    ("send_email", "Send an email"),
    ("in_app", "Send an in-app notification"),
    ("notify_admins", "Email organisation owners and admins"),
    ("enroll_in_course", "Enrol in a course"),
    ("add_to_cohort", "Add to a cohort"),
    ("webhook", "Send to a webhook endpoint"),
];

pub fn is_action(action: &str) -> bool {
    ACTIONS.iter().any(|(name, _)| *name == action)
}

/// Rule config is a JSON object; these read its typed settings with safe fallbacks.
pub fn config_i64(config: &Value, key: &str) -> Option<i64> {
    config
        .get(key)
        .and_then(|value| value.as_i64().or_else(|| value.as_str()?.parse().ok()))
}

pub fn config_str<'a>(config: &'a Value, key: &str) -> Option<&'a str> {
    config
        .get(key)
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty())
}

pub fn condition_course_id(config: &Value) -> Option<i64> {
    config
        .get("conditions")
        .and_then(|conditions| config_i64(conditions, "course_id"))
}
