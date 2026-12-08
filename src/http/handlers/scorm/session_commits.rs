use laravel::prelude::*;
use serde_json::json;

use crate::actions::scorm::{self, Commit, CommitOutcome, SessionLookup};
use crate::models::User;

/// Saves a CMI snapshot sent by the player for the learner's current runtime session.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(token): Params<String>,
    request: Request,
) -> laravel::Result<Response> {
    let runtime = match scorm::find_session(&token).await? {
        SessionLookup::Found(runtime) if runtime.attempt.user_id == user.id => *runtime,
        SessionLookup::Expired => {
            return Ok(reply(
                StatusCode::GONE,
                "This launch session has expired. Relaunch the package.",
            ));
        }
        _ => return Err(laravel::abort(404)),
    };

    if !scorm::learner_can_run(user.id, &runtime.package).await? {
        return Ok(reply(
            StatusCode::FORBIDDEN,
            "You no longer have access to this package.",
        ));
    }

    // SCORM values such as `cmi.core.exit = ""` are meaningful, so read the raw body instead of the
    // normalised input, which would turn empty strings into nulls...
    let body = request.content().or_abort(400)?;
    let Ok(commit) = serde_json::from_slice::<Commit>(body) else {
        return Ok(reply(
            StatusCode::UNPROCESSABLE_ENTITY,
            "The commit payload is malformed.",
        ));
    };

    Ok(match scorm::commit(runtime, commit).await? {
        Ok(CommitOutcome::Saved) => Json(json!({ "saved": true })).into_response(),
        Ok(CommitOutcome::Stale) => reply(StatusCode::CONFLICT, "A newer commit was already saved."),
        Err(message) => reply(StatusCode::UNPROCESSABLE_ENTITY, &message),
    })
}

fn reply(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({ "saved": false, "message": message }))).into_response()
}
