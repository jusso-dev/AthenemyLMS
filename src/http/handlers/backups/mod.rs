use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::storage;
use laravel::validation::invalid;
use serde_json::json;

use crate::actions::{audit, authoring, backups};
use crate::jobs::platform_admin::RunCourseBackup;
use crate::models::{Course, CourseAuthoringPolicy, CourseBackup, CoursePolicy, User};
use crate::support::storage::private;

/// Courses a user may back up: managed courses where they hold `courses.backup` (or teach).
async fn authorize_backup(user: &User, course: &Course) -> laravel::Result<()> {
    user.authorize(CourseAuthoringPolicy::manage, course).await?;
    if user.is_admin() || course.instructor_id == user.id {
        return Ok(());
    }
    let allowed = match course.organization_id {
        Some(id) => crate::models::OrganizationMembership::has_capability(id, user.id, "courses.backup").await?,
        None => false,
    };
    laravel::abort_unless(allowed, 403)
}

pub async fn index(Authenticated(user): Authenticated<User>, course: Course) -> laravel::Result<Page> {
    authorize_backup(&user, &course).await?;
    let backups = CourseBackup::query()
        .filter(CourseBackup::course_id.eq(course.id))
        .order_by(CourseBackup::id.desc())
        .limit(20)
        .get()
        .await?;

    Ok(inertia::render(
        "backups/Index",
        props! {
            course => json!({ "id": course.id, "title": course.title, "slug": course.slug }),
            backups,
            format => format!("{}.v{}", backups::FORMAT, backups::VERSION),
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewBackup {
    #[serde(default)]
    include_user_data: bool,
}

/// Builds a backup inline for small courses, on the queue otherwise; either way the archive is
/// listed on the backups page once ready.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Valid(form): Valid<NewBackup>,
) -> laravel::Result<Redirect> {
    authorize_backup(&user, &course).await?;
    let backup = create!(CourseBackup {
        course_id: course.id,
        user_id: user.id,
        kind: "backup",
        include_user_data: form.include_user_data,
        filename: format!(
            "{}-{}.athenemy-backup.zip",
            course.slug,
            laravel::now().timestamp().strftime("%Y%m%d-%H%M")
        ),
    })
    .await?;
    audit::log(
        course.organization_id,
        Some(user.id),
        "course.backup_requested",
        "course",
        course.id,
        json!({ "backup_id": backup.id, "include_user_data": form.include_user_data }),
    )
    .await?;
    RunCourseBackup { backup_id: backup.id }.dispatch().await?;

    Ok(Redirect::to(format!("/dashboard/courses/{}/backups", course.slug)).with("status", "Backup started."))
}

pub async fn show(Authenticated(user): Authenticated<User>, course_backup: CourseBackup) -> laravel::Result<Response> {
    let course = Course::find(course_backup.course_id.unwrap_or_default())
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    authorize_backup(&user, &course).await?;
    let path = course_backup
        .storage_path
        .clone()
        .filter(|_| course_backup.kind == "backup");
    let Some(path) = path else {
        return Err(laravel::abort(404));
    };

    Ok(storage::disk(&private())?
        .download(&path)?
        .name(course_backup.filename.clone())
        .into_response())
}

/// The restore page: upload an Athenemy backup or a Moodle .mbz into a new or existing course.
pub async fn create(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(CourseAuthoringPolicy::create, ()).await?;
    let organizations = authoring::authorable_organizations(&user).await?;
    let courses: Vec<serde_json::Value> = Course::query()
        .order_by(Course::title)
        .limit(500)
        .get()
        .await?
        .into_iter()
        .filter(|course| course.instructor_id == user.id || user.is_admin())
        .map(|course| json!({ "id": course.id, "title": course.title }))
        .collect();
    let restores = CourseBackup::query()
        .filter(CourseBackup::user_id.eq(user.id) & CourseBackup::kind.ne("backup"))
        .order_by(CourseBackup::id.desc())
        .limit(10)
        .get()
        .await?;

    Ok(inertia::render(
        "backups/Restore",
        props! { organizations, courses, restores },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct RestoreBackup {
    #[validate(required, extensions("zip", "mbz"), max_kilobytes(512000))]
    file: UploadedFile,
    #[validate(required, one_of("new", "merge"))]
    target: String,
    course_id: Option<i64>,
    organization_id: Option<i64>,
    #[serde(default)]
    include_user_data: bool,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<RestoreBackup>,
) -> laravel::Result<Redirect> {
    user.authorize(CourseAuthoringPolicy::create, ()).await?;
    let merge_into = match (form.target.as_str(), form.course_id) {
        ("merge", Some(id)) => {
            let course = Course::find(id).await?.ok_or_else(|| laravel::abort(404))?;
            laravel::abort_unless(user.can(CoursePolicy::manage, &course).await?, 404)?;
            Some(course)
        }
        ("merge", None) => invalid!(course_id => "Choose the course to merge into."),
        _ => {
            authoring::ensure_can_author_for(&user, form.organization_id).await?;
            None
        }
    };

    let is_moodle = form.file.client_name().to_ascii_lowercase().ends_with(".mbz");
    let path = form.file.store("restores").disk(private()).await?;
    let backup = create!(CourseBackup {
        course_id: merge_into.as_ref().map(|course| course.id),
        user_id: user.id,
        kind: if is_moodle { "moodle" } else { "restore" },
        include_user_data: form.include_user_data && !is_moodle,
        filename: form.file.client_name(),
        storage_path: Some(path),
        report: json!({ "organization_id": form.organization_id }),
    })
    .await?;
    audit::log(
        form.organization_id,
        Some(user.id),
        "course.restore_requested",
        "course_backup",
        backup.id,
        json!({ "kind": backup.kind, "merge_into": backup.course_id }),
    )
    .await?;
    RunCourseBackup { backup_id: backup.id }.dispatch().await?;

    Ok(Redirect::to(format!("/dashboard/restores/{}", backup.id)).with("status", "Restore started."))
}

pub async fn restore_show(
    Authenticated(user): Authenticated<User>,
    course_backup: CourseBackup,
) -> laravel::Result<Page> {
    laravel::abort_unless(course_backup.user_id == user.id || user.is_admin(), 404)?;
    let course = match course_backup.course_id {
        Some(id) => Course::find(id)
            .await?
            .map(|course| json!({ "id": course.id, "title": course.title, "slug": course.slug })),
        None => None,
    };

    Ok(inertia::render(
        "backups/RestoreStatus",
        props! { restore => course_backup, course },
    ))
}
