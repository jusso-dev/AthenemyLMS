use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::actions::{audit, organizations};
use crate::http::handlers::organizations::{OrganizationScope, managed, members};
use crate::models::{
    InvitationStatus, Organization, OrganizationInvitation, OrganizationMembership, OrganizationPolicy,
    OrganizationRole, User,
};

#[laravel::input]
#[validate(authenticated)]
pub struct NewInvitation {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    email: String,
    role: OrganizationRole,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(scope): Query<OrganizationScope>,
) -> laravel::Result<Page> {
    let organization = managed(&user, scope.organization, "members.manage").await?;
    let invitations = OrganizationInvitation::query()
        .filter(OrganizationInvitation::organization_id.eq(organization.id))
        .latest(OrganizationInvitation::created_at)
        .order_by(OrganizationInvitation::id.desc())
        .limit(200)
        .get()
        .await?;
    let viewer_role = members::viewer_role(&user, &organization).await?;
    let expiry_days = organizations::INVITATION_DAYS;

    Ok(inertia::render(
        "organizations/Invitations",
        props! { organization, invitations, viewer_role, expiry_days },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    organization: Organization,
    Valid(form): Valid<NewInvitation>,
) -> laravel::Result<Redirect> {
    OrganizationPolicy::require(&user, &organization, "members.manage").await?;

    if form.role == OrganizationRole::Owner
        && !user.is_admin()
        && members::viewer_role(&user, &organization).await? != Some(OrganizationRole::Owner)
    {
        invalid!(role => "Only an owner can invite another owner.");
    }
    if form.role == OrganizationRole::Admin && !members::acts_as_admin(&user, &organization).await? {
        invalid!(role => "Only owners and admins can invite an admin.");
    }
    if is_member(&organization, &form.email).await? {
        invalid!(email => "That person is already a member of this organisation.");
    }
    if has_open_invitation(&organization, &form.email).await? {
        invalid!(email => "An invitation is already pending for that email. Resend it instead.");
    }

    let invitation = organizations::invite(&organization, &user, &form.email, form.role).await?;
    audit::log(
        Some(organization.id),
        Some(user.id),
        "invitation.created",
        "organization_invitation",
        invitation.id,
        json!({ "email": invitation.email, "role": invitation.role }),
    )
    .await?;

    Ok(Redirect::back().with("status", format!("Invitation sent to {}.", invitation.email)))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    mut invitation: OrganizationInvitation,
) -> laravel::Result<Redirect> {
    let organization = Organization::find_or_fail(invitation.organization_id).await?;
    OrganizationPolicy::require(&user, &organization, "members.manage").await?;

    if invitation.status != InvitationStatus::Pending {
        return Ok(Redirect::back().with("status", "Only pending invitations can be revoked."));
    }

    update!(invitation {
        status: InvitationStatus::Revoked
    })
    .await?;
    audit::log(
        Some(organization.id),
        Some(user.id),
        "invitation.revoked",
        "organization_invitation",
        invitation.id,
        json!({ "email": invitation.email }),
    )
    .await?;

    Ok(Redirect::back().with("status", "Invitation revoked."))
}

async fn is_member(organization: &Organization, email: &str) -> laravel::Result<bool> {
    let Some(user) = User::query().filter(User::email.eq(email)).first().await? else {
        return Ok(false);
    };

    Ok(OrganizationMembership::find_for(organization.id, user.id)
        .await?
        .is_some())
}

async fn has_open_invitation(organization: &Organization, email: &str) -> laravel::Result<bool> {
    OrganizationInvitation::query()
        .filter(OrganizationInvitation::organization_id.eq(organization.id))
        .filter(OrganizationInvitation::email.eq(email))
        .filter(OrganizationInvitation::status.eq(InvitationStatus::Pending))
        .filter(OrganizationInvitation::expires_at.gt(laravel::now()))
        .exists()
        .await
}
