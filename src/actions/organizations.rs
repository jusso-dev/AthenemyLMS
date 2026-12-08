use laravel::mail;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::str;
use laravel::time::ToSpan;
use serde::Serialize;
use serde_json::json;

use crate::actions::events::{self, NewEvent};
use crate::actions::{audit, portal};
use crate::mail::organizations::OrganizationInvitationMail;
use crate::models::{
    InvitationStatus, Organization, OrganizationInvitation, OrganizationMembership, OrganizationPrivacySettings,
    OrganizationRole, User,
};

pub const INVITATION_DAYS: i64 = 14;

#[derive(Serialize)]
pub struct Capability {
    pub key: &'static str,
    pub group: &'static str,
    pub label: &'static str,
}

const fn capability(key: &'static str, group: &'static str, label: &'static str) -> Capability {
    Capability { key, group, label }
}

pub const CAPABILITIES: &[Capability] = &[
    capability("organization.manage", "Organisation", "Edit organisation settings"),
    capability("members.manage", "Organisation", "Invite, change and remove members"),
    capability("roles.manage", "Organisation", "Create and assign custom roles"),
    capability(
        "privacy.manage",
        "Organisation",
        "Change privacy and compliance settings",
    ),
    capability("audit.read", "Organisation", "View and export the audit log"),
    capability("portal.manage", "Organisation", "Edit and publish the learning portal"),
    capability("billing.manage", "Organisation", "Manage commerce and billing"),
    capability("developer.manage", "Organisation", "Manage API keys and webhooks"),
    capability("automations.manage", "Organisation", "Manage automation rules and runs"),
    capability("courses.create", "Courses", "Create courses"),
    capability("courses.manage", "Courses", "Edit any organisation course"),
    capability("courses.publish", "Courses", "Publish and archive courses"),
    capability("content.edit", "Courses", "Edit lessons and course content"),
    capability("grades.view", "Assessment", "View learner grades"),
    capability("grades.manage", "Assessment", "Grade submissions and override grades"),
    capability("certificates.issue", "Assessment", "Issue and revoke certificates"),
    capability("reports.view", "Reporting", "View analytics and reports"),
    capability("records.export", "Reporting", "Export training records"),
    capability("cohorts.manage", "Community", "Manage cohorts and live sessions"),
    capability("discussions.moderate", "Community", "Moderate discussions"),
    capability("discussions.post", "Community", "Post in discussions"),
    capability("learning.access", "Learning", "Access assigned learning"),
    capability(
        "grades.release",
        "Assessment",
        "Release marks to learners and reveal blind-marked identities",
    ),
    capability("grades.allocate", "Assessment", "Allocate markers to submissions"),
    capability("badges.manage", "Recognition", "Create, award and revoke badges"),
    capability(
        "competencies.manage",
        "Recognition",
        "Manage competency frameworks and learning plans",
    ),
    capability(
        "users.import",
        "Organisation",
        "Bulk-import users and enrolments from CSV",
    ),
    capability("courses.backup", "Courses", "Back up and restore courses"),
    capability("lti.manage", "Organisation", "Register external LTI tools"),
];

#[derive(Serialize)]
pub struct Preset {
    pub key: &'static str,
    pub label: &'static str,
    pub capabilities: &'static [&'static str],
}

pub const PRESETS: &[Preset] = &[
    Preset {
        key: "admin",
        label: "Administrator",
        capabilities: &[
            "organization.manage",
            "members.manage",
            "roles.manage",
            "privacy.manage",
            "audit.read",
            "portal.manage",
            "developer.manage",
            "automations.manage",
            "courses.create",
            "courses.manage",
            "courses.publish",
            "content.edit",
            "grades.view",
            "grades.manage",
            "certificates.issue",
            "reports.view",
            "records.export",
            "cohorts.manage",
            "discussions.moderate",
            "discussions.post",
            "learning.access",
            "grades.release",
            "grades.allocate",
            "badges.manage",
            "competencies.manage",
        ],
    },
    Preset {
        key: "instructor",
        label: "Instructor",
        capabilities: &[
            "courses.create",
            "courses.manage",
            "courses.publish",
            "content.edit",
            "grades.view",
            "grades.manage",
            "certificates.issue",
            "cohorts.manage",
            "discussions.moderate",
            "discussions.post",
            "learning.access",
            "grades.release",
            "grades.allocate",
        ],
    },
    Preset {
        key: "content_editor",
        label: "Content editor",
        capabilities: &["courses.create", "content.edit", "discussions.post", "learning.access"],
    },
    Preset {
        key: "analyst",
        label: "Analyst / report viewer",
        capabilities: &[
            "grades.view",
            "reports.view",
            "records.export",
            "audit.read",
            "learning.access",
        ],
    },
    Preset {
        key: "member",
        label: "Learner",
        capabilities: &["learning.access", "discussions.post"],
    },
];

