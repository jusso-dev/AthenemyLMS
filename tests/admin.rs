use app::models::{AuditLog, Organization, OrganizationMembership, OrganizationRole, Payment, Role, User};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;

async fn audited(action: &str, user: &User) -> laravel::Result<bool> {
    AuditLog::query()
        .filter(AuditLog::action.eq(action))
        .filter(AuditLog::entity_id.eq(user.id.to_string()))
        .exists()
        .await
}

#[laravel::test]
async fn only_site_admins_reach_the_admin_area(app: Application) -> laravel::Result<()> {
    let student = User::factory().create().await?;
    let admin = User::factory().admin().create().await?;

    app.get("/dashboard/admin").await.assert_redirect_to("/login");
    for path in [
        "/dashboard/admin",
        "/dashboard/admin/users",
        "/dashboard/admin/organizations",
    ] {
        app.get(path).acting_as(&student).await.assert_forbidden();
    }
    app.post(format!("/dashboard/admin/users/{}/suspension", admin.id))
        .acting_as(&student)
        .await
        .assert_forbidden();

    app.get("/dashboard/admin")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("admin/Dashboard")
        .has("stats.users")
        .has("audit_logs");

    Ok(())
}

#[laravel::test]
async fn admins_search_users(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    create!(User::factory() { name: "Grace Hopper", email: "grace@navy.test" }).await?;
    create!(User::factory() { name: "Alan Turing", email: "alan@bletchley.test" }).await?;

    app.get("/dashboard/admin/users?search=hopper")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("admin/Users")
        .has_count("users.data", 1)
        .equals("users.data.0.email", "grace@navy.test")
        .missing("users.data.0.password");

    Ok(())
}

#[laravel::test]
async fn admins_change_site_roles_with_an_audit_entry(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let user = User::factory().create().await?;

    app.put(format!("/dashboard/admin/users/{}", user.id))
        .acting_as(&admin)
        .form([("role", "instructor")])
        .await
        .assert_redirect();

    assert_eq!(User::find_or_fail(user.id).await?.role, Role::Instructor);
    assert!(audited("user.role_changed", &user).await?);

    app.put(format!("/dashboard/admin/users/{}", admin.id))
        .acting_as(&admin)
        .from("/dashboard/admin/users")
        .form([("role", "student")])
        .await
        .assert_redirect_back_with_errors(&["role"]);
    assert_eq!(User::find_or_fail(admin.id).await?.role, Role::Admin);

    Ok(())
}

