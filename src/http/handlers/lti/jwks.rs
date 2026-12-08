use laravel::prelude::*;

use crate::actions::lti;

/// The platform's public keys, which tools use to verify launch tokens.
pub async fn show() -> laravel::Result<Response> {
    Ok(Json(lti::jwks().await?).with_header("cache-control", "public, max-age=300"))
}
