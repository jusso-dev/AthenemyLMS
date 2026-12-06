//! Course badges, managed by anyone who manages the course (Moodle's course-level badges).

use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use super::badge_classes::{created_message, criteria_options};
use super::{BadgeForm, BadgeRow, check, store_image};
use crate::actions::{audit, badges};
use crate::models::{BadgeClass, Course, CoursePolicy, User};

pub async fn index(Authenticated(user): Authenticated<User>, course: Course) -> laravel::Result<Page> {
    user.authorize(CoursePolicy::manage, &course).await?;
    let course_id = course.id;
    let badges = db::query!(
        "SELECT b.id, b.uuid, b.name, b.description, b.status, b.course_id, NULL::text AS course_title, b.expiry_days,
                (SELECT COUNT(*) FROM badge_awards a WHERE a.badge_class_id = b.id AND a.revoked_at IS NULL) AS awarded
         FROM badge_classes b
         WHERE b.course_id = {course_id}
         ORDER BY b.status = 'active' DESC, b.name, b.id"
    )
    .select_as::<BadgeRow>()
    .await?;
    let options = criteria_options(course.organization_id, Some(course.id)).await?;

    Ok(inertia::render(
        "badges/CourseBadges",
        props! { course, badges, options },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Valid(form): Valid<BadgeForm>,
) -> laravel::Result<Redirect> {
    user.authorize(CoursePolicy::manage, &course).await?;
    let valid = check(&form, course.organization_id, Some(course.id)).await?;

    let mut badge = create!(BadgeClass {
        uuid: laravel::str::uuid().to_string(),
        organization_id: course.organization_id,
        course_id: course.id,
        name: &form.name,
        description: &form.description,
        criteria_narrative: form.criteria_narrative.as_deref(),
        criteria: badges::criteria_json(&valid.criteria),
        aggregation: &form.aggregation,
        expiry_days: form.expiry_days,
        status: &form.status,
        created_by_id: user.id,
    })
    .await?;
    if let Some((path, kind)) = store_image(&badge, valid.image).await? {
        update!(badge {
            image_path: path,
            image_type: kind
        })
        .await?;
    }
    audit::log(
        course.organization_id,
        Some(user.id),
        "badge.created",
        "badge_class",
        badge.id,
        json!({ "name": badge.name, "course_id": course.id }),
    )
    .await?;
    let awarded = badges::award_existing_earners(&badge).await?;

    inertia::flash("toast", created_message(awarded))?;
    Ok(Redirect::to(format!("/dashboard/badges/{}", badge.id)))
}
