use app::mail::organizations::OrganizationInvitationMail;
use app::models::{
    AuditLog, CustomOrganizationRole, InvitationStatus, LearningEvent, Organization, OrganizationInvitation,
    OrganizationMembership, OrganizationRole, User,
};
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

async fn organization_with(role: OrganizationRole) -> laravel::Result<(Organization, User)> {
    let organization = Organization::factory().create().await?;
    let user = User::factory().create().await?;
    join(&organization, &user, role).await?;

    Ok((organization, user))
}

async fn join(
    organization: &Organization,
    user: &User,
    role: OrganizationRole,
) -> laravel::Result<OrganizationMembership> {
    create!(OrganizationMembership {
        organization_id: organization.id,
        user_id: user.id,
        role,
    })
    .await
}

async fn audit_count(organization: &Organization, action: &str) -> laravel::Result<u64> {
    AuditLog::query()
        .filter(AuditLog::organization_id.eq(organization.id))
        .filter(AuditLog::action.eq(action))
        .count()
        .await
}

#[laravel::test]
async fn guests_are_redirected_to_login(app: Application) {
    app.get("/dashboard/organization").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn owners_see_their_members(app: Application) -> laravel::Result<()> {
    let (organization, owner) = organization_with(OrganizationRole::Owner).await?;

    app.get(format!("/dashboard/organization?organization={}", organization.id))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("organizations/Members")
        .equals("organization.id", organization.id)
        .has_count("members", 1);

    Ok(())
}

#[laravel::test]
async fn non_members_get_a_404_for_another_tenant(app: Application) -> laravel::Result<()> {
    let (organization, _) = organization_with(OrganizationRole::Owner).await?;
    let (_, outsider) = organization_with(OrganizationRole::Owner).await?;

    for path in [
        "",
        "/invitations",
        "/roles",
        "/privacy",
        "/audit",
        "/audit/export",
        "/settings",
    ] {
        app.get(format!(
            "/dashboard/organization{path}?organization={}",
            organization.id
        ))
        .acting_as(&outsider)
        .await
        .assert_not_found();
    }

    Ok(())
}

#[laravel::test]
async fn plain_members_cannot_manage_the_organization(app: Application) -> laravel::Result<()> {
    let (organization, member) = organization_with(OrganizationRole::Member).await?;

    app.get(format!("/dashboard/organization?organization={}", organization.id))
        .acting_as(&member)
        .await
        .assert_forbidden();
    app.post(format!("/dashboard/organizations/{}/invitations", organization.id))
        .acting_as(&member)
        .form([("email", "new@example.com"), ("role", "member")])
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn users_can_create_an_organization_and_become_its_owner(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/onboarding/organization")
        .acting_as(&user)
        .form([("name", "Northwind Training"), ("support_email", "Help@Northwind.test")])
        .await
        .assert_redirect();

    let organization = Organization::query()
        .filter(Organization::name.eq("Northwind Training"))
        .first()
        .await?
        .expect("organization created");
    assert!(organization.slug.starts_with("northwind-training-"));
    assert_eq!(organization.support_email.as_deref(), Some("help@northwind.test"));
    let membership = OrganizationMembership::find_for(organization.id, user.id)
        .await?
        .expect("membership");
    assert_eq!(membership.role, OrganizationRole::Owner);
    assert_eq!(audit_count(&organization, "organization.created").await?, 1);

    Ok(())
}

#[laravel::test]
async fn invitations_are_emailed_and_accepted_by_the_matching_user(app: Application) -> laravel::Result<()> {
    let (organization, owner) = organization_with(OrganizationRole::Owner).await?;
    let mail = mail::fake();

    app.post(format!("/dashboard/organizations/{}/invitations", organization.id))
        .acting_as(&owner)
        .form([("email", "Learner@Example.com"), ("role", "instructor")])
        .await
        .assert_redirect();

    let invitation = OrganizationInvitation::query()
        .filter(OrganizationInvitation::organization_id.eq(organization.id))
        .first()
        .await?
        .expect("invitation");
    assert_eq!(invitation.email, "learner@example.com");
    assert_eq!(invitation.status, InvitationStatus::Pending);
    assert!(invitation.expires_at > (laravel::now() + 13.days()).timestamp());
    mail.assert_queued_where::<OrganizationInvitationMail>(|queued| {
        queued.has_to("learner@example.com")
            && queued
                .mailable()
                .url
                .ends_with(&format!("/invitations/{}", invitation.token))
    });
    assert_eq!(audit_count(&organization, "invitation.created").await?, 1);

    app.get(format!("/invitations/{}", invitation.token))
        .await
        .assert_inertia()
        .component("organizations/AcceptInvitation")
        .equals("invitation.open", true)
        .equals("email_matches", false);

    let learner = create!(User::factory() { email: "learner@example.com" }).await?;
    app.post(format!("/invitations/{}", invitation.token))
        .acting_as(&learner)
        .await
        .assert_redirect_to("/dashboard");

    let membership = OrganizationMembership::find_for(organization.id, learner.id)
        .await?
        .expect("joined");
    assert_eq!(membership.role, OrganizationRole::Instructor);
    let invitation = OrganizationInvitation::find_or_fail(invitation.id).await?;
    assert_eq!(invitation.status, InvitationStatus::Accepted);
    assert!(
        LearningEvent::query()
            .filter(LearningEvent::organization_id.eq(organization.id))
            .filter(LearningEvent::kind.eq("member.joined"))
            .exists()
            .await?
    );
    assert_eq!(audit_count(&organization, "member.joined").await?, 1);

    Ok(())
}

#[laravel::test]
async fn invitations_cannot_be_accepted_by_a_different_email(app: Application) -> laravel::Result<()> {
    let (organization, owner) = organization_with(OrganizationRole::Owner).await?;
    let _mail = mail::fake();
    app.post(format!("/dashboard/organizations/{}/invitations", organization.id))
        .acting_as(&owner)
        .form([("email", "invitee@example.com"), ("role", "member")])
        .await;
    let invitation = OrganizationInvitation::query()
        .filter(OrganizationInvitation::organization_id.eq(organization.id))
        .first()
        .await?
        .expect("invitation");
    let stranger = User::factory().create().await?;

    app.post(format!("/invitations/{}", invitation.token))
        .acting_as(&stranger)
        .await
        .assert_forbidden();

    assert!(
        OrganizationMembership::find_for(organization.id, stranger.id)
            .await?
            .is_none()
    );

    Ok(())
}

#[laravel::test]
async fn expired_and_revoked_invitations_cannot_be_accepted(app: Application) -> laravel::Result<()> {
    let (organization, owner) = organization_with(OrganizationRole::Owner).await?;
    let _mail = mail::fake();
    app.post(format!("/dashboard/organizations/{}/invitations", organization.id))
        .acting_as(&owner)
        .form([("email", "late@example.com"), ("role", "member")])
        .await;
    let invitation = OrganizationInvitation::query()
        .filter(OrganizationInvitation::organization_id.eq(organization.id))
        .first()
        .await?
        .expect("invitation");
    let late = create!(User::factory() { email: "late@example.com" }).await?;

    app.travel(15.days());
    app.post(format!("/invitations/{}", invitation.token))
        .acting_as(&late)
        .await
        .assert_redirect();
    assert!(
        OrganizationMembership::find_for(organization.id, late.id)
            .await?
            .is_none()
    );

    app.delete(format!("/dashboard/organization/invitations/{}", invitation.id))
        .acting_as(&owner)
        .await
        .assert_redirect();
    let invitation = OrganizationInvitation::find_or_fail(invitation.id).await?;
    assert_eq!(invitation.status, InvitationStatus::Revoked);
    assert_eq!(audit_count(&organization, "invitation.revoked").await?, 1);

    Ok(())
}

#[laravel::test]
async fn resending_an_invitation_rotates_its_token(app: Application) -> laravel::Result<()> {
    let (organization, owner) = organization_with(OrganizationRole::Owner).await?;
    let mail = mail::fake();
    app.post(format!("/dashboard/organizations/{}/invitations", organization.id))
        .acting_as(&owner)
        .form([("email", "again@example.com"), ("role", "member")])
        .await;
    let original = OrganizationInvitation::query()
        .filter(OrganizationInvitation::organization_id.eq(organization.id))
        .first()
        .await?
        .expect("invitation");

    app.post(format!("/dashboard/organization/invitations/{}/resend", original.id))
        .acting_as(&owner)
        .await
        .assert_redirect();

    let resent = OrganizationInvitation::find_or_fail(original.id).await?;
    assert_ne!(resent.token, original.token);
    mail.assert_queued_times::<OrganizationInvitationMail>(2);
    assert_eq!(audit_count(&organization, "invitation.resent").await?, 1);

    Ok(())
}

#[laravel::test]
async fn the_last_owner_cannot_be_demoted_or_removed(app: Application) -> laravel::Result<()> {
    let (organization, owner) = organization_with(OrganizationRole::Owner).await?;
    let membership = OrganizationMembership::find_for(organization.id, owner.id)
        .await?
        .expect("membership");

    app.put(format!("/dashboard/organization/members/{}", membership.id))
        .acting_as(&owner)
        .from("/dashboard/organization")
        .form([("role", "admin")])
        .await
        .assert_redirect_back_with_errors(&["role"]);

    app.delete(format!("/dashboard/organization/members/{}", membership.id))
        .acting_as(&owner)
        .await
        .assert_redirect();

    let membership = OrganizationMembership::find_or_fail(membership.id).await?;
    assert_eq!(membership.role, OrganizationRole::Owner);

    Ok(())
}

#[laravel::test]
async fn owners_change_roles_and_remove_members_with_audit_entries(app: Application) -> laravel::Result<()> {
    let (organization, owner) = organization_with(OrganizationRole::Owner).await?;
    let member = User::factory().create().await?;
    let membership = join(&organization, &member, OrganizationRole::Member).await?;

    app.put(format!("/dashboard/organization/members/{}", membership.id))
        .acting_as(&owner)
        .form([("role", "admin")])
        .await
        .assert_redirect();
    assert_eq!(
        OrganizationMembership::find_or_fail(membership.id).await?.role,
        OrganizationRole::Admin
    );
    assert_eq!(audit_count(&organization, "member.role_changed").await?, 1);

    app.delete(format!("/dashboard/organization/members/{}", membership.id))
        .acting_as(&owner)
        .await
        .assert_redirect();
    assert!(OrganizationMembership::find(membership.id).await?.is_none());
    assert_eq!(audit_count(&organization, "member.removed").await?, 1);

    Ok(())
}

#[laravel::test]
async fn admins_cannot_grant_ownership(app: Application) -> laravel::Result<()> {
    let (organization, admin) = organization_with(OrganizationRole::Admin).await?;
    let member = User::factory().create().await?;
    let membership = join(&organization, &member, OrganizationRole::Member).await?;

    app.put(format!("/dashboard/organization/members/{}", membership.id))
        .acting_as(&admin)
        .from("/dashboard/organization")
        .form([("role", "owner")])
        .await
        .assert_redirect_back_with_errors(&["role"]);

    assert_eq!(
        OrganizationMembership::find_or_fail(membership.id).await?.role,
        OrganizationRole::Member
    );

    Ok(())
}

#[laravel::test]
async fn owners_cannot_manage_members_of_another_organization(app: Application) -> laravel::Result<()> {
    let (_, owner) = organization_with(OrganizationRole::Owner).await?;
    let (other, _) = organization_with(OrganizationRole::Owner).await?;
    let victim = User::factory().create().await?;
    let membership = join(&other, &victim, OrganizationRole::Member).await?;

    app.put(format!("/dashboard/organization/members/{}", membership.id))
        .acting_as(&owner)
        .form([("role", "admin")])
        .await
        .assert_not_found();
    app.delete(format!("/dashboard/organization/members/{}", membership.id))
        .acting_as(&owner)
        .await
        .assert_not_found();

    assert_eq!(
        OrganizationMembership::find_or_fail(membership.id).await?.role,
        OrganizationRole::Member
    );

    Ok(())
}

#[laravel::test]
async fn custom_roles_store_known_capabilities_and_can_be_assigned(app: Application) -> laravel::Result<()> {
    let (organization, owner) = organization_with(OrganizationRole::Owner).await?;

    app.post(format!("/dashboard/organizations/{}/roles", organization.id))
        .acting_as(&owner)
        .from("/dashboard/organization/roles")
        .form([
            ("name", "Auditor"),
            ("capabilities[]", "audit.read"),
            ("capabilities[]", "root.everything"),
        ])
        .await
        .assert_redirect_back_with_errors(&["capabilities"]);

    app.post(format!("/dashboard/organizations/{}/roles", organization.id))
        .acting_as(&owner)
        .form([
            ("name", "Auditor"),
            ("capabilities[]", "audit.read"),
            ("capabilities[]", "reports.view"),
        ])
        .await
        .assert_redirect();

    let role = CustomOrganizationRole::query()
        .filter(CustomOrganizationRole::organization_id.eq(organization.id))
        .first()
        .await?
        .expect("role");
    assert_eq!(role.capabilities, json!(["audit.read", "reports.view"]));

    let member = User::factory().create().await?;
    let membership = join(&organization, &member, OrganizationRole::Member).await?;
    app.put(format!("/dashboard/organization/members/{}", membership.id))
        .acting_as(&owner)
        .form([("role", "member"), ("custom_role_id", &role.id.to_string())])
        .await
        .assert_redirect();
    assert_eq!(
        OrganizationMembership::find_or_fail(membership.id)
            .await?
            .custom_role_id,
        Some(role.id)
    );
    assert_eq!(audit_count(&organization, "role.created").await?, 1);

    Ok(())
}

#[laravel::test]
async fn privacy_and_settings_changes_are_audited(app: Application) -> laravel::Result<()> {
    let (organization, owner) = organization_with(OrganizationRole::Owner).await?;

    app.put(format!("/dashboard/organizations/{}/privacy", organization.id))
        .acting_as(&owner)
        .form([("allow_public_certificates", "1"), ("data_retention_days", "365")])
        .await
        .assert_redirect();
    app.put(format!("/dashboard/organizations/{}", organization.id))
        .acting_as(&owner)
        .form([
            ("name", "Renamed Academy"),
            ("slug", "renamed-academy"),
            ("support_email", ""),
        ])
        .await
        .assert_redirect();

    let privacy = app::actions::organizations::privacy_settings(organization.id).await?;
    assert!(!privacy.allow_public_catalog);
    assert_eq!(privacy.data_retention_days, Some(365));
    let organization = Organization::find_or_fail(organization.id).await?;
    assert_eq!(organization.slug, "renamed-academy");
    assert_eq!(audit_count(&organization, "privacy.updated").await?, 1);
    assert_eq!(audit_count(&organization, "organization.updated").await?, 1);

    Ok(())
}

#[laravel::test]
async fn the_audit_log_filters_and_exports_csv(app: Application) -> laravel::Result<()> {
    let (organization, owner) = organization_with(OrganizationRole::Owner).await?;
    let (other, _) = organization_with(OrganizationRole::Owner).await?;
    app::actions::audit::log(
        Some(organization.id),
        Some(owner.id),
        "course.updated",
        "course",
        1,
        json!({}),
    )
    .await?;
    app::actions::audit::log(
        Some(organization.id),
        Some(owner.id),
        "member.removed",
        "user",
        2,
        json!({}),
    )
    .await?;
    app::actions::audit::log(Some(other.id), None, "course.updated", "course", 3, json!({})).await?;

    app.get(format!(
        "/dashboard/organization/audit?organization={}&action=course.updated",
        organization.id
    ))
    .acting_as(&owner)
    .await
    .assert_inertia()
    .component("organizations/AuditLog")
    .has_count("logs.data", 1)
    .equals("logs.data.0.entity_id", "1");

    let response = app
        .get(format!(
            "/dashboard/organization/audit/export?organization={}",
            organization.id
        ))
        .acting_as(&owner)
        .await;
    response.assert_ok().assert_header_contains("content-type", "csv");
    let body = response.text();
    assert!(body.starts_with("created_at,action"));
    assert!(body.contains("\"member.removed\""));
    assert!(!body.contains("\"3\""));
    assert_eq!(audit_count(&organization, "audit.exported").await?, 1);

    Ok(())
}
