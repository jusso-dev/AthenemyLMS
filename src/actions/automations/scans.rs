use laravel::db;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde_json::json;

use crate::actions::automations::{condition_course_id, config_i64};
use crate::actions::events::{self, NewEvent};
use crate::models::AutomationRule;

#[derive(db::FromRow)]
struct Candidate {
    enrollment_id: i64,
    user_id: i64,
    course_id: i64,
    title: String,
    slug: String,
    moment: Timestamp,
}

/// Records one `learner.inactive` event per rule, enrolment, and inactivity episode: a learner with
/// no activity for the rule's `inactive_days` (default 7) is nudged once until they return.
pub async fn inactivity() -> laravel::Result<usize> {
    let mut recorded = 0;

    for rule in enabled_rules("learner.inactive").await? {
        let days = config_i64(&rule.config, "inactive_days")
            .filter(|days| (1..=365).contains(days))
            .unwrap_or(7);
        let cutoff = (laravel::now() - days.days()).timestamp();
        let organization_id = rule.organization_id;

        let candidates = db::query!(
            "SELECT e.id AS enrollment_id, e.user_id, e.course_id, c.title, c.slug,
                    GREATEST(e.created_at, COALESCE(e.last_accessed_at, e.created_at),
                             COALESCE(MAX(lp.last_seen_at), e.created_at)) AS moment
             FROM enrollments e
             JOIN courses c ON c.id = e.course_id
             LEFT JOIN course_sections s ON s.course_id = c.id
             LEFT JOIN lessons l ON l.section_id = s.id
             LEFT JOIN lesson_progress lp ON lp.lesson_id = l.id AND lp.user_id = e.user_id
             WHERE c.organization_id = {organization_id} AND e.status = 'active'
             GROUP BY e.id, c.id
             HAVING GREATEST(e.created_at, COALESCE(e.last_accessed_at, e.created_at),
                             COALESCE(MAX(lp.last_seen_at), e.created_at)) <= {cutoff}"
        )
        .select_as::<Candidate>()
        .await?;

        for candidate in candidates
            .into_iter()
            .filter(|candidate| matches_course(&rule, candidate))
        {
            let days_inactive = laravel::now().timestamp().diff_in_days(&candidate.moment).abs();
            let key = format!(
                "inactive:{}:{}:{}",
                rule.id,
                candidate.enrollment_id,
                candidate.moment.as_second()
            );
            record(
                &rule,
                "learner.inactive",
                &candidate,
                key,
                json!({ "days_inactive": days_inactive }),
            )
            .await?;
            recorded += 1;
        }
    }

    Ok(recorded)
}

/// Records one `enrollment.due_soon` event per rule, enrolment, and due date when an active
/// enrolment falls due within the rule's `within_days` (default 3).
pub async fn due_dates() -> laravel::Result<usize> {
    let mut recorded = 0;

    for rule in enabled_rules("enrollment.due_soon").await? {
        let days = config_i64(&rule.config, "within_days")
            .filter(|days| (1..=90).contains(days))
            .unwrap_or(3);
        let now = laravel::now().timestamp();
        let horizon = (laravel::now() + days.days()).timestamp();
        let organization_id = rule.organization_id;

        let candidates = db::query!(
            "SELECT e.id AS enrollment_id, e.user_id, e.course_id, c.title, c.slug, e.due_at AS moment
             FROM enrollments e
             JOIN courses c ON c.id = e.course_id
             WHERE c.organization_id = {organization_id} AND e.status = 'active'
               AND e.due_at IS NOT NULL AND e.due_at > {now} AND e.due_at <= {horizon}"
        )
        .select_as::<Candidate>()
        .await?;

        for candidate in candidates
            .into_iter()
            .filter(|candidate| matches_course(&rule, candidate))
        {
            let key = format!(
                "due_soon:{}:{}:{}",
                rule.id,
                candidate.enrollment_id,
                candidate.moment.as_second()
            );
            let due_at = candidate.moment.to_string();
            record(
                &rule,
                "enrollment.due_soon",
                &candidate,
                key,
                json!({ "due_at": due_at }),
            )
            .await?;
            recorded += 1;
        }
    }

    Ok(recorded)
}

/// Records one `course.overdue` event per enrolment and UTC day while an active enrolment is past
/// its due date, so escalation rules fire at most once a day per learner and course.
async fn enabled_rules(event_type: &str) -> laravel::Result<Vec<AutomationRule>> {
    AutomationRule::query()
        .filter(AutomationRule::enabled.eq(true))
        .filter(AutomationRule::event_type.eq(event_type))
        .get()
        .await
}

fn matches_course(rule: &AutomationRule, candidate: &Candidate) -> bool {
    condition_course_id(&rule.config).is_none_or(|course_id| course_id == candidate.course_id)
}

async fn record(
    rule: &AutomationRule,
    kind: &str,
    candidate: &Candidate,
    key: String,
    extra: serde_json::Value,
) -> laravel::Result<()> {
    let mut payload = json!({
        "rule_id": rule.id,
        "enrollment_id": candidate.enrollment_id,
        "course": { "id": candidate.course_id, "title": candidate.title, "slug": candidate.slug },
        "dedupe_key": key,
    });
    if let (Some(target), Some(source)) = (payload.as_object_mut(), extra.as_object()) {
        target.extend(source.clone());
    }

    events::record(NewEvent {
        kind,
        organization_id: Some(rule.organization_id),
        user_id: Some(candidate.user_id),
        course_id: Some(candidate.course_id),
        payload,
        idempotency_key: Some(key),
    })
    .await
}

#[derive(db::FromRow)]
struct Overdue {
    enrollment_id: i64,
    user_id: i64,
    course_id: i64,
    organization_id: i64,
    title: String,
    slug: String,
    required: bool,
    due_at: Timestamp,
}

/// Records one `course.overdue` event per enrolment per day while an active enrolment is past
/// its due date, for every organisation (automations and webhooks subscribe to it).
pub async fn overdue() -> laravel::Result<usize> {
    let now = laravel::now();
    let cutoff = now.timestamp();
    let day = now.date();

    let overdue = db::query!(
        "SELECT e.id AS enrollment_id, e.user_id, e.course_id, c.organization_id, c.title, c.slug,
                c.required_for_members AS required, e.due_at
         FROM enrollments e
         JOIN courses c ON c.id = e.course_id
         WHERE c.organization_id IS NOT NULL AND e.status = 'active'
           AND e.due_at IS NOT NULL AND e.due_at <= {cutoff}
         ORDER BY e.id"
    )
    .select_as::<Overdue>()
    .await?;

    for item in &overdue {
        let days_overdue = cutoff.diff_in_days(&item.due_at).abs();
        events::record(NewEvent {
            kind: "course.overdue",
            organization_id: Some(item.organization_id),
            user_id: Some(item.user_id),
            course_id: Some(item.course_id),
            payload: json!({
                "enrollment_id": item.enrollment_id,
                "course": { "id": item.course_id, "title": item.title, "slug": item.slug },
                "required": item.required,
                "due_at": item.due_at.to_string(),
                "days_overdue": days_overdue,
                "dedupe_key": format!("course.overdue:{}:{day}", item.enrollment_id),
            }),
            idempotency_key: Some(format!("course.overdue:{}:{day}", item.enrollment_id)),
        })
        .await?;
    }

    Ok(overdue.len())
}
