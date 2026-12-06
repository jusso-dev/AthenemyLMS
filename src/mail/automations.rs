use laravel::mail::{Mailable, Message};
use laravel::view::{data, view};
use serde::Serialize;

/// Built-in lifecycle email templates an automation rule can send.
pub const TEMPLATES: &[(&str, &str, &str)] = &[
    (
        "welcome",
        "Welcome / enrolment confirmation",
        "You're enrolled in {course}",
    ),
    (
        "course_completed",
        "Course completion congratulations",
        "Congratulations on completing {course}",
    ),
    (
        "certificate_issued",
        "Certificate issued",
        "Your certificate for {course} is ready",
    ),
    (
        "inactivity_reminder",
        "Inactivity reminder",
        "Pick up where you left off in {course}",
    ),
    ("due_date_reminder", "Due-date reminder", "{course} is due {due}"),
    (
        "assessment_graded",
        "Assessment graded",
        "Your assessment in {course} has been graded",
    ),
    (
        "required_course_assigned",
        "Required course assigned",
        "You've been assigned {course}",
    ),
    ("course_overdue", "Course overdue (learner)", "{course} is overdue"),
    (
        "overdue_escalation",
        "Overdue escalation (owners and admins)",
        "A learner is overdue on {course}",
    ),
];

pub fn is_template(name: &str) -> bool {
    TEMPLATES.iter().any(|(key, _, _)| *key == name)
}

#[derive(Clone, Serialize)]
pub struct LifecycleEmail {
    pub template: String,
    pub subject: String,
    pub learner_name: String,
    pub course_title: String,
    pub action_url: String,
    pub certificate_number: Option<String>,
    pub days_inactive: Option<i64>,
    pub due_at: Option<String>,
    pub score: Option<String>,
    pub intro: Option<String>,
    pub days_overdue: Option<i64>,
    pub subject_name: Option<String>,
    pub unsubscribe_url: Option<String>,
    pub preferences_url: Option<String>,
}

impl LifecycleEmail {
    /// Default subject for the template with `{course}` and `{due}` filled in, unless overridden.
    pub fn subject_for(template: &str, course_title: &str, due: Option<&str>, custom: Option<&str>) -> String {
        let pattern = custom
            .filter(|subject| !subject.trim().is_empty())
            .or_else(|| {
                TEMPLATES
                    .iter()
                    .find(|(key, _, _)| *key == template)
                    .map(|(_, _, subject)| *subject)
            })
            .unwrap_or("An update about {course}");

        pattern
            .replace("{course}", course_title)
            .replace("{due}", due.unwrap_or("soon"))
    }
}

impl Mailable for LifecycleEmail {
    fn build(&self) -> laravel::Result<Message> {
        let message = match &self.unsubscribe_url {
            Some(url) => Message::new()
                .header("List-Unsubscribe", format!("<{url}>"))
                .header("List-Unsubscribe-Post", "List-Unsubscribe=One-Click"),
            None => Message::new(),
        };
        Ok(message
            .subject(&self.subject)
            .view(view(
                format!("mail.automations.{}", self.template),
                data! { email => self },
            ))
            .tag("template", &self.template))
    }
}
