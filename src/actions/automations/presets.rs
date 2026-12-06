use laravel::model::create;
use serde::Serialize;
use serde_json::{Value, json};

use crate::actions::audit;
use crate::models::{AutomationRule, User};

/// A built-in recipe admins can add in one click and then edit like any other rule.
#[derive(Serialize)]
pub struct Preset {
    pub key: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub event_type: &'static str,
    pub action_type: &'static str,
    #[serde(skip)]
    config: fn() -> Value,
}

pub const PRESETS: &[Preset] = &[
    Preset {
        key: "welcome",
        name: "Welcome new learners",
        description: "Email a welcome when a learner enrols.",
        event_type: "enrollment.created",
        action_type: "send_email",
        config: || json!({ "template": "welcome" }),
    },
    Preset {
        key: "completion_congrats",
        name: "Congratulate on completion",
        description: "Email congratulations when a learner completes a course.",
        event_type: "course.completed",
        action_type: "send_email",
        config: || json!({ "template": "course_completed" }),
    },
    Preset {
        key: "certificate_issued",
        name: "Certificate ready",
        description: "Email the certificate link when one is issued.",
        event_type: "certificate.issued",
        action_type: "send_email",
        config: || json!({ "template": "certificate_issued" }),
    },
    Preset {
        key: "inactivity_nudge",
        name: "Nudge inactive learners",
        description: "Email learners with no activity for 7 days (once per inactive spell).",
        event_type: "learner.inactive",
        action_type: "send_email",
        config: || json!({ "template": "inactivity_reminder", "inactive_days": 7 }),
    },
    Preset {
        key: "due_date_reminder",
        name: "Due-date reminder",
        description: "Email learners 3 days before an enrolment is due.",
        event_type: "enrollment.due_soon",
        action_type: "send_email",
        config: || json!({ "template": "due_date_reminder", "within_days": 3 }),
    },
    Preset {
        key: "required_course_assigned",
        name: "Required course assigned",
        description: "Email learners when a required course is assigned to them.",
        event_type: "required_course.assigned",
        action_type: "send_email",
        config: || json!({ "template": "required_course_assigned" }),
    },
    Preset {
        key: "course_overdue",
        name: "Overdue reminder",
        description: "Email learners once a day while a course is past its due date.",
        event_type: "course.overdue",
        action_type: "send_email",
        config: || json!({ "template": "course_overdue" }),
    },
    Preset {
        key: "overdue_escalation",
        name: "Escalate overdue learners",
        description: "Email organisation owners and admins when a learner is overdue.",
        event_type: "course.overdue",
        action_type: "notify_admins",
        config: || json!({ "template": "overdue_escalation" }),
    },
];

pub fn find(key: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|preset| preset.key == key)
}

/// Adds the preset as an enabled rule in the organisation.
pub async fn install(actor: &User, organization_id: i64, preset: &Preset) -> laravel::Result<AutomationRule> {
    let mut config = (preset.config)();
    config["preset"] = json!(preset.key);

    let rule = create!(AutomationRule {
        organization_id,
        name: preset.name,
        event_type: preset.event_type,
        action_type: preset.action_type,
        enabled: true,
        config: config.clone(),
        created_by_id: Some(actor.id),
    })
    .await?;

    audit::log(
        Some(organization_id),
        Some(actor.id),
        "automation_rule.created",
        "automation_rule",
        rule.id,
        json!({ "preset": preset.key, "event_type": rule.event_type, "action_type": rule.action_type, "config": config }),
    )
    .await?;

    Ok(rule)
}
