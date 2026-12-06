use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::actions::{invitations, organizations};
use crate::http::handlers::dashboard;
use crate::models::{Organization, OrganizationInvitation, OrganizationRole, User};

#[derive(Serialize)]
struct InvitationSummary {
    token: String,
    email: String,
    role: OrganizationRole,
    organization: String,
    expires_at: laravel::time::Timestamp,
    open: bool,
}

pub async fn show(auth: Auth<User>, Params(token): Params<String>) -> laravel::Result<Page> {
    let invitation = find(&token).await?;
    let organization = Organization::find_or_fail(invitation.organization_id).await?;
    let user = auth.user().await?;
    let email_matches = user
        .as_ref()
        .is_some_and(|user| user.email.eq_ignore_ascii_case(&invitation.email));
    let invitation = InvitationSummary {
        open: organizations::invitation_is_open(&invitation),
        token,
        email: invitation.email,
        role: invitation.role,
        organization: organization.name,
        expires_at: invitation.expires_at,
    };

    Ok(inertia::render(
        "organizations/AcceptInvitation",
        props! { invitation, email_matches },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(token): Params<String>,
) -> laravel::Result<Redirect> {
    let invitation = find(&token).await?;

    if !organizations::invitation_is_open(&invitation) {
        return Ok(Redirect::back().with("status", "This invitation is no longer available."));
    }
    if !user.email.eq_ignore_ascii_case(&invitation.email) {
        laravel::abort!(403, "This invitation was sent to a different email address.");
    }

    invitations::accept(invitation, &user).await?;

    Ok(redirect!(dashboard::show).with("status", "Welcome aboard! You've joined the organisation."))
}

async fn find(token: &str) -> laravel::Result<OrganizationInvitation> {
    OrganizationInvitation::query()
        .filter(OrganizationInvitation::token.eq(token))
        .first()
        .await?
        .or_abort(404)
}
