use std::collections::BTreeMap;
use std::path::Path;

use laravel::db;
use laravel::model::create;
use laravel::storage::{self, Disk};
use laravel::time::ToSpan;
use serde::Serialize;
use serde_json::json;

use crate::actions::completion_hook;
use crate::actions::events::{self, NewEvent};
use crate::models::{Course, Enrollment, ExternalPackage, ExternalPackageAttempt, ExternalPackageSession, User};
use crate::support::scorm::{self, PreparedPackage};
use crate::support::storage::SCORM;

pub const STATUS_READY: &str = "ready";
pub const STATUS_DISABLED: &str = "disabled";

/// The private disk extracted packages live on; assets are only ever served through
/// token-checked routes.
pub fn disk() -> laravel::Result<Disk> {
    storage::disk(SCORM)
}

/// Validates a SCORM ZIP on local disk, extracts it to the private SCORM disk, and registers it.
/// The archive is read from `zip_path` entry by entry and never held in memory.
pub async fn import(
    course: &Course,
    uploader: &User,
    title: Option<String>,
    lesson_id: Option<i64>,
    zip_path: &Path,
) -> laravel::Result<Result<ExternalPackage, String>> {
    let staging = tempfile::tempdir()?;
    let (zip_path, staging_path) = (zip_path.to_path_buf(), staging.path().to_path_buf());

    let prepared = laravel::task::spawn_blocking(move || -> Result<PreparedPackage, String> {
        let file =
            std::fs::File::open(&zip_path).map_err(|_| "The upload is not a readable ZIP archive.".to_string())?;
        scorm::prepare(std::io::BufReader::new(file), &staging_path)
    })
    .await?;
    let prepared = match prepared {
        Ok(prepared) => prepared,
        Err(message) => return Ok(Err(message)),
    };

    let storage_key = format!("scorm/{}", laravel::str::random(32).to_lowercase());
    let disk = disk()?;

    if let Err(error) = upload_assets(&disk, &storage_key, staging.path(), &prepared).await {
        let _ = disk.delete_directory(&storage_key).await;
        return Err(error);
    }

    let manifest = &prepared.manifest;
    let created = create!(ExternalPackage {
        organization_id: course.organization_id,
        course_id: course.id,
        lesson_id,
        uploaded_by_id: uploader.id,
        kind: "scorm_12",
        status: STATUS_READY,
        title: title.unwrap_or_else(|| manifest.title.clone()),
        identifier: manifest.identifier.clone(),
        version: manifest.version.clone(),
        storage_key: storage_key.clone(),
        launch_path: manifest.launch_path.clone(),
        manifest: serde_json::to_value(manifest)?,
        validation_log: format!("Imported {} files.", prepared.assets.len()),
    })
    .await;

    match created {
        Ok(package) => Ok(Ok(package)),
        Err(error) => {
            let _ = disk.delete_directory(&storage_key).await;
            Err(error)
        }
    }
}

async fn upload_assets(
    disk: &Disk,
    storage_key: &str,
    staging: &Path,
    prepared: &PreparedPackage,
) -> laravel::Result<()> {
    for path in &prepared.assets {
        let file = tokio::fs::File::open(staging.join(path)).await?;
        disk.write_stream(&asset_key(storage_key, path), tokio_util::io::ReaderStream::new(file))
            .await?;
    }

    Ok(())
}

/// The disk path of a package asset; `path` must already be normalised by `scorm::asset_path`.
pub fn asset_key(storage_key: &str, path: &str) -> String {
    format!("{storage_key}/{path}")
}

pub async fn delete(package: ExternalPackage) -> laravel::Result<()> {
    let storage_key = package.storage_key.clone();
    package.delete().await?;

    if let Some(key) = storage_key.filter(|key| key.starts_with("scorm/") && scorm::asset_path(key).is_ok()) {
        disk()?.delete_directory(&key).await?;
    }

    Ok(())
}

/// Whether a learner may currently run a package: it is ready and they hold an active enrolment.
pub async fn learner_can_run(user_id: i64, package: &ExternalPackage) -> laravel::Result<bool> {
    Ok(package.status == STATUS_READY
        && package.storage_key.is_some()
        && package.launch_path.is_some()
        && Enrollment::has_access(user_id, package.course_id).await?)
}

pub struct Launch {
    pub token: String,
    pub session: ExternalPackageSession,
}

/// Starts a fresh runtime session, superseding any earlier launch of this package by the learner.
pub async fn launch(user: &User, package: &ExternalPackage) -> laravel::Result<Launch> {
    let attempt = ExternalPackageAttempt::first_or_create(
        ExternalPackageAttempt::external_package_id.eq(package.id) & ExternalPackageAttempt::user_id.eq(user.id),
        create!(ExternalPackageAttempt {
            course_id: package.course_id,
            completion_status: "not attempted",
            ..
        }),
    )
    .await?;

    ExternalPackageSession::query()
        .filter(ExternalPackageSession::external_package_attempt_id.eq(attempt.id))
        .delete()
        .await?;

    let token = laravel::str::random(64);
    let session = create!(ExternalPackageSession {
        external_package_attempt_id: attempt.id,
        token_hash: scorm::hash_token(&token),
        expires_at: (laravel::now() + scorm::SESSION_HOURS.hours()).timestamp(),
    })
    .await?;

    Ok(Launch { token, session })
}

