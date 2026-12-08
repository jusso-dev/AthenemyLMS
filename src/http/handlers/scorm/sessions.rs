use laravel::prelude::*;
use serde_json::{Value, json};

use super::ensure_belongs;
use crate::actions::scorm;
use crate::models::{Course, ExternalPackage, User};

/// Launches a package: starts a short-lived runtime session and returns its scoped content URL.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    external_package: ExternalPackage,
) -> laravel::Result<Json<Value>> {
    ensure_belongs(&external_package, &course)?;
    laravel::abort_unless(scorm::learner_can_run(user.id, &external_package).await?, 404)?;
    let _gate =
        crate::actions::activities::outline::authorize(&user, &course, "scorm", Some(external_package.id)).await?;

    let launch = scorm::launch(&user, &external_package).await?;
    let launch_path = external_package.launch_path.clone().unwrap_or_default();
    let (file, suffix) = match launch_path.find(['?', '#']) {
        Some(index) => launch_path.split_at(index),
        None => (launch_path.as_str(), ""),
    };
    let content_url = format!("/scorm/content/{}/{file}{suffix}", launch.token);

    Ok(Json(json!({
        "token": launch.token,
        "sequence": launch.session.sequence,
        "expires_at": launch.session.expires_at,
        "content_url": content_url,
        "commit_url": format!("/scorm/sessions/{}/commit", launch.token),
    })))
}
