//! H5P: uploaded `.h5p` packages extracted to private storage, played by the vendored
//! h5p-standalone player in a sandboxed frame, with xAPI statements recorded as grade and completion.

use std::path::Path;

use laravel::db;
use laravel::model::{create, update};
use laravel::storage::{self, Disk};
use laravel::time::ToSpan;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::record_event;
use crate::models::{CollaborativeActivity, Course, H5pAttempt, H5pSession, User};
use crate::support::h5p::{self as package, PreparedPackage};
use crate::support::scorm::{hash_token, is_token};
use crate::support::storage::SCORM;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub storage_key: Option<String>,
    pub main_library: Option<String>,
    pub package_title: Option<String>,
    pub file_count: usize,
    /// Percentage needed to pass when the content reports a score.
    pub pass_mark: Option<f64>,
}

/// Packages share the private SCORM disk; keys start with `h5p/` so the two never collide.
pub fn disk() -> laravel::Result<Disk> {
    storage::disk(SCORM)
}

/// Validates and stores an uploaded package, replacing the activity's previous one.
pub async fn import(activity: &mut CollaborativeActivity, zip_path: &Path) -> laravel::Result<Result<(), String>> {
    let staging = tempfile::tempdir()?;
    let (zip_path, staging_path) = (zip_path.to_path_buf(), staging.path().to_path_buf());
    let prepared = laravel::task::spawn_blocking(move || -> Result<PreparedPackage, String> {
        let file = std::fs::File::open(&zip_path).map_err(|_| "The upload is not a readable .h5p file.".to_string())?;
        package::prepare(std::io::BufReader::new(file), &staging_path)
    })
    .await?;
    let prepared = match prepared {
        Ok(prepared) => prepared,
        Err(message) => return Ok(Err(message)),
    };

    let storage_key = format!("h5p/{}", laravel::str::random(32).to_lowercase());
    let disk = disk()?;
    for path in &prepared.assets {
        let file = tokio::fs::File::open(staging.path().join(path)).await?;
        if let Err(error) = disk
            .write_stream(
                &format!("{storage_key}/{path}"),
                tokio_util::io::ReaderStream::new(file),
            )
            .await
        {
            let _ = disk.delete_directory(&storage_key).await;
            return Err(error);
        }
    }

    let mut settings: Settings = activity.config();
    let previous = settings.storage_key.replace(storage_key);
    settings.main_library = Some(prepared.manifest.main_library.clone());
    settings.package_title = Some(prepared.manifest.title.clone()).filter(|title| !title.is_empty());
    settings.file_count = prepared.assets.len();
    let value = CollaborativeActivity::with_settings(&settings);
    update!(activity { settings: value }).await?;

    if let Some(previous) = previous.filter(|key| key.starts_with("h5p/")) {
        let _ = disk.delete_directory(&previous).await;
    }
    Ok(Ok(()))
}

pub fn is_ready(activity: &CollaborativeActivity) -> bool {
    activity.config::<Settings>().storage_key.is_some()
}

pub struct Launch {
    pub token: String,
}

/// Starts a player session for the learner (or staff preview); older sessions for the same
/// learner and activity stop working.
pub async fn launch(activity: &CollaborativeActivity, user: &User) -> laravel::Result<Launch> {
    H5pSession::query()
        .filter(H5pSession::activity_id.eq(activity.id) & H5pSession::user_id.eq(user.id))
        .delete()
        .await?;
    let token = laravel::str::random(64);
    create!(H5pSession {
        activity_id: activity.id,
        user_id: user.id,
        token_hash: hash_token(&token),
        expires_at: (laravel::now() + package::SESSION_HOURS.hours()).timestamp(),
    })
    .await?;
    Ok(Launch { token })
}

pub async fn find_session(token: &str) -> laravel::Result<Option<(H5pSession, CollaborativeActivity)>> {
    if !is_token(token) {
        return Ok(None);
    }
    let Some(session) = H5pSession::query()
        .filter(H5pSession::token_hash.eq(hash_token(token)))
        .first()
        .await?
    else {
        return Ok(None);
    };
    if session.expires_at <= laravel::now().timestamp() {
        return Ok(None);
    }
    let Some(activity) = CollaborativeActivity::find(session.activity_id).await? else {
        return Ok(None);
    };
    Ok(Some((session, activity)))
}

/// Records one xAPI statement from the player: counts it, keeps the best score, marks completion
/// and success, then updates the gradebook and completion.
pub async fn record_statement(
    course: &Course,
    activity: &CollaborativeActivity,
    user: &User,
    statement: &serde_json::Value,
) -> laravel::Result<bool> {
    let Some(read) = package::read_statement(statement) else {
        return Ok(false);
    };
    let settings: Settings = activity.config();
    let (activity_id, user_id, now) = (activity.id, user.id, laravel::now().timestamp());
    db::query!(
        "INSERT INTO h5p_attempts (activity_id, user_id, created_at, updated_at)
         VALUES ({activity_id}, {user_id}, {now}, {now})
         ON CONFLICT (activity_id, user_id) DO NOTHING"
    )
    .statement()
    .await?;
    let mut attempt = H5pAttempt::query()
        .filter(H5pAttempt::activity_id.eq(activity.id) & H5pAttempt::user_id.eq(user.id))
        .first_or_fail()
        .await?;

    let newly_completed = read.completed && !attempt.completed;
    let better = read
        .scaled
        .is_some_and(|scaled| attempt.scaled.is_none_or(|best| scaled > best));
    let success = match (read.success, settings.pass_mark, read.scaled) {
        (_, Some(mark), Some(scaled)) => Some(scaled * 100.0 >= mark),
        (Some(success), _, _) => Some(success),
        _ => None,
    };
    let statements = attempt.statements + 1;
    let completed = attempt.completed || read.completed;
    let completed_at = attempt.completed_at.or(read.completed.then_some(now));
    let (score, max_score, scaled) = if better {
        (read.raw, read.max, read.scaled)
    } else {
        (attempt.score, attempt.max_score, attempt.scaled)
    };
    let success = if better || attempt.success.is_none() {
        success.or(attempt.success)
    } else {
        attempt.success
    };
    update!(attempt {
        statements,
        completed,
        completed_at,
        score,
        max_score,
        scaled,
        success,
    })
    .await?;

    if better {
        super::record_grade(
            activity.assessment_id,
            user.id,
            attempt.scaled.map(|scaled| scaled * 100.0),
        )
        .await?;
    }
    if newly_completed {
        record_event(
            "h5p.completed",
            course,
            activity,
            Some(user.id),
            json!({ "score": attempt.scaled.map(|scaled| (scaled * 1000.0).round() / 10.0), "success": attempt.success }),
            format!("{}:{}", activity.id, user.id),
        )
        .await?;
    }
    if newly_completed || better {
        super::progress_changed(user.id, course).await?;
    }
    Ok(true)
}

pub async fn delete_files(activity: &CollaborativeActivity) -> laravel::Result<()> {
    if let Some(key) = activity
        .config::<Settings>()
        .storage_key
        .filter(|key| key.starts_with("h5p/"))
    {
        disk()?.delete_directory(&key).await?;
    }
    Ok(())
}
