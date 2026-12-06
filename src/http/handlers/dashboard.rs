use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::actions::timeline::{self, Window};
use crate::models::{Course, Enrollment, EnrollmentStatus, User};
use crate::support::progress;

#[laravel::query]
#[derive(Serialize)]
pub struct DashboardFilters {
    #[default]
    pub timeline: Window,
}

#[derive(Serialize)]
struct LearningCard {
    course_id: i64,
    title: String,
    slug: String,
    thumbnail_url: Option<String>,
    status: EnrollmentStatus,
    progress: u8,
    due_at: Option<laravel::time::Timestamp>,
}

#[laravel::auth::page(home)]
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<DashboardFilters>,
) -> laravel::Result<Page> {
    let enrollments = Enrollment::query()
        .filter(Enrollment::user_id.eq(user.id))
        .filter(Enrollment::status.is_in([EnrollmentStatus::Active, EnrollmentStatus::Completed]))
        .with(Enrollment::course)
        .latest(Enrollment::updated_at)
        .limit(6)
        .get()
        .await?;

    let mut learning = Vec::with_capacity(enrollments.len());
    for enrollment in enrollments {
        let course: &Course = &enrollment.course;
        learning.push(LearningCard {
            course_id: course.id,
            title: course.title.clone(),
            slug: course.slug.clone(),
            thumbnail_url: course.thumbnail_url.clone(),
            status: enrollment.status,
            progress: progress::percent_complete(user.id, course.id).await?,
            due_at: enrollment.due_at,
        });
    }

    let teaching = if user.can_teach() {
        Some(teaching_summary(&user).await?)
    } else {
        None
    };

    let badges = crate::actions::badges::summaries_for(user.id, Some(4)).await?;
    let badge_count = crate::models::BadgeAward::query()
        .filter(crate::models::BadgeAward::user_id.eq(user.id) & crate::models::BadgeAward::revoked_at.is_null())
        .count()
        .await?;
    let plans = crate::actions::learning_plans::summaries_for(user.id).await?;
    let timeline_items = timeline::for_user(user.id, filters.timeline).await?;

    Ok(inertia::render(
        "Dashboard",
        props! {
            learning,
            teaching,
            badges,
            badge_count,
            plans,
            timeline => timeline_items,
            timeline_window => filters.timeline,
        },
    ))
}

#[derive(Serialize)]
struct TeachingSummary {
    courses: u64,
    published: u64,
    learners: i64,
}

async fn teaching_summary(user: &User) -> laravel::Result<TeachingSummary> {
    let owned = Course::query().filter(Course::instructor_id.eq(user.id));
    let id = user.id;

    Ok(TeachingSummary {
        courses: owned.clone().count().await?,
        published: owned.filter(Course::status.eq(crate::models::CourseStatus::Published)).count().await?,
        learners: laravel::db::query!(
            "SELECT COUNT(DISTINCT e.user_id) FROM enrollments e JOIN courses c ON c.id = e.course_id WHERE c.instructor_id = {id}"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0),
    })
}
