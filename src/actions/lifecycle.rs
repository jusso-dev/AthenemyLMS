use serde_json::json;

use crate::actions::events::{self, NewEvent};
use crate::models::{Course, LiveSession, OrganizationMembership, User};

/// Records `user.registered` in every organisation the new user joined while signing up (via
/// pending invitations), plus once without an organisation for platform-level consumers.
pub async fn user_registered(user: &User) -> laravel::Result<()> {
    let payload = json!({ "user": { "id": user.id, "name": user.name, "email": user.email } });

    let organizations: Vec<i64> = OrganizationMembership::query()
        .filter(OrganizationMembership::user_id.eq(user.id))
        .pluck(OrganizationMembership::organization_id)
        .await?;
    for organization_id in organizations.into_iter().map(Some).chain([None]) {
        events::record(NewEvent {
            kind: "user.registered",
            organization_id,
            user_id: Some(user.id),
            course_id: None,
            payload: payload.clone(),
            idempotency_key: Some(format!("user.registered:{}", user.id)),
        })
        .await?;
    }

    Ok(())
}

/// Records `live_session.scheduled` for a newly scheduled session.
pub async fn live_session_scheduled(session: &LiveSession, course: &Course) -> laravel::Result<()> {
    if session.status != "scheduled" {
        return Ok(());
    }

    events::record(NewEvent {
        kind: "live_session.scheduled",
        organization_id: course.organization_id,
        user_id: None,
        course_id: Some(course.id),
        payload: json!({
            "live_session": {
                "id": session.id,
                "title": session.title,
                "starts_at": session.starts_at,
                "duration_minutes": session.duration_minutes,
                "cohort_id": session.cohort_id,
            },
            "course": { "id": course.id, "title": course.title, "slug": course.slug },
        }),
        idempotency_key: Some(format!("live_session.scheduled:{}", session.id)),
    })
    .await
}
