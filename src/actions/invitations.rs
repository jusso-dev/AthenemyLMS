use laravel::model::{create, update};

use crate::actions::authoring::targeting;
use crate::actions::enrollments;
use crate::models::{Course, InvitationStatus, OrganizationInvitation, OrganizationMembership, OrganizationRole, User};

/// Accepts every pending, unexpired invitation addressed to the user's email.
pub async fn accept_pending_for(user: &User) -> laravel::Result<()> {
    let invitations = OrganizationInvitation::query()
        .filter(OrganizationInvitation::email.eq(user.email.as_str()))
        .filter(OrganizationInvitation::status.eq(InvitationStatus::Pending))
        .filter(OrganizationInvitation::expires_at.gt(laravel::now()))
        .get()
        .await?;

    for invitation in invitations {
        accept(invitation, user).await?;
    }

    Ok(())
}

pub async fn accept(mut invitation: OrganizationInvitation, user: &User) -> laravel::Result<OrganizationMembership> {
    let membership = match OrganizationMembership::find_for(invitation.organization_id, user.id).await? {
        Some(existing) => existing,
        None => {
            create!(OrganizationMembership {
                organization_id: invitation.organization_id,
                user_id: user.id,
                role: invitation.role,
            })
            .await?
        }
    };

    update!(invitation {
        status: InvitationStatus::Accepted,
        accepted_at: laravel::now()
    })
    .await?;
    auto_enroll(invitation.organization_id, user, membership.role).await?;

    Ok(membership)
}

/// Enrols a new member into the organisation's auto-enrol and required courses that target them.
pub async fn auto_enroll(organization_id: i64, user: &User, role: OrganizationRole) -> laravel::Result<()> {
    let courses = Course::query()
        .filter(Course::organization_id.eq(organization_id))
        .filter(Course::auto_enroll_future_members.eq(true) | Course::required_for_members.eq(true))
        .get()
        .await?;

    for course in courses {
        if targeting::applies_to(&course, role, user.id).await? {
            enrollments::enroll(user, &course, "organization").await?;
        }
    }

    Ok(())
}
