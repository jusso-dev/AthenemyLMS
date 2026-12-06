use laravel::model::{create, update};
use laravel::time::{Timestamp, ToSpan};
use serde_json::json;

use crate::actions::confirmations;
use crate::actions::events::{self, NewEvent};
use crate::models::{Course, Enrollment, EnrollmentStatus, User};

/// Enrols a user, reactivating a cancelled enrolment; idempotent for active ones.
pub async fn enroll(user: &User, course: &Course, method: &str) -> laravel::Result<Enrollment> {
    if let Some(mut existing) = Enrollment::find_for(user.id, course.id).await? {
        if !existing.status.grants_access() {
            update!(existing {
                status: EnrollmentStatus::Active,
                method
            })
            .await?;
        }
        return Ok(existing);
    }

    let due_at: Option<Timestamp> = course
        .required_due_days
        .map(|days| (laravel::now() + (days as i64).days()).timestamp());

    let enrollment = create!(Enrollment {
        user_id: user.id,
        course_id: course.id,
        method,
        due_at,
    })
    .await?;

    events::record(NewEvent {
        kind: "enrollment.created",
        organization_id: course.organization_id,
        user_id: Some(user.id),
        course_id: Some(course.id),
        payload: json!({
            "enrollment_id": enrollment.id,
            "user": { "id": user.id, "name": user.name, "email": user.email },
            "course": { "id": course.id, "title": course.title, "slug": course.slug },
            "method": method,
            "required": course.required_for_members,
            "required_for_members": course.required_for_members,
            "due_at": enrollment.due_at,
        }),
        idempotency_key: Some(format!("enrollment.created:{}", enrollment.id)),
    })
    .await?;
    confirmations::send_for_enrollment(user, course, &enrollment).await?;

    if course.required_for_members && course.organization_id.is_some() {
        events::record(NewEvent {
            kind: "required_course.assigned",
            organization_id: course.organization_id,
            user_id: Some(user.id),
            course_id: Some(course.id),
            payload: json!({
                "enrollment_id": enrollment.id,
                "course": { "id": course.id, "title": course.title, "slug": course.slug },
                "method": method,
                "required_for_members": true,
                "due_at": enrollment.due_at,
            }),
            idempotency_key: Some(format!("required_course.assigned:{}", enrollment.id)),
        })
        .await?;
    }

    Ok(enrollment)
}

/// Records `enrollment.cancelled` once per transition into the cancelled state.
pub async fn record_cancelled(enrollment: &Enrollment, course: &Course, actor_id: Option<i64>) -> laravel::Result<()> {
    events::record(NewEvent {
        kind: "enrollment.cancelled",
        organization_id: course.organization_id,
        user_id: Some(enrollment.user_id),
        course_id: Some(course.id),
        payload: json!({
            "enrollment_id": enrollment.id,
            "course": { "id": course.id, "title": course.title, "slug": course.slug },
            "cancelled_by": actor_id,
        }),
        idempotency_key: Some(format!(
            "enrollment.cancelled:{}:{}",
            enrollment.id,
            enrollment.updated_at.as_second()
        )),
    })
    .await
}
