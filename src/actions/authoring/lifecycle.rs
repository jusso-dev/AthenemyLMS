use laravel::model::{create, update};
use laravel::time::Timestamp;
use serde_json::{Value, json};

use crate::actions::authoring::media;
use crate::models::{Course, CourseLifecycleEvent, CourseSection, CourseStatus, Enrollment, User};

pub async fn record(
    course: &Course,
    actor: &User,
    action: &str,
    from: Option<CourseStatus>,
    to: Option<CourseStatus>,
    metadata: Value,
) -> laravel::Result<()> {
    create!(CourseLifecycleEvent {
        course_id: course.id,
        actor_id: actor.id,
        action,
        from_status: from.map(status_name),
        to_status: to.map(status_name),
        metadata,
    })
    .await?;

    Ok(())
}

pub async fn publish(course: &mut Course, actor: &User) -> laravel::Result<()> {
    let from = course.status;
    let published_at = course.published_at.unwrap_or_else(|| laravel::now().timestamp());

    update!(course {
        status: CourseStatus::Published,
        published_at,
        archived_at: None::<Timestamp>,
        archived_by_id: None::<i64>,
    })
    .await?;

    record(
        course,
        actor,
        "published",
        Some(from),
        Some(CourseStatus::Published),
        json!({}),
    )
    .await
}

pub async fn unpublish(course: &mut Course, actor: &User) -> laravel::Result<()> {
    let from = course.status;
    update!(course {
        status: CourseStatus::Draft
    })
    .await?;

    record(
        course,
        actor,
        "unpublished",
        Some(from),
        Some(CourseStatus::Draft),
        json!({}),
    )
    .await
}

/// Archiving also stops future auto-enrolment so retired training stops assigning learners.
pub async fn archive(course: &mut Course, actor: &User) -> laravel::Result<()> {
    let from = course.status;

    update!(course {
        status: CourseStatus::Archived,
        archived_at: laravel::now(),
        archived_by_id: actor.id,
        auto_enroll_members: false,
        auto_enroll_future_members: false,
    })
    .await?;

    record(
        course,
        actor,
        "archived",
        Some(from),
        Some(CourseStatus::Archived),
        json!({}),
    )
    .await
}

pub async fn restore(course: &mut Course, actor: &User) -> laravel::Result<()> {
    update!(course {
        status: CourseStatus::Draft,
        archived_at: None::<Timestamp>,
        archived_by_id: None::<i64>,
    })
    .await?;

    record(
        course,
        actor,
        "restored",
        Some(CourseStatus::Archived),
        Some(CourseStatus::Draft),
        json!({}),
    )
    .await
}

/// Why a course can't be permanently deleted, if anything blocks it.
pub async fn deletion_blocker(course: &Course) -> laravel::Result<Option<&'static str>> {
    if course.status != CourseStatus::Draft {
        return Ok(Some("Only draft courses can be deleted. Archive this course instead."));
    }

    let has_learners = Enrollment::query()
        .filter(Enrollment::course_id.eq(course.id))
        .exists()
        .await?;
    if has_learners {
        return Ok(Some(
            "This course has enrolment history. Archive it to preserve learner records.",
        ));
    }

    Ok(None)
}

pub async fn delete(course: Course, actor: &User) -> laravel::Result<()> {
    record(
        &course,
        actor,
        "deleted",
        Some(course.status),
        None,
        json!({ "title": course.title, "slug": course.slug, "organization_id": course.organization_id }),
    )
    .await?;

    let sections = CourseSection::query()
        .filter(CourseSection::course_id.eq(course.id))
        .pluck(CourseSection::id)
        .await?;
    let stored = media::keys_for_sections(sections).await?;

    course.delete().await?;
    media::delete_all(&stored).await
}

pub fn status_name(status: CourseStatus) -> String {
    match status {
        CourseStatus::Draft => "draft",
        CourseStatus::Published => "published",
        CourseStatus::Archived => "archived",
    }
    .to_owned()
}
