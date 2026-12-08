use laravel::model::{create, update};
use serde_json::json;

use crate::actions::authoring::targeting;
use crate::actions::events::{self, NewEvent};
use crate::actions::{audit, enrollments};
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

/// Accepts an invitation for the user, records `member.joined` and audits it for new members.
pub async fn accept(mut invitation: OrganizationInvitation, user: &User) -> laravel::Result<OrganizationMembership> {
    let organization_id = invitation.organization_id;
    let (membership, joined) = match OrganizationMembership::find_for(organization_id, user.id).await? {
        Some(existing) => (existing, false),
        None => {
            let membership = create!(OrganizationMembership {
                organization_id,
                user_id: user.id,
                role: invitation.role,
            })
            .await?;
            (membership, true)
        }
    };

    update!(invitation {
        status: InvitationStatus::Accepted,
        accepted_at: laravel::now()
    })
    .await?;
    auto_enroll(organization_id, user, membership.role).await?;

    if joined {
        record_joined(&membership, user).await?;
    }

    Ok(membership)
}

/// Adds a member directly (bulk import), with the same joined event and auto-enrolment as an
/// accepted invitation.
pub async fn add_member(
    organization_id: i64,
    user: &User,
    role: OrganizationRole,
) -> laravel::Result<OrganizationMembership> {
    if let Some(existing) = OrganizationMembership::find_for(organization_id, user.id).await? {
        return Ok(existing);
    }
    let membership = create!(OrganizationMembership {
        organization_id,
        user_id: user.id,
        role,
    })
    .await?;
    auto_enroll(organization_id, user, role).await?;
    record_joined(&membership, user).await?;

    Ok(membership)
}

async fn record_joined(membership: &OrganizationMembership, user: &User) -> laravel::Result<()> {
    events::record(NewEvent {
        kind: "member.joined",
        organization_id: Some(membership.organization_id),
        user_id: Some(user.id),
        course_id: None,
        payload: json!({
            "membership_id": membership.id,
            "role": membership.role,
            "user": { "id": user.id, "name": user.name, "email": user.email },
        }),
        idempotency_key: Some(format!("member.joined:{}", membership.id)),
    })
    .await?;
    audit::log(
        Some(membership.organization_id),
        Some(user.id),
        "member.joined",
        "organization_membership",
        membership.id,
        json!({ "role": membership.role }),
    )
    .await?;

    Ok(())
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
