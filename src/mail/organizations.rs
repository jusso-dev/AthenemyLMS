use laravel::mail::Mailable;
use laravel::prelude::*;

use crate::http::handlers::organizations::invitations;
use crate::models::{Organization, OrganizationInvitation, OrganizationRole, User};

#[derive(Mailable)]
#[mail(
    subject = "You're invited to join {organization_name} on Athenemy",
    view = "mail.organization-invitation"
)]
pub struct OrganizationInvitationMail {
    pub organization_name: String,
    pub inviter_name: String,
    pub role: OrganizationRole,
    pub url: String,
    pub expires_on: String,
    pub token: String,
}

impl OrganizationInvitationMail {
    pub fn new(
        organization: &Organization,
        inviter: &User,
        invitation: &OrganizationInvitation,
    ) -> laravel::Result<Self> {
        Ok(Self {
            organization_name: organization.name.clone(),
            inviter_name: inviter.name.clone(),
            role: invitation.role,
            url: route!(invitations::show, invitation.token.as_str())?,
            expires_on: invitation.expires_at.format("%B %-d, %Y"),
            token: invitation.token.clone(),
        })
    }
}
