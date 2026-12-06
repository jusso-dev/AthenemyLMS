use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use crate::models::{Certificate, Course, Enrollment, EnrollmentStatus, User};
use crate::support::progress;

#[derive(Clone, Copy, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    InProgress,
    Completed,
}

#[laravel::query]
#[derive(Serialize)]
pub struct Filters {
    status: Option<Status>,
}

#[derive(Serialize)]
struct MyCourse {
    id: i64,
    title: String,
    slug: String,
    subtitle: Option<String>,
    thumbnail_url: Option<String>,
    status: EnrollmentStatus,
    progress: u8,
    due_at: Option<laravel::time::Timestamp>,
    completed_at: Option<laravel::time::Timestamp>,
    last_accessed_at: Option<laravel::time::Timestamp>,
    certificate_number: Option<String>,
}

#[derive(Serialize)]
struct Counts {
    all: usize,
    in_progress: usize,
    completed: usize,
}

pub async fn index(Authenticated(user): Authenticated<User>, Query(filters): Query<Filters>) -> laravel::Result<Page> {
    let mut enrollments = Enrollment::query()
        .filter(Enrollment::user_id.eq(user.id))
        .filter(Enrollment::status.is_in([EnrollmentStatus::Active, EnrollmentStatus::Completed]))
        .with(Enrollment::course)
        .order_by(Enrollment::id.desc())
        .get()
        .await?;
    enrollments
        .sort_by_key(|enrollment| std::cmp::Reverse(enrollment.last_accessed_at.unwrap_or(enrollment.created_at)));

    let certificates = Certificate::query()
        .filter(Certificate::user_id.eq(user.id) & Certificate::revoked_at.is_null())
        .get()
        .await?;

    let mut courses = Vec::with_capacity(enrollments.len());
    for enrollment in &enrollments {
        let course: &Course = &enrollment.course;
        courses.push(MyCourse {
            id: course.id,
            title: course.title.clone(),
            slug: course.slug.clone(),
            subtitle: course.subtitle.clone(),
            thumbnail_url: course.thumbnail_url.clone(),
            status: enrollment.status,
            progress: progress::percent_complete(user.id, course.id).await?,
            due_at: enrollment.due_at,
            completed_at: enrollment.completed_at,
            last_accessed_at: enrollment.last_accessed_at,
            certificate_number: certificates
                .iter()
                .find(|certificate| certificate.course_id == course.id)
                .map(|certificate| certificate.certificate_number.clone()),
        });
    }

    let completed = courses
        .iter()
        .filter(|course| course.status == EnrollmentStatus::Completed)
        .count();
    let counts = Counts {
        all: courses.len(),
        in_progress: courses.len() - completed,
        completed,
    };

    courses.retain(|course| match filters.status {
        Some(Status::Completed) => course.status == EnrollmentStatus::Completed,
        Some(Status::InProgress) => course.status == EnrollmentStatus::Active,
        None => true,
    });

    Ok(inertia::render(
        "learning/MyCourses",
        props! { courses, filters, counts },
    ))
}
