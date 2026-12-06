use laravel::prelude::*;
use serde_json::json;

use crate::actions::scorm::{self, SessionLookup};
use crate::models::User;
use crate::support::scorm as package;

/// Serves a package asset to the sandboxed player frame. The token in the URL is the only
/// credential: the opaque-origin frame never carries the learner's cookies.
pub async fn show(Params((token, path)): Params<(String, String)>, request: Request) -> laravel::Result<Response> {
    let Ok(asset) = package::asset_path(&path) else {
        return Ok(unavailable());
    };

    let SessionLookup::Found(runtime) = scorm::find_session(&token).await? else {
        return Ok(unavailable());
    };

    if !scorm::learner_can_run(runtime.attempt.user_id, &runtime.package).await? {
        return Ok(unavailable());
    }

    let Some(storage_key) = runtime.package.storage_key.clone() else {
        return Ok(unavailable());
    };
    let Ok(bytes) = tokio::fs::read(scorm::package_directory(&storage_key).join(&asset)).await else {
        return Ok(unavailable());
    };

    let origin = request.origin();
    let base = format!("{origin}/scorm/content/{token}/");
    let content_type = package::content_type(&asset);
    let body = if content_type.starts_with("text/html") {
        let learner = User::find_or_fail(runtime.attempt.user_id).await?;
        let config = json!({
            "channel": token,
            "sequence": runtime.session.sequence,
            "parentOrigin": origin,
            "cmi": scorm::initial_cmi(&runtime, &learner),
        });
        package::inject_bootstrap(&String::from_utf8_lossy(&bytes), &config).into_bytes()
    } else {
        bytes
    };

    Ok(body
        .with_headers([
            ("content-type", content_type.as_str()),
            (
                "content-security-policy",
                package::content_security_policy(&base).as_str(),
            ),
        ])
        .with_headers(asset_headers()))
}

fn unavailable() -> Response {
    (
        StatusCode::NOT_FOUND,
        "This package asset is unavailable. Reload the player or contact your instructor.",
    )
        .with_headers(asset_headers())
}

fn asset_headers() -> [(&'static str, &'static str); 5] {
    [
        ("cache-control", "private, no-store, max-age=0"),
        ("referrer-policy", "no-referrer"),
        ("x-content-type-options", "nosniff"),
        ("cross-origin-resource-policy", "cross-origin"),
        (
            "permissions-policy",
            "camera=(), microphone=(), geolocation=(), payment=()",
        ),
    ]
}
