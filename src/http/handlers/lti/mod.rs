pub mod authorizations;
pub mod deep_links;
pub mod grade_services;
pub mod jwks;
pub mod launches;
pub mod links;
pub mod memberships;
pub mod platform_keys;
pub mod tokens;
pub mod tools;

use laravel::prelude::*;
use laravel::view::View;
use serde::Serialize;

use crate::actions::lti;
use crate::models::{Course, LtiTool};
use crate::support::developer::api::ApiError;

#[derive(Serialize)]
struct Field {
    name: &'static str,
    value: String,
}

/// An auto-submitting form, the LTI way of moving a signed message between browser windows.
fn form_post(action: &str, fields: Vec<(&'static str, String)>, message: &str) -> View {
    let fields: Vec<Field> = fields.into_iter().map(|(name, value)| Field { name, value }).collect();

    view(
        "lti.form-post",
        data! { title => "Launching…", action, fields, message },
    )
    .with_headers([("cache-control", "no-store"), ("referrer-policy", "no-referrer")])
}

/// Authenticates an LTI service call by bearer token, requiring any one of `scopes`, and checks
/// the tool is placed in the course.
async fn service_client(request: &Request, course: &Course, scopes: &[&str]) -> Result<LtiTool, ApiError> {
    let bearer = request
        .bearer_token()
        .ok_or_else(|| ApiError::unauthenticated("A bearer access token is required."))?;
    let (tool, token) = lti::access_token(bearer)
        .await?
        .ok_or_else(|| ApiError::unauthenticated("The access token is invalid or expired."))?;
    if !scopes.iter().any(|scope| token.allows(scope)) {
        return Err(ApiError::forbidden(format!(
            "This token lacks the {} scope.",
            scopes[0]
        )));
    }
    if !lti::tool_serves(&tool, course).await? {
        return Err(ApiError::not_found("Context"));
    }

    Ok(tool)
}
