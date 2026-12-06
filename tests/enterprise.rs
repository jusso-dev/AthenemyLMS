use app::actions::{organizations, retention};
use app::models::{
    AuditLog, Certificate, Course, CustomOrganizationRole, Enrollment, EnrollmentStatus, LearningEvent,
    NotificationDelivery, Organization, OrganizationInvitation, OrganizationMembership, OrganizationRole, User,
};
use app::support::two_factor;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

async fn member_of(
    organization: &Organization,
    role: OrganizationRole,
) -> laravel::Result<(User, OrganizationMembership)> {
    let user = User::factory().create().await?;
    let membership = create!(OrganizationMembership {
        organization_id: organization.id,
        user_id: user.id,
        role,
    })
    .await?;

    Ok((user, membership))
}

async fn with_custom_role(
    organization: &Organization,
    mut membership: OrganizationMembership,
    capabilities: &[&str],
) -> laravel::Result<CustomOrganizationRole> {
    let role = create!(CustomOrganizationRole {
        organization_id: organization.id,
        name: "Analyst",
        capabilities: json!(capabilities),
    })
    .await?;
    update!(membership {
        custom_role_id: role.id
    })
    .await?;

    Ok(role)
}

async fn enrol(user: &User, course: &Course, status: EnrollmentStatus) -> laravel::Result<Enrollment> {
    create!(Enrollment {
        user_id: user.id,
        course_id: course.id,
        status,
        completed_at: (status == EnrollmentStatus::Completed).then(laravel::now),
    })
    .await
}

// Custom role capabilities

#[laravel::test]
async fn base_roles_keep_their_default_capabilities(_app: Application) -> laravel::Result<()> {
    let organization = Organization::factory().create().await?;
    let (instructor, _) = member_of(&organization, OrganizationRole::Instructor).await?;
    let (member, _) = member_of(&organization, OrganizationRole::Member).await?;
    let (admin, _) = member_of(&organization, OrganizationRole::Admin).await?;

    assert!(OrganizationMembership::has_capability(organization.id, instructor.id, "courses.manage").await?);
    assert!(!OrganizationMembership::has_capability(organization.id, instructor.id, "members.manage").await?);
    assert!(!OrganizationMembership::has_capability(organization.id, member.id, "courses.manage").await?);
    assert!(OrganizationMembership::has_capability(organization.id, admin.id, "billing.manage").await?);

    Ok(())
}

