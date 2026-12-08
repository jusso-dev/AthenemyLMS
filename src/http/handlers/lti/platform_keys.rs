use laravel::prelude::*;
use serde_json::json;

use crate::actions::{audit, lti};
use crate::models::{AdminPolicy, User};

/// Site admins rotate the platform signing key; the old key stays published for a day.
pub async fn store(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    user.authorize(AdminPolicy::administer, ()).await?;
    let key = lti::rotate().await?;
    audit::log(
        None,
        Some(user.id),
        "lti.key_rotated",
        "lti_platform_key",
        key.id,
        json!({ "kid": key.kid }),
    )
    .await?;

    Ok(Redirect::to("/dashboard/admin/lti-tools").with("status", "Platform key rotated."))
}
