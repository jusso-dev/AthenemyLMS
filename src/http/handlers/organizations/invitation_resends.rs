use laravel::prelude::*;
use serde_json::json;

use crate::actions::{audit, organizations};
use crate::models::{InvitationStatus, Organization, OrganizationInvitation, OrganizationPolicy, User};

pub async fn store(
    Authenticated(user): Authenticated<User>,
    invitation: OrganizationInvitation,
) -> laravel::Result<Redirect> {
    let organization = Organization::find_or_fail(invitation.organization_id).await?;
    OrganizationPolicy::require(&user, &organization, "members.manage").await?;

    if matches!(
        invitation.status,
        InvitationStatus::Accepted | InvitationStatus::Revoked
    ) {
        return Ok(Redirect::back().with("status", "Accepted or revoked invitations can't be resent."));
    }

    let invitation = organizations::resend(&organization, &user, invitation).await?;
    audit::log(
        Some(organization.id),
        Some(user.id),
        "invitation.resent",
        "organization_invitation",
        invitation.id,
        json!({ "email": invitation.email }),
    )
    .await?;

    Ok(Redirect::back().with("status", format!("Invitation resent to {}.", invitation.email)))
}
