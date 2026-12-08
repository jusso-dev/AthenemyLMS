use laravel::db::seeder;
use laravel::model::create;

use crate::actions;
use crate::models::{Course, Organization, OrganizationMembership, OrganizationRole, Role, User};

pub const DEFAULT_E2E_PASSWORD: &str = "E2E-Dummy-Pass-2026!";

/// Seeds dedicated dummy E2E accounts (admin, instructor, student) and attaches them to the
/// demo organisation and starter course. Safe to run repeatedly.
#[seeder]
pub async fn e2e() -> laravel::Result<()> {
    let password = std::env::var("E2E_USER_PASSWORD")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_E2E_PASSWORD.to_owned());

    let admin_email = env_or("E2E_ADMIN_EMAIL", "e2e-admin@athenemy.test");
    let instructor_email = env_or("E2E_INSTRUCTOR_EMAIL", "e2e-instructor@athenemy.test");
    let student_email = env_or("E2E_STUDENT_EMAIL", "e2e-student@athenemy.test");

    let admin = ensure_user("E2E Admin", &admin_email, Role::Admin, &password).await?;
    let instructor = ensure_user("E2E Instructor", &instructor_email, Role::Instructor, &password).await?;
    let student = ensure_user("E2E Student", &student_email, Role::Student, &password).await?;

    if let Some(organization) = Organization::query()
        .filter(Organization::slug.eq("academy"))
        .first()
        .await?
    {
        for (member, org_role) in [
            (&admin, OrganizationRole::Owner),
            (&instructor, OrganizationRole::Instructor),
            (&student, OrganizationRole::Member),
        ] {
            let exists = OrganizationMembership::query()
                .filter(OrganizationMembership::organization_id.eq(organization.id))
                .filter(OrganizationMembership::user_id.eq(member.id))
                .exists()
                .await?;
            if !exists {
                create!(OrganizationMembership {
                    organization_id: organization.id,
                    user_id: member.id,
                    role: org_role,
                })
                .await?;
            }
        }
    }

    if let Some(course) = Course::query()
        .filter(Course::slug.eq("learning-design-foundations"))
        .first()
        .await?
    {
        actions::enrollments::enroll(&student, &course, "self").await?;
    }

    Ok(())
}

async fn ensure_user(name: &str, email: &str, role: Role, password: &str) -> laravel::Result<User> {
    if let Some(existing) = User::query().filter(User::email.eq(email)).first().await? {
        return Ok(existing);
    }

    create!(User::factory() {
        name,
        email,
        role,
        password,
    })
    .await
}

fn env_or(key: &str, default: &str) -> String {
    std::env::var(key)
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| default.to_owned())
}