#[laravel::test]
async fn suspended_users_cannot_log_in_until_unsuspended(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let user = create!(User::factory() { email: "suspend@example.com" }).await?;

    app.post(format!("/dashboard/admin/users/{}/suspension", user.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert!(User::find_or_fail(user.id).await?.suspended_at.is_some());
    assert!(audited("user.suspended", &user).await?);

    app.post("/login")
        .from("/login")
        .form([("email", "suspend@example.com"), ("password", "password")])
        .await
        .assert_redirect_back_with_errors(&["email"])
        .assert_guest();

    app.delete(format!("/dashboard/admin/users/{}/suspension", user.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert!(User::find_or_fail(user.id).await?.suspended_at.is_none());
    assert!(audited("user.unsuspended", &user).await?);

    Ok(())
}

#[laravel::test]
async fn admins_cannot_suspend_themselves(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.post(format!("/dashboard/admin/users/{}/suspension", admin.id))
        .acting_as(&admin)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn admins_list_organizations_with_counts(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let organization = create!(Organization::factory() { name: "Zeta Learning" }).await?;
    let member = User::factory().create().await?;
    create!(OrganizationMembership {
        organization_id: organization.id,
        user_id: member.id,
        role: OrganizationRole::Owner,
    })
    .await?;

    app.get("/dashboard/admin/organizations?search=zeta")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("admin/Organizations")
        .has_count("organizations.data", 1)
        .equals("organizations.data.0.members", 1)
        .equals("organizations.data.0.courses", 0);

    Ok(())
}

#[laravel::test]
async fn users_update_their_profile_and_avatar(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let disk = storage::fake("public")?;

    app.get("/dashboard/settings")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("admin/Settings")
        .equals("profile.email", user.email.as_str());

    app.post("/dashboard/settings/profile")
        .acting_as(&user)
        .form([
            ("name", "Renamed Person"),
            ("bio", "Teaches things."),
            ("website_url", "https://example.com"),
            ("timezone", "Australia/Sydney"),
        ])
        .attach("avatar", Attachment::fake_image("me.png", 64, 64))
        .await
        .assert_redirect();

    let user = User::find_or_fail(user.id).await?;
    assert_eq!(user.name, "Renamed Person");
    assert_eq!(user.timezone, "Australia/Sydney");
    let avatar = user.image_url.clone().expect("avatar stored");
    disk.assert_exists(avatar.split("/storage/").nth(1).expect("public url"))
        .await;

    app.post("/dashboard/settings/profile")
        .acting_as(&user)
        .from("/dashboard/settings")
        .form([("name", "X"), ("timezone", "Mars/Olympus")])
        .await
        .assert_redirect_back_with_errors(&["timezone"]);

    Ok(())
}

#[laravel::test]
async fn changing_a_password_requires_the_current_password(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "pw@example.com" }).await?;

    app.put("/dashboard/settings/password")
        .acting_as(&user)
        .from("/dashboard/settings")
        .form([
            ("current_password", "wrong-password"),
            ("password", "N3w-Secret-Phrase!"),
            ("password_confirmation", "N3w-Secret-Phrase!"),
        ])
        .await
        .assert_redirect_back()
        .assert_invalid_in("password", &["current_password"]);

    app.put("/dashboard/settings/password")
        .acting_as(&user)
        .from("/dashboard/settings")
        .form([
            ("current_password", "password"),
            ("password", "N3w-Secret-Phrase!"),
            ("password_confirmation", "N3w-Secret-Phrase!"),
        ])
        .await
        .assert_redirect_back_without_errors();

    app.post("/logout").acting_as(&user).await;
    app.post("/login")
        .form([("email", "pw@example.com"), ("password", "N3w-Secret-Phrase!")])
        .await
        .assert_authenticated();
    assert!(audited("user.password_changed", &user).await?);

    Ok(())
}

#[laravel::test]
async fn users_delete_their_account_after_confirming(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.delete("/dashboard/settings/account")
        .acting_as(&user)
        .from("/dashboard/settings")
        .form([("password", "password"), ("confirmation", "nope")])
        .await
        .assert_redirect_back()
        .assert_invalid_in("delete_account", &["confirmation"]);
    assert!(User::find(user.id).await?.is_some());

    app.delete("/dashboard/settings/account")
        .acting_as(&user)
        .form([("password", "password"), ("confirmation", "DELETE")])
        .await
        .assert_redirect_to("/")
        .assert_guest();
    assert!(User::find(user.id).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn sole_owners_must_transfer_before_deleting_their_account(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let organization = Organization::factory().create().await?;
    create!(OrganizationMembership {
        organization_id: organization.id,
        user_id: user.id,
        role: OrganizationRole::Owner,
    })
    .await?;

    app.delete("/dashboard/settings/account")
        .acting_as(&user)
        .from("/dashboard/settings")
        .form([("password", "password"), ("confirmation", "DELETE")])
        .await
        .assert_redirect_back()
        .assert_invalid_in("delete_account", &["confirmation"]);
    assert!(User::find(user.id).await?.is_some());

    Ok(())
}

#[laravel::test]
async fn billing_lists_only_the_users_own_payments(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let other = User::factory().create().await?;
    create!(Payment {
        user_id: user.id,
        amount_cents: 4900
    })
    .await?;
    create!(Payment {
        user_id: other.id,
        amount_cents: 9900
    })
    .await?;

    app.get("/dashboard/billing")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("admin/Billing")
        .has_count("payments", 1)
        .equals("payments.0.amount_cents", 4900);

    Ok(())
}