/// A live runtime session resolved from its bearer token.
pub struct RuntimeSession {
    pub session: ExternalPackageSession,
    pub attempt: ExternalPackageAttempt,
    pub package: ExternalPackage,
}

pub enum SessionLookup {
    Found(Box<RuntimeSession>),
    Expired,
    Missing,
}

pub async fn find_session(token: &str) -> laravel::Result<SessionLookup> {
    if !scorm::is_token(token) {
        return Ok(SessionLookup::Missing);
    }

    let Some(session) = ExternalPackageSession::query()
        .filter(ExternalPackageSession::token_hash.eq(scorm::hash_token(token)))
        .first()
        .await?
    else {
        return Ok(SessionLookup::Missing);
    };

    if session.expires_at <= laravel::now().timestamp() {
        return Ok(SessionLookup::Expired);
    }

    let Some(attempt) = ExternalPackageAttempt::find(session.external_package_attempt_id).await? else {
        return Ok(SessionLookup::Missing);
    };
    let Some(package) = ExternalPackage::find(attempt.external_package_id).await? else {
        return Ok(SessionLookup::Missing);
    };

    Ok(SessionLookup::Found(Box::new(RuntimeSession {
        session,
        attempt,
        package,
    })))
}

/// The CMI data model the in-frame API adapter starts with, restoring any saved state.
pub fn initial_cmi(runtime: &RuntimeSession, learner: &User) -> BTreeMap<String, String> {
    let saved = saved_cmi(&runtime.attempt);
    let resumed = !saved.is_empty();
    let value = |key: &str, default: &str| saved.get(key).cloned().unwrap_or_else(|| default.to_string());
    let session_seconds = runtime.session.session_time_seconds;

    BTreeMap::from([
        ("cmi.core._children".into(), "student_id,student_name,lesson_location,credit,lesson_status,entry,score,total_time,lesson_mode,exit,session_time".into()),
        ("cmi.core.score._children".into(), "raw,min,max".into()),
        ("cmi.core.student_id".into(), learner.id.to_string()),
        ("cmi.core.student_name".into(), learner.name.clone()),
        ("cmi.core.lesson_status".into(), value("cmi.core.lesson_status", "not attempted")),
        ("cmi.core.lesson_location".into(), value("cmi.core.lesson_location", "")),
        ("cmi.core.score.raw".into(), value("cmi.core.score.raw", "")),
        ("cmi.core.score.min".into(), value("cmi.core.score.min", "0")),
        ("cmi.core.score.max".into(), value("cmi.core.score.max", "100")),
        ("cmi.core.session_time".into(), scorm::time_string(session_seconds)),
        ("cmi.core.total_time".into(), scorm::time_string(runtime.attempt.total_time_seconds - session_seconds)),
        ("cmi.core.exit".into(), String::new()),
        ("cmi.core.entry".into(), if resumed { "resume" } else { "ab-initio" }.into()),
        ("cmi.core.credit".into(), "credit".into()),
        ("cmi.core.lesson_mode".into(), "normal".into()),
        ("cmi.suspend_data".into(), value("cmi.suspend_data", "")),
        ("cmi.launch_data".into(), String::new()),
    ])
}

fn saved_cmi(attempt: &ExternalPackageAttempt) -> BTreeMap<String, String> {
    serde_json::from_value::<BTreeMap<String, String>>(attempt.cmi.clone())
        .map(|cmi| {
            cmi.into_iter()
                .filter(|(key, _)| scorm::WRITABLE_KEYS.contains(&key.as_str()))
                .collect()
        })
        .unwrap_or_default()
}