pub fn is_capability(key: &str) -> bool {
    CAPABILITIES.iter().any(|capability| capability.key == key)
}

/// Every capability the membership holds, for UI guards; the server still checks each action.
pub async fn capabilities_of(membership: &OrganizationMembership) -> laravel::Result<Vec<&'static str>> {
    let custom_role = membership.custom_role().await?;

    Ok(CAPABILITIES
        .iter()
        .map(|capability| capability.key)
        .filter(|key| membership.role.grants(key) || custom_role.as_ref().is_some_and(|role| role.grants(key)))
        .collect())
}

/// Creates an organisation owned by `user`, with its privacy settings and a draft portal.
pub async fn create(user: &User, name: &str, support_email: Option<&str>) -> laravel::Result<Organization> {
    let slug = format!("{}-{}", name.slug(), str::random(6).to_lowercase());
    let organization = create!(Organization {
        name,
        slug,
        support_email
    })
    .await?;

    create!(OrganizationMembership {
        organization_id: organization.id,
        user_id: user.id,
        role: OrganizationRole::Owner,
    })
    .await?;
    privacy_settings(organization.id).await?;
    portal::ensure(organization.id).await?;
    audit::log(
        Some(organization.id),
        Some(user.id),
        "organization.created",
        "organization",
        organization.id,
        json!({ "name": organization.name }),
    )
    .await?;

    Ok(organization)
}

pub async fn privacy_settings(organization_id: i64) -> laravel::Result<OrganizationPrivacySettings> {
    OrganizationPrivacySettings::first_or_create(
        OrganizationPrivacySettings::organization_id.eq(organization_id),
        create!(OrganizationPrivacySettings { .. }),
    )
    .await
}

pub async fn owner_count(organization_id: i64) -> laravel::Result<u64> {
    OrganizationMembership::query()
        .filter(OrganizationMembership::organization_id.eq(organization_id))
        .filter(OrganizationMembership::role.eq(OrganizationRole::Owner))
        .count()
        .await
}

/// Creates a pending invitation and emails its acceptance link.
pub async fn invite(
    organization: &Organization,
    inviter: &User,
    email: &str,
    role: OrganizationRole,
) -> laravel::Result<OrganizationInvitation> {
    let invitation = create!(OrganizationInvitation {
        organization_id: organization.id,
        email,
        role,
        token: str::random(40),
        invited_by_id: inviter.id,
        expires_at: (laravel::now() + INVITATION_DAYS.days()).timestamp(),
    })
    .await?;

    send_invitation(organization, inviter, &invitation).await?;
    events::record(NewEvent {
        kind: "user.invited",
        organization_id: Some(organization.id),
        user_id: None,
        course_id: None,
        payload: json!({
            "invitation_id": invitation.id,
            "email": invitation.email,
            "role": invitation.role,
            "invited_by": inviter.id,
            "expires_at": invitation.expires_at,
        }),
        idempotency_key: Some(format!("user.invited:{}", invitation.id)),
    })
    .await?;

    Ok(invitation)
}

/// Removes a member and records `member.removed`; callers check owner rules first.
pub async fn remove_member(membership: OrganizationMembership, actor_id: Option<i64>) -> laravel::Result<()> {
    let (organization_id, membership_id, member_id, role) = (
        membership.organization_id,
        membership.id,
        membership.user_id,
        membership.role,
    );
    membership.delete().await?;

    events::record(NewEvent {
        kind: "member.removed",
        organization_id: Some(organization_id),
        user_id: Some(member_id),
        course_id: None,
        payload: json!({ "membership_id": membership_id, "role": role, "removed_by": actor_id }),
        idempotency_key: Some(format!("member.removed:{membership_id}")),
    })
    .await?;
    audit::log(
        Some(organization_id),
        actor_id,
        "member.removed",
        "organization_membership",
        membership_id,
        json!({ "user_id": member_id, "role": role }),
    )
    .await
}

/// Issues a fresh token and expiry so an earlier, possibly leaked link stops working.
pub async fn resend(
    organization: &Organization,
    inviter: &User,
    mut invitation: OrganizationInvitation,
) -> laravel::Result<OrganizationInvitation> {
    update!(invitation {
        token: str::random(40),
        status: InvitationStatus::Pending,
        expires_at: (laravel::now() + INVITATION_DAYS.days()).timestamp(),
    })
    .await?;

    send_invitation(organization, inviter, &invitation).await?;

    Ok(invitation)
}

async fn send_invitation(
    organization: &Organization,
    inviter: &User,
    invitation: &OrganizationInvitation,
) -> laravel::Result<()> {
    let message = OrganizationInvitationMail::new(organization, inviter, invitation)?;

    mail::to(invitation.email.as_str()).queue(message).await?;

    Ok(())
}

pub fn invitation_is_open(invitation: &OrganizationInvitation) -> bool {
    invitation.status == InvitationStatus::Pending && invitation.expires_at > laravel::now().timestamp()
}
