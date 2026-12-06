use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::actions::activities::criteria;
use crate::actions::activities::outline::Viewer;
use crate::actions::learning;
use crate::http::handlers::learning::outline;
use crate::models::{Assessment, Certificate, Course, Enrollment, User};

#[derive(Serialize)]
struct CourseHome {
    id: i64,
    title: String,
    slug: String,
    subtitle: Option<String>,
    certificates_enabled: bool,
    format: String,
    starts_at: Option<laravel::time::Timestamp>,
}

#[derive(Serialize)]
struct AssessmentItem {
    id: i64,
    title: String,
    kind: crate::models::AssessmentType,
    required: bool,
    passed: bool,
    closes_at: Option<laravel::time::Timestamp>,
}

/// The learner's course home: curriculum with completion ticks, progress, required work and the
/// certificate once it is issued.
pub async fn show(Authenticated(user): Authenticated<User>, course: Course) -> laravel::Result<Page> {
    let enrollment = enrollment_for(&user, &course).await?;

    let sections = outline::for_viewer(&course, Viewer::Learner(&user)).await?;
    let next_lesson = outline::lessons(&sections)
        .find(|lesson| !lesson.completed && lesson.available)
        .or_else(|| outline::lessons(&sections).find(|lesson| lesson.available))
        .map(|lesson| lesson.id);
    let next_activity = outline::activities(&sections)
        .find(|activity| activity.tracked && !activity.completed && activity.available)
        .map(|activity| serde_json::json!({ "title": activity.title, "url": activity.url, "kind": activity.kind }));
    let completion = learning::completion(user.id, course.id).await?;
    let criteria = criteria::standing(&course, user.id).await?;
    let assessments = assessments_for(&user, &course).await?;
    let certificate = Certificate::find_for(user.id, course.id)
        .await?
        .filter(|certificate| !certificate.is_revoked());

    let home = CourseHome {
        id: course.id,
        title: course.title,
        slug: course.slug,
        subtitle: course.subtitle,
        certificates_enabled: course.certificates_enabled,
        format: course.format,
        starts_at: course.starts_at,
    };
    let progress = completion.percent();
    let external_tools = crate::models::LtiLink::query()
        .filter(crate::models::LtiLink::course_id.eq(home.id))
        .count()
        .await?;

    Ok(inertia::render(
        "learning/Course",
        props! {
            course => home,
            enrollment => props_for(&enrollment),
            sections,
            next_lesson,
            next_activity,
            progress,
            completion,
            criteria,
            assessments,
            certificate => certificate.map(|certificate| certificate.certificate_number),
            external_tools,
        },
    ))
}

/// The learner's enrolment, or 404 so courses they can't access stay invisible.
pub async fn enrollment_for(user: &User, course: &Course) -> laravel::Result<Enrollment> {
    Enrollment::find_for(user.id, course.id)
        .await?
        .filter(|enrollment| enrollment.status.grants_access())
        .or_abort(404)
}

#[derive(Serialize)]
struct EnrollmentProps {
    status: crate::models::EnrollmentStatus,
    due_at: Option<laravel::time::Timestamp>,
    completed_at: Option<laravel::time::Timestamp>,
}

fn props_for(enrollment: &Enrollment) -> EnrollmentProps {
    EnrollmentProps {
        status: enrollment.status,
        due_at: enrollment.due_at,
        completed_at: enrollment.completed_at,
    }
}

async fn assessments_for(user: &User, course: &Course) -> laravel::Result<Vec<AssessmentItem>> {
    let grade_items = crate::actions::collaboration::grade_item_ids(course.id).await?;
    let assessments: Vec<Assessment> = Assessment::query()
        .filter(Assessment::course_id.eq(course.id))
        .order_by(Assessment::position)
        .order_by(Assessment::id)
        .get()
        .await?
        .into_iter()
        .filter(|assessment| !grade_items.contains(&assessment.id))
        .collect();
    let passed = passed_assessment_ids(user.id, course.id).await?;

    Ok(assessments
        .into_iter()
        .map(|assessment| AssessmentItem {
            passed: passed.contains(&assessment.id),
            id: assessment.id,
            title: assessment.title,
            kind: assessment.kind,
            required: assessment.required_for_completion,
            closes_at: assessment.closes_at,
        })
        .collect())
}

async fn passed_assessment_ids(user_id: i64, course_id: i64) -> laravel::Result<Vec<i64>> {
    laravel::db::query!(
        "SELECT DISTINCT s.assessment_id FROM assessment_submissions s
         JOIN assessments a ON a.id = s.assessment_id
         WHERE s.user_id = {user_id} AND a.course_id = {course_id} AND s.passed AND NOT s.is_preview"
    )
    .select_as::<i64>()
    .await
}
