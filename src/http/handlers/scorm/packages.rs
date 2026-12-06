use laravel::db;
use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use super::{authorize_manage, ensure_belongs};
use crate::actions::scorm::{self, STATUS_DISABLED, STATUS_READY};
use crate::models::{Course, ExternalPackage, User};

#[laravel::input]
#[validate(authenticated)]
pub struct UploadPackage {
    #[validate(required, extensions("zip"), max_kilobytes(20480))]
    package: UploadedFile,
    #[validate(max_length(255))]
    title: Option<String>,
    lesson_id: Option<i64>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdatePackage {
    #[validate(required, max_length(255))]
    title: String,
    lesson_id: Option<i64>,
    #[validate(required, one_of("ready", "disabled"))]
    status: String,
}

#[derive(Serialize, db::FromRow)]
struct PackageRow {
    id: i64,
    title: String,
    identifier: Option<String>,
    version: Option<String>,
    status: String,
    launch_path: Option<String>,
    lesson_id: Option<i64>,
    lesson_title: Option<String>,
    learners: i64,
    completions: i64,
    created_at: laravel::time::Timestamp,
}

#[derive(Serialize, db::FromRow)]
pub(crate) struct LessonOption {
    id: i64,
    title: String,
    section_title: String,
}

pub async fn index(Authenticated(user): Authenticated<User>, course: Course) -> laravel::Result<Page> {
    authorize_manage(&user, &course).await?;

    let course_id = course.id;
    let packages = db::query!(
        "SELECT p.id, p.title, p.identifier, p.version, p.status, p.launch_path, p.lesson_id, l.title AS lesson_title,
                COUNT(a.id) AS learners,
                COUNT(a.id) FILTER (WHERE a.completion_status IN ('completed', 'passed')) AS completions,
                p.created_at
         FROM external_packages p
         LEFT JOIN lessons l ON l.id = p.lesson_id
         LEFT JOIN external_package_attempts a ON a.external_package_id = p.id
         WHERE p.course_id = {course_id}
         GROUP BY p.id, l.title
         ORDER BY p.created_at DESC, p.id DESC"
    )
    .select_as::<PackageRow>()
    .await?;

    let lessons = course_lessons(course.id).await?;

    Ok(inertia::render(
        "scorm/Packages",
        props! {
            course => course_summary(&course),
            packages,
            lessons,
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Valid(form): Valid<UploadPackage>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;

    if let Some(lesson_id) = form.lesson_id {
        ensure_lesson(course.id, lesson_id).await?;
    }

    let bytes = form.package.bytes().await?;
    let package = match scorm::import(&course, &user, form.title, form.lesson_id, bytes).await? {
        Ok(package) => package,
        Err(message) => invalid!(package => message),
    };

    crate::actions::audit::log(
        course.organization_id,
        Some(user.id),
        "scorm.package_imported",
        "external_package",
        package.id,
        serde_json::json!({ "course_id": course.id, "title": package.title }),
    )
    .await?;

    inertia::flash("toast", "SCORM package imported.")?;

    Ok(redirect!(index, &course))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    course: Course,
    mut external_package: ExternalPackage,
    Valid(form): Valid<UpdatePackage>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    ensure_belongs(&external_package, &course)?;

    if let Some(lesson_id) = form.lesson_id {
        ensure_lesson(course.id, lesson_id).await?;
    }

    let status = if form.status == STATUS_DISABLED {
        STATUS_DISABLED
    } else {
        STATUS_READY
    };

    update!(external_package {
        title: form.title,
        lesson_id: form.lesson_id,
        status,
    })
    .await?;

    inertia::flash("toast", "Package updated.")?;

    Ok(redirect!(index, &course))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    course: Course,
    external_package: ExternalPackage,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    ensure_belongs(&external_package, &course)?;

    let package_id = external_package.id;
    scorm::delete(external_package).await?;

    crate::actions::audit::log(
        course.organization_id,
        Some(user.id),
        "scorm.package_deleted",
        "external_package",
        package_id,
        serde_json::json!({ "course_id": course.id }),
    )
    .await?;

    inertia::flash("toast", "Package deleted.")?;

    Ok(redirect!(index, &course))
}

pub(crate) fn course_summary(course: &Course) -> serde_json::Value {
    serde_json::json!({ "id": course.id, "title": course.title, "slug": course.slug })
}

pub(crate) async fn course_lessons(course_id: i64) -> laravel::Result<Vec<LessonOption>> {
    db::query!(
        "SELECT l.id, l.title, s.title AS section_title
         FROM lessons l JOIN course_sections s ON s.id = l.section_id
         WHERE s.course_id = {course_id}
         ORDER BY s.position, s.id, l.position, l.id"
    )
    .select_as::<LessonOption>()
    .await
}

async fn ensure_lesson(course_id: i64, lesson_id: i64) -> laravel::Result<()> {
    let belongs = db::query!(
        "SELECT COUNT(*) FROM lessons l JOIN course_sections s ON s.id = l.section_id
         WHERE l.id = {lesson_id} AND s.course_id = {course_id}"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0)
        > 0;

    if !belongs {
        invalid!(lesson_id => "Choose a lesson from this course.");
    }

    Ok(())
}
