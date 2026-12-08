//! Playing H5P content. The learner page starts a session; the player document, the package's
//! files and the player's own scripts are served from token-scoped URLs into an opaque-origin
//! sandbox (like SCORM), and xAPI statements come back through the parent page.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use super::frame;
use crate::actions::collaboration::{self, activity_ref, course_ref, h5p};
use crate::models::{CollaborativeActivity, Course, H5pAttempt, User};
use crate::support::h5p as package;
use crate::support::scorm::{asset_path, content_type};

pub async fn show(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
) -> laravel::Result<Page> {
    let (activity, viewer) = collaboration::open(user, &course, "h5p", collaborative_activity, true).await?;
    let attempt = H5pAttempt::query()
        .filter(H5pAttempt::activity_id.eq(activity.id) & H5pAttempt::user_id.eq(viewer.id()))
        .first()
        .await?;
    let settings: h5p::Settings = activity.config();

    Ok(inertia::render(
        "collaboration/H5p",
        props! {
            course => course_ref(&course),
            activity => activity_ref(&course, &activity),
            ready => settings.storage_key.is_some(),
            attempt => attempt.map(|attempt| json!({
                "completed": attempt.completed,
                "score": attempt.scaled.map(|scaled| (scaled * 1000.0).round() / 10.0),
                "success": attempt.success,
            })),
            launch_url => format!("{}/sessions", collaboration::learner_url(&course, &activity)),
            frame => frame(&course, &viewer).await?,
        },
    ))
}

/// Starts a player session and returns the sandboxed player URL.
pub async fn launch(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
) -> laravel::Result<Json<Value>> {
    let (activity, viewer) = collaboration::open(user, &course, "h5p", collaborative_activity, false).await?;
    laravel::abort_unless(h5p::is_ready(&activity), 404)?;
    let launch = h5p::launch(&activity, &viewer.user).await?;
    Ok(Json(json!({
        "token": launch.token,
        "player_url": format!("/h5p/play/{}/index.html", launch.token),
        "statement_url": format!("{}/statements", collaboration::learner_url(&course, &activity)),
    })))
}

/// The player document and the package's files, by session token. The frame is sandboxed without
/// same-origin, so it never sees the learner's cookies; the token is its only credential.
pub async fn content(Params((token, path)): Params<(String, String)>, request: Request) -> laravel::Result<Response> {
    let Some((_, activity)) = h5p::find_session(&token).await? else {
        return Ok(unavailable());
    };
    let settings: h5p::Settings = activity.config();
    let Some(storage_key) = settings.storage_key.filter(|key| key.starts_with("h5p/")) else {
        return Ok(unavailable());
    };
    let origin = request.origin();
    let content_base = format!("{origin}/h5p/play/{token}/");
    let player_base = format!("{origin}/h5p/player/");
    let csp = package::content_security_policy(&content_base, &player_base);

    if path == "index.html" {
        let html = package::player_html(&json!({
            "channel": token,
            "parentOrigin": origin,
            "content": format!("{content_base}package"),
            "player": player_base,
            "title": activity.title,
        }));
        return Ok(html
            .into_bytes()
            .with_headers([
                ("content-type", "text/html; charset=utf-8"),
                ("content-security-policy", csp.as_str()),
            ])
            .with_headers(asset_headers()));
    }

    let Some(relative) = path.strip_prefix("package/") else {
        return Ok(unavailable());
    };
    let Ok(asset) = asset_path(relative) else {
        return Ok(unavailable());
    };
    let key = format!("{storage_key}/{asset}");
    let disk = h5p::disk()?;
    if !disk.exists(&key).await? {
        return Ok(unavailable());
    }
    let mime = content_type(&asset);
    let mime = if mime.starts_with("text/html") {
        "text/plain; charset=utf-8".to_owned()
    } else {
        mime
    };
    Ok(disk
        .response(&key)?
        .content_type(mime.as_str())
        .with_headers([("content-security-policy", csp.as_str())])
        .with_headers(asset_headers()))
}

/// The vendored h5p-standalone player files. Public, static and cacheable, but served with CORS
/// so the opaque-origin sandbox may load them.
pub async fn player(Params(path): Params<String>) -> laravel::Result<Response> {
    let Ok(asset) = asset_path(&path) else {
        return Ok(unavailable());
    };
    let file = laravel::config()
        .app
        .public_path(format!("{}/{asset}", package::PLAYER_DIR));
    let Ok(bytes) = tokio::fs::read(&file).await else {
        return Ok(unavailable());
    };
    let mime = content_type(&asset);
    Ok(bytes.with_headers([
        ("content-type", mime.as_str()),
        ("cache-control", "public, max-age=86400"),
        ("access-control-allow-origin", "*"),
        ("x-content-type-options", "nosniff"),
        ("cross-origin-resource-policy", "cross-origin"),
    ]))
}

#[laravel::input]
#[validate(authenticated)]
pub struct StatementForm {
    #[validate(required)]
    pub token: String,
    pub statement: Value,
}

/// Records an xAPI statement the player relayed. The session token must belong to this learner
/// and activity, so one learner can't post scores for another.
pub async fn statement(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    Valid(input): Valid<StatementForm>,
) -> laravel::Result<Json<Value>> {
    let (activity, viewer) = collaboration::open(user, &course, "h5p", collaborative_activity, false).await?;
    let Some((session, session_activity)) = h5p::find_session(&input.token).await? else {
        laravel::abort!(410, "This H5P session expired. Reload the page.");
    };
    laravel::abort_unless(
        session.user_id == viewer.id() && session_activity.id == activity.id,
        403,
    )?;
    let recorded = if viewer.enrolled {
        h5p::record_statement(&course, &activity, &viewer.user, &input.statement).await?
    } else {
        false
    };
    Ok(Json(json!({ "recorded": recorded })))
}

fn unavailable() -> Response {
    (
        StatusCode::NOT_FOUND,
        "This H5P file is unavailable. Reload the activity.",
    )
        .with_headers(asset_headers())
}

fn asset_headers() -> [(&'static str, &'static str); 5] {
    [
        ("cache-control", "private, no-store, max-age=0"),
        ("referrer-policy", "no-referrer"),
        ("x-content-type-options", "nosniff"),
        ("cross-origin-resource-policy", "cross-origin"),
        ("access-control-allow-origin", "*"),
    ]
}