#[laravel::input]
pub struct Commit {
    pub sequence: i32,
    pub cmi: BTreeMap<String, String>,
    #[serde(default)]
    pub finish: bool,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CommitOutcome {
    Saved,
    Stale,
}

/// Persists a CMI snapshot. Sequence numbers must increase, so replayed or reordered commits never
/// overwrite newer progress, and time only ever moves forward within a session.
pub async fn commit(runtime: RuntimeSession, commit: Commit) -> laravel::Result<Result<CommitOutcome, String>> {
    if !(1..=1_000_000).contains(&commit.sequence) {
        return Ok(Err("Invalid commit sequence.".into()));
    }

    if let Err(message) = scorm::validate_cmi(&commit.cmi) {
        return Ok(Err(message));
    }

    let RuntimeSession {
        session,
        attempt,
        package,
    } = runtime;
    let mut cmi = saved_cmi(&attempt);
    cmi.extend(commit.cmi);

    if let Err(message) = scorm::validate_cmi(&cmi) {
        return Ok(Err(message));
    }

    let reported = cmi
        .get("cmi.core.session_time")
        .and_then(|value| scorm::time_seconds(value))
        .unwrap_or(session.session_time_seconds);
    let session_seconds = reported.max(session.session_time_seconds);
    let added_seconds = session_seconds - session.session_time_seconds;
    let status = cmi
        .get("cmi.core.lesson_status")
        .cloned()
        .unwrap_or_else(|| attempt.completion_status.clone());
    let success_status = match status.as_str() {
        "passed" => Some("passed"),
        "failed" => Some("failed"),
        _ => None,
    };
    let (score_raw, score_scaled) = scores(&cmi);
    let suspend_data = cmi.get("cmi.suspend_data").cloned();
    let lesson_location = cmi.get("cmi.core.lesson_location").cloned();
    let cmi_json = serde_json::to_value(&cmi)?;
    let was_complete = attempt.is_complete();
    let is_complete = matches!(status.as_str(), "completed" | "passed");
    let (session_id, attempt_id, sequence) = (session.id, attempt.id, commit.sequence);

    let saved = db::transaction(async |tx| {
        let advanced = db::query!(
            tx,
            "UPDATE external_package_sessions SET sequence = {sequence}, session_time_seconds = {session_seconds}
             WHERE id = {session_id} AND sequence < {sequence}"
        )
        .update()
        .await?;

        if advanced == 0 {
            return Ok(false);
        }

        let now = laravel::now().timestamp();
        db::query!(
            tx,
            "UPDATE external_package_attempts
             SET completion_status = {status}, success_status = {success_status}, score_raw = {score_raw},
                 score_scaled = {score_scaled}, total_time_seconds = total_time_seconds + {added_seconds},
                 suspend_data = {suspend_data}, lesson_location = {lesson_location}, cmi = {cmi_json}, updated_at = {now}
             WHERE id = {attempt_id}"
        )
        .update()
        .await?;

        Ok(true)
    })
    .await?;

    if !saved {
        return Ok(Ok(CommitOutcome::Stale));
    }

    if is_complete != was_complete {
        sync_lesson_completion(&package, attempt.user_id, is_complete).await?;
        completion_hook::course_progress_changed(attempt.user_id, package.course_id).await?;
    }

    Ok(Ok(CommitOutcome::Saved))
}

fn scores(cmi: &BTreeMap<String, String>) -> (Option<f64>, Option<f64>) {
    let number = |key: &str| {
        cmi.get(key)
            .filter(|value| !value.is_empty())
            .and_then(|value| value.parse::<f64>().ok())
    };
    let raw = number("cmi.core.score.raw");
    let (min, max) = (
        number("cmi.core.score.min").unwrap_or(0.0),
        number("cmi.core.score.max").unwrap_or(100.0),
    );
    let scaled = raw.filter(|_| max > min).map(|raw| (raw - min) / (max - min));

    (raw, scaled)
}

/// A lesson with packages is complete only once every ready package on it reports completion.
async fn sync_lesson_completion(package: &ExternalPackage, user_id: i64, completed: bool) -> laravel::Result<()> {
    let Some(lesson_id) = package.lesson_id else {
        return Ok(());
    };

    let now = laravel::now().timestamp();

    if !completed {
        db::query!(
            "UPDATE lesson_progress SET completed_at = NULL WHERE user_id = {user_id} AND lesson_id = {lesson_id}"
        )
        .update()
        .await?;
        return Ok(());
    }

    let pending = db::query!(
        "SELECT COUNT(*) FROM external_packages p
         WHERE p.lesson_id = {lesson_id} AND p.status = 'ready'
           AND NOT EXISTS (
               SELECT 1 FROM external_package_attempts a
               WHERE a.external_package_id = p.id AND a.user_id = {user_id}
                 AND a.completion_status IN ('completed', 'passed')
           )"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);

    if pending > 0 {
        return Ok(());
    }

    db::query!(
        "INSERT INTO lesson_progress (user_id, lesson_id, completed_at, last_seen_at)
         VALUES ({user_id}, {lesson_id}, {now}, {now})
         ON CONFLICT (user_id, lesson_id) DO UPDATE SET completed_at = COALESCE(lesson_progress.completed_at, EXCLUDED.completed_at), last_seen_at = EXCLUDED.last_seen_at"
    )
    .statement()
    .await?;

    events::record(NewEvent {
        kind: "lesson.completed",
        organization_id: package.organization_id,
        user_id: Some(user_id),
        course_id: Some(package.course_id),
        payload: json!({ "lesson_id": lesson_id, "source": "scorm", "package_id": package.id }),
        idempotency_key: Some(format!("lesson.completed:{user_id}:{lesson_id}")),
    })
    .await
}
