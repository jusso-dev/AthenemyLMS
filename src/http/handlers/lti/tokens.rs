use laravel::prelude::*;
use serde_json::json;

use crate::actions::lti;

#[laravel::input]
#[validate(anyone)]
pub struct TokenRequest {
    #[validate(required)]
    grant_type: String,
    #[validate(required)]
    client_assertion_type: String,
    #[validate(required, max_length(8192))]
    client_assertion: String,
    #[validate(required, max_length(2048))]
    scope: String,
}

/// OAuth 2.0 client-credentials grant, authenticated by the tool's signed JWT assertion.
pub async fn store(Valid(form): Valid<TokenRequest>) -> laravel::Result<Response> {
    if form.grant_type != "client_credentials"
        || form.client_assertion_type != "urn:ietf:params:oauth:client-assertion-type:jwt-bearer"
    {
        return Ok((
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "unsupported_grant_type" })),
        )
            .into_response());
    }

    let (token, scopes) = lti::issue_access_token(&form.client_assertion, &form.scope).await?;

    Ok(Json(json!({
        "access_token": token,
        "token_type": "Bearer",
        "expires_in": 3600,
        "scope": scopes.join(" "),
    }))
    .with_header("cache-control", "no-store")
    .into_response())
}