#[laravel::test]
async fn a_member_with_an_analytics_role_views_reports_but_cannot_manage_courses(
    app: Application,
) -> laravel::Result<()> {
    let organization = Organization::factory().create().await?;
    let course = create!(Course::factory() { organization_id: organization.id }).await?;
    let (analyst, membership) = member_of(&organization, OrganizationRole::Member).await?;

    app.get(format!("/dashboard/courses/{}/reports", course.slug))
        .acting_as(&analyst)
        .await
        .assert_not_found();

    with_custom_role(&organization, membership, &["reports.view"]).await?;

    app.get("/dashboard/analytics")
        .acting_as(&analyst)
        .await
        .assert_inertia()
        .component("analytics/Overview")
        .has_count("courses.data", 1);
    app.get(format!("/dashboard/courses/{}/reports", course.slug))
        .acting_as(&analyst)
        .await
        .assert_ok();
    app.get(format!("/dashboard/courses/{}/edit", course.slug))
        .acting_as(&analyst)
        .await
        .assert_not_found();
    app.get(format!("/dashboard/site?organization={}", organization.id))
        .acting_as(&analyst)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn custom_roles_grant_admin_areas_additively(app: Application) -> laravel::Result<()> {
    let organization = Organization::factory().create().await?;
    let (editor, membership) = member_of(&organization, OrganizationRole::Member).await?;
    with_custom_role(&organization, membership, &["portal.manage", "audit.read"]).await?;

    app.get(format!("/dashboard/site?organization={}", organization.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .component("portal/Builder");
    app.get(format!(
        "/dashboard/organization/audit?organization={}",
        organization.id
    ))
    .acting_as(&editor)
    .await
    .assert_ok();
    app.get(format!("/dashboard/organization?organization={}", organization.id))
        .acting_as(&editor)
        .await
        .assert_forbidden();
    app.get(format!("/dashboard/commerce?organization={}", organization.id))
        .acting_as(&editor)
        .await
        .assert_forbidden();

    app.get("/dashboard").acting_as(&editor).await.assert_inertia().equals(
        "organizations.0.capabilities",
        json!(["audit.read", "portal.manage", "discussions.post", "learning.access"]),
    );

    Ok(())
}

#[laravel::test]
async fn custom_role_holders_cannot_raise_their_own_access(app: Application) -> laravel::Result<()> {
    let organization = Organization::factory().create().await?;
    let (manager, membership) = member_of(&organization, OrganizationRole::Member).await?;
    let role = with_custom_role(&organization, membership.clone(), &["members.manage", "roles.manage"]).await?;
    let (_, colleague) = member_of(&organization, OrganizationRole::Member).await?;

    app.put(format!("/dashboard/organization/members/{}", membership.id))
        .acting_as(&manager)
        .from("/dashboard/organization")
        .form([("role", "admin")])
        .await
        .assert_redirect_back_with_errors(&["role"]);
    app.put(format!("/dashboard/organization/members/{}", colleague.id))
        .acting_as(&manager)
        .from("/dashboard/organization")
        .form([("role", "admin")])
        .await
        .assert_redirect_back_with_errors(&["role"]);
    app.put(format!("/dashboard/organization/roles/{}", role.id))
        .acting_as(&manager)
        .from("/dashboard/organization")
        .form([("name", "Everything"), ("capabilities[]", "billing.manage")])
        .await
        .assert_redirect_back_with_errors(&["name"]);

    app.put(format!("/dashboard/organization/members/{}", colleague.id))
        .acting_as(&manager)
        .from("/dashboard/organization")
        .form([("role", "instructor")])
        .await
        .assert_redirect();
    assert_eq!(
        OrganizationMembership::find_or_fail(colleague.id).await?.role,
        OrganizationRole::Instructor
    );

    Ok(())
}

// Two-factor authentication

async fn enrolled_user(app: &Application) -> laravel::Result<User> {
    let user = User::factory().create().await?;
    app.post("/dashboard/settings/two-factor")
        .acting_as(&user)
        .await
        .assert_redirect();
    let user = User::find_or_fail(user.id).await?;

    app.put("/dashboard/settings/two-factor")
        .acting_as(&user)
        .from("/dashboard/settings")
        .form([(
            "code",
            two_factor::current_code(&secret_of(&user)).expect("valid secret"),
        )])
        .await
        .assert_redirect_to("/dashboard/settings")
        .assert_session_present("inertia");

    User::find_or_fail(user.id).await
}

fn secret_of(user: &User) -> String {
    user.two_factor_secret
        .as_ref()
        .map(|secret| secret.to_string())
        .unwrap_or_default()
}

#[laravel::test]
async fn users_enrol_in_two_factor_with_a_confirmed_code(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    app.post("/dashboard/settings/two-factor")
        .acting_as(&user)
        .await
        .assert_redirect();

    let user = User::find_or_fail(user.id).await?;
    assert!(user.two_factor_secret.is_some());
    assert!(!user.has_two_factor());
    app.get("/dashboard/settings")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("two_factor.enabled", false)
        .has("two_factor.pending.qr_svg");

    app.put("/dashboard/settings/two-factor")
        .acting_as(&user)
        .from("/dashboard/settings")
        .form([("code", "000000")])
        .await
        .assert_invalid_in("two_factor", &["code"]);

    let user = enrolled_user(&app).await?;
    assert!(user.has_two_factor());
    assert_eq!(app::actions::two_factor::recovery_codes_left(&user), 10);

    Ok(())
}

#[laravel::test]
async fn the_secret_is_encrypted_at_rest(app: Application) -> laravel::Result<()> {
    let user = enrolled_user(&app).await?;
    let secret = secret_of(&user);
    let id = user.id;

    let stored: Option<String> = laravel::db::query!("SELECT two_factor_secret FROM users WHERE id = {id}")
        .select_one_as::<Option<String>>()
        .await?
        .flatten();
    assert!(stored.is_some_and(|stored| !stored.contains(&secret)));

    Ok(())
}

#[laravel::test]
async fn logging_in_with_two_factor_requires_a_code(app: Application) -> laravel::Result<()> {
    let user = enrolled_user(&app).await?;
    let secret = secret_of(&user);

    // The enrolment code's time step can't be replayed, even at login...
    let login = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await;
    login.assert_redirect_to("/two-factor-challenge").assert_guest();

    let wrong = app
        .post("/two-factor-challenge")
        .with_cookies_from(&login)
        .from("/two-factor-challenge")
        .form([("code", "123456")])
        .await;
    wrong.assert_redirect_back_with_errors(&["code"]).assert_guest();

    app.post("/two-factor-challenge")
        .with_cookies_from(&wrong)
        .from("/two-factor-challenge")
        .form([("code", two_factor::current_code(&secret).unwrap_or_default())])
        .await
        .assert_invalid(&["code"]);

    app.travel(30.seconds());
    app.post("/two-factor-challenge")
        .with_cookies_from(&wrong)
        .form([("code", two_factor::current_code(&secret).unwrap_or_default())])
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn recovery_codes_work_once(_app: Application) -> laravel::Result<()> {
    let mut user = User::factory().create().await?;
    app::actions::two_factor::begin(&mut user).await?;
    let secret = secret_of(&user);
    let codes = app::actions::two_factor::confirm(&mut user, &two_factor::current_code(&secret).unwrap_or_default())
        .await?
        .expect("confirmed");

    assert!(app::actions::two_factor::passes_challenge(&mut user, &codes[0]).await?);
    assert!(!app::actions::two_factor::passes_challenge(&mut user, &codes[0]).await?);
    assert_eq!(app::actions::two_factor::recovery_codes_left(&user), 9);

    Ok(())
}

#[laravel::test]
async fn challenges_are_rate_limited(app: Application) -> laravel::Result<()> {
    let user = enrolled_user(&app).await?;
    let mut response = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await;

    for _ in 0..5 {
        response = app
            .post("/two-factor-challenge")
            .with_cookies_from(&response)
            .from("/two-factor-challenge")
            .form([("code", "111111")])
            .await;
    }
    app.post("/two-factor-challenge")
        .with_cookies_from(&response)
        .form([("code", "111111")])
        .await
        .assert_status(429);

    Ok(())
}

#[laravel::test]
async fn organisations_requiring_mfa_send_admins_to_enrol(app: Application) -> laravel::Result<()> {
    let organization = Organization::factory().create().await?;
    let (admin, _) = member_of(&organization, OrganizationRole::Admin).await?;
    let (member, _) = member_of(&organization, OrganizationRole::Member).await?;
    let mut privacy = organizations::privacy_settings(organization.id).await?;
    update!(privacy {
        require_mfa_for_admins: true
    })
    .await?;

    for path in [
        "/dashboard/organization",
        "/dashboard/site",
        "/dashboard/commerce",
        "/dashboard/developer/",
    ] {
        app.get(path)
            .acting_as(&admin)
            .await
            .assert_redirect_to("/dashboard/settings");
    }
    app.get("/dashboard/my-courses").acting_as(&admin).await.assert_ok();
    app.get("/dashboard/settings")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("two_factor.required", true);
    app.get("/dashboard/my-courses").acting_as(&member).await.assert_ok();

    let mut admin = User::find_or_fail(admin.id).await?;
    app::actions::two_factor::begin(&mut admin).await?;
    let code = two_factor::current_code(&secret_of(&admin)).unwrap_or_default();
    app::actions::two_factor::confirm(&mut admin, &code).await?;
    app.get(format!("/dashboard/organization?organization={}", organization.id))
        .acting_as(&admin)
        .await
        .assert_ok();

    Ok(())
}

// Data retention

#[laravel::test]
async fn retention_purges_only_expired_records_for_opted_in_organisations(app: Application) -> laravel::Result<()> {
    let keeping = Organization::factory().create().await?;
    let expiring = Organization::factory().create().await?;
    let mut privacy = organizations::privacy_settings(expiring.id).await?;
    update!(privacy {
        data_retention_days: 30
    })
    .await?;

    for organization in [&keeping, &expiring] {
        app::actions::audit::log(
            Some(organization.id),
            None,
            "old.thing",
            "organization",
            organization.id,
            json!({}),
        )
        .await?;
        create!(LearningEvent {
            organization_id: organization.id,
            kind: "member.joined",
        })
        .await?;
        create!(NotificationDelivery {
            organization_id: organization.id,
            channel: "in_app",
            recipient: "someone",
            template: "in_app",
            status: "sent",
        })
        .await?;
    }

    app.travel(31.days());
    app::actions::audit::log(
        Some(expiring.id),
        None,
        "new.thing",
        "organization",
        expiring.id,
        json!({}),
    )
    .await?;

    let purged = retention::purge_expired().await?;
    assert_eq!(
        purged,
        retention::Purged {
            audit_logs: 1,
            learning_events: 1,
            notification_deliveries: 1,
        }
    );

    let remaining = |id: i64| AuditLog::query().filter(AuditLog::organization_id.eq(id)).count();
    assert_eq!(remaining(keeping.id).await?, 1);
    assert_eq!(remaining(expiring.id).await?, 1);
    assert_eq!(
        LearningEvent::query()
            .filter(LearningEvent::organization_id.eq(keeping.id))
            .count()
            .await?,
        1
    );

    Ok(())
}

#[laravel::test]
async fn the_retention_job_runs(app: Application) -> laravel::Result<()> {
    app.job(app::jobs::retention::PurgeExpiredData).await.assert_succeeded();

    Ok(())
}

// Training-record exports

#[laravel::test]
async fn admins_export_training_records(app: Application) -> laravel::Result<()> {
    let organization = Organization::factory().create().await?;
    let (admin, _) = member_of(&organization, OrganizationRole::Admin).await?;
    let (learner, _) = member_of(&organization, OrganizationRole::Member).await?;
    let course = create!(Course::factory() { organization_id: organization.id, title: "Safety basics" }).await?;
    enrol(&learner, &course, EnrollmentStatus::Completed).await?;
    create!(Certificate {
        certificate_number: "ATH-TEST-0001",
        user_id: learner.id,
        course_id: course.id,
    })
    .await?;

    let response = app
        .get(format!(
            "/dashboard/organization/training-records/export?organization={}",
            organization.id
        ))
        .acting_as(&admin)
        .await;
    response
        .assert_ok()
        .assert_download(&format!("{}-training-records.csv", organization.slug));

    let body = response.text();
    assert!(body.starts_with("learner,email,role,course,status,progress_percent,completed_at,certificate_number"));
    assert!(body.contains(&format!(
        "\"{}\",\"{}\",\"member\",\"Safety basics\",\"completed\"",
        learner.name, learner.email
    )));
    assert!(body.contains("\"ATH-TEST-0001\""));
    assert!(body.contains(&format!(
        "\"{}\",\"{}\",\"admin\",\"Safety basics\",\"not_enrolled\"",
        admin.name, admin.email
    )));
    assert_eq!(
        AuditLog::query()
            .filter(AuditLog::organization_id.eq(organization.id))
            .filter(AuditLog::action.eq("training_records.exported"))
            .count()
            .await?,
        1
    );

    Ok(())
}

#[laravel::test]
async fn training_record_exports_respect_settings_and_tenancy(app: Application) -> laravel::Result<()> {
    let organization = Organization::factory().create().await?;
    let (admin, _) = member_of(&organization, OrganizationRole::Admin).await?;
    let (member, _) = member_of(&organization, OrganizationRole::Member).await?;
    let outsider = User::factory().create().await?;
    let url = format!(
        "/dashboard/organization/training-records/export?organization={}",
        organization.id
    );

    app.get(&url).acting_as(&member).await.assert_forbidden();
    app.get(&url).acting_as(&outsider).await.assert_not_found();

    let mut privacy = organizations::privacy_settings(organization.id).await?;
    update!(privacy {
        export_training_records_enabled: false
    })
    .await?;
    app.get(&url).acting_as(&admin).await.assert_forbidden();

    Ok(())
}

// Invitations accepted at registration

#[laravel::test]
async fn registering_with_an_invited_email_joins_and_is_recorded(app: Application) -> laravel::Result<()> {
    let organization = Organization::factory().create().await?;
    let (inviter, _) = member_of(&organization, OrganizationRole::Owner).await?;
    create!(OrganizationInvitation {
        organization_id: organization.id,
        email: "newbie@example.test",
        role: OrganizationRole::Instructor,
        token: laravel::str::random(40),
        invited_by_id: inviter.id,
        expires_at: (laravel::now() + 7.days()).timestamp(),
    })
    .await?;

    app.post("/register")
        .form([
            ("name", "New Bie"),
            ("email", "newbie@example.test"),
            ("password", "Sup3r-Secret-Pass!"),
            ("password_confirmation", "Sup3r-Secret-Pass!"),
        ])
        .await
        .assert_redirect_to("/dashboard");

    let user = User::query()
        .filter(User::email.eq("newbie@example.test"))
        .first()
        .await?
        .expect("registered");
    let membership = OrganizationMembership::find_for(organization.id, user.id)
        .await?
        .expect("joined");
    assert_eq!(membership.role, OrganizationRole::Instructor);
    assert_eq!(
        LearningEvent::query()
            .filter(LearningEvent::organization_id.eq(organization.id))
            .filter(LearningEvent::kind.eq("member.joined"))
            .count()
            .await?,
        1
    );
    assert_eq!(
        AuditLog::query()
            .filter(AuditLog::organization_id.eq(organization.id))
            .filter(AuditLog::action.eq("member.joined"))
            .count()
            .await?,
        1
    );

    Ok(())
}

// Embeds

#[laravel::test]
async fn only_the_embed_route_drops_the_framing_guard(app: Application) -> laravel::Result<()> {
    app.get("/login")
        .await
        .assert_header("x-frame-options", "SAMEORIGIN")
        .assert_header("x-content-type-options", "nosniff");
    app.get("/api/version")
        .await
        .assert_header("x-content-type-options", "nosniff");

    Ok(())
}

// Portal

#[laravel::test]
async fn portals_can_list_their_instructors_independent_courses(app: Application) -> laravel::Result<()> {
    let organization = Organization::factory().create().await?;
    let (owner, _) = member_of(&organization, OrganizationRole::Owner).await?;
    let (instructor, _) = member_of(&organization, OrganizationRole::Instructor).await?;
    create!(Course::factory().published() { organization_id: organization.id }).await?;
    create!(Course::factory().published() { instructor_id: instructor.id }).await?;
    Course::factory().published().create().await?;

    let builder = |app: &Application| {
        app.get(format!("/dashboard/site?organization={}", organization.id))
            .acting_as(&owner)
    };
    builder(&app).await.assert_inertia().has_count("courses", 1);

    app.put(format!("/dashboard/organizations/{}/portal/theme", organization.id))
        .acting_as(&owner)
        .form([
            ("primary_color", "#071A3D"),
            ("accent_color", "#D4AF37"),
            ("font_family", "sans"),
            ("button_style", "rounded"),
            ("theme_mode", "system"),
            ("include_instructor_courses", "1"),
        ])
        .await
        .assert_redirect();

    builder(&app).await.assert_inertia().has_count("courses", 2);

    Ok(())
}

#[laravel::test]
async fn the_builder_offers_every_managed_organisation(app: Application) -> laravel::Result<()> {
    let first = Organization::factory().create().await?;
    let second = Organization::factory().create().await?;
    let (owner, _) = member_of(&first, OrganizationRole::Owner).await?;
    create!(OrganizationMembership {
        organization_id: second.id,
        user_id: owner.id,
        role: OrganizationRole::Admin,
    })
    .await?;

    app.get(format!("/dashboard/site?organization={}", second.id))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("organization.id", second.id)
        .has_count("organizations", 2);

    Ok(())
}
