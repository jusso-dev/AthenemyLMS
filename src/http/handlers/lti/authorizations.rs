use laravel::prelude::*;
use laravel::view::View;

use super::form_post;
use crate::actions::lti::{self, AuthRequest};
use crate::models::User;

#[laravel::query]
pub struct AuthorizationQuery {
    #[serde(default)]
    client_id: String,
    #[serde(default)]
    login_hint: String,
    #[serde(default)]
    lti_message_hint: String,
    #[serde(default)]
    nonce: String,
    #[serde(default)]
    redirect_uri: String,
    state: Option<String>,
    #[serde(default)]
    response_type: String,
    #[serde(default)]
    scope: String,
    #[serde(default)]
    response_mode: String,
    prompt: Option<String>,
}

/// The OIDC authentication endpoint a tool redirects the browser to; answers with a form that
/// posts the signed id_token to the tool's redirect URI.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<AuthorizationQuery>,
) -> laravel::Result<View> {
    let result = lti::authorize(
        &user,
        AuthRequest {
            client_id: &query.client_id,
            login_hint: &query.login_hint,
            lti_message_hint: &query.lti_message_hint,
            nonce: &query.nonce,
            redirect_uri: &query.redirect_uri,
            state: query.state.as_deref(),
            response_type: &query.response_type,
            scope: &query.scope,
            response_mode: &query.response_mode,
            prompt: query.prompt.as_deref(),
        },
    )
    .await;

    match result {
        Ok(form) => {
            let mut fields = vec![("id_token", form.id_token)];
            if let Some(state) = form.state {
                fields.push(("state", state));
            }
            Ok(form_post(&form.action, fields, "Opening the external tool…"))
        }
        Err(error) => {
            laravel::abort!(400, "The LTI launch couldn't be completed ({error}).");
        }
    }
}
