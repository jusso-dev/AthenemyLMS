use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use super::ensure_belongs;
use crate::actions::scorm;
use crate::http::handlers::scorm::packages::course_summary;
use crate::models::{Course, Enrollment, ExternalPackage, User};

#[derive(Serialize, db::FromRow)]
struct LearnerPackage {
    id: i64,
    title: String,
    lesson_title: Option<String>,
    completion_status: Option<String>,
    score_raw: Option<f64>,
    total_time_seconds: Option<i32>,
}

pub async fn index(Authenticated(user): Authenticated<User>, course: Course) -> laravel::Result<Page> {
    laravel::abort_unless(Enrollment::has_access(user.id, course.id).await?, 404)?;

    let (course_id, user_id) = (course.id, user.id);
    let packages = db::query!(
        "SELECT p.id, p.title, l.title AS lesson_title, a.completion_status, a.score_raw, a.total_time_seconds
         FROM external_packages p
         LEFT JOIN lessons l ON l.id = p.lesson_id
         LEFT JOIN external_package_attempts a ON a.external_package_id = p.id AND a.user_id = {user_id}
         WHERE p.course_id = {course_id} AND p.status = 'ready'
         ORDER BY p.created_at, p.id"
    )
    .select_as::<LearnerPackage>()
    .await?;

    Ok(inertia::render(
        "scorm/LearnerPackages",
        props! { course => course_summary(&course), packages },
    ))
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    course: Course,
    external_package: ExternalPackage,
) -> laravel::Result<Page> {
    ensure_belongs(&external_package, &course)?;
    laravel::abort_unless(scorm::learner_can_run(user.id, &external_package).await?, 404)?;
    let gate =
        crate::actions::activities::outline::authorize(&user, &course, "scorm", Some(external_package.id)).await?;
    crate::actions::activities::outline::visited(&user, &course, &gate).await?;

    let attempt = crate::models::ExternalPackageAttempt::query()
        .filter(
            crate::models::ExternalPackageAttempt::external_package_id.eq(external_package.id)
                & crate::models::ExternalPackageAttempt::user_id.eq(user.id),
        )
        .first()
        .await?;

    Ok(inertia::render(
        "scorm/Player",
        props! {
            course => course_summary(&course),
            package => serde_json::json!({
                "id": external_package.id,
                "title": external_package.title,
                "launch_path": external_package.launch_path,
            }),
            attempt => attempt.map(|attempt| serde_json::json!({
                "completion_status": attempt.completion_status,
                "score_raw": attempt.score_raw,
                "total_time_seconds": attempt.total_time_seconds,
                "lesson_location": attempt.lesson_location,
            })),
            launch_url => route!(super::sessions::store, &course, &external_package)?,
        },
    ))
}
