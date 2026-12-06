use laravel::model::{create, update};
use serde_json::json;

use crate::actions::{organizations, portal};
use crate::models::{
    Course, Organization, OrganizationMembership, OrganizationRole, PortalBlock, PortalBlockType, PortalPage,
    PortalPageType, User,
};

/// Seeds "Athenemy Academy" with the demo users and a published portal.
pub async fn seed() -> laravel::Result<()> {
    let organization = create!(Organization {
        name: "Athenemy Academy",
        slug: "academy",
        support_email: "support@athenemy.test",
    })
    .await?;

    update!(Course::query().filter(Course::organization_id.is_null()) {
        organization_id: organization.id,
    })
    .await?;

    for (email, role) in [
        ("admin@athenemy.test", OrganizationRole::Owner),
        ("instructor@athenemy.test", OrganizationRole::Instructor),
        ("student@athenemy.test", OrganizationRole::Member),
    ] {
        let member = user(email).await?;
        create!(OrganizationMembership {
            organization_id: organization.id,
            user_id: member.id,
            role,
        })
        .await?;
    }

    let mut privacy = organizations::privacy_settings(organization.id).await?;
    update!(privacy {
        allow_public_catalog: true,
        allow_public_certificates: true,
        data_retention_days: 730,
    })
    .await?;

    let mut site = portal::ensure(organization.id).await?;
    update!(site {
        primary_color: "#071A3D",
        accent_color: "#D4AF37",
        font_family: "serif",
    })
    .await?;
    customise_home(&site).await?;
    let about = portal::create_page(&site, PortalPageType::Custom, "about", "About the academy").await?;
    create!(PortalBlock {
        page_id: about.id,
        kind: PortalBlockType::RichText,
        position: 0,
        config: json!({
            "heading": "Wisdom, structured into courses",
            "body": "Athenemy Academy curates practical, mentor-led courses for teams and independent learners.",
        }),
    })
    .await?;
    portal::publish(site).await?;

    Ok(())
}

async fn customise_home(site: &crate::models::OrganizationPortal) -> laravel::Result<()> {
    let Some(home) = PortalPage::query()
        .filter(PortalPage::portal_id.eq(site.id))
        .filter(PortalPage::kind.eq(PortalPageType::Home))
        .first()
        .await?
    else {
        return Ok(());
    };

    if let Some(mut hero) = PortalBlock::query()
        .filter(PortalBlock::page_id.eq(home.id))
        .filter(PortalBlock::kind.eq(PortalBlockType::Hero))
        .first()
        .await?
    {
        update!(hero {
            config: json!({
                "eyebrow": "Athenemy Academy",
                "heading": "Learn with structure. Finish with confidence.",
                "body": "Mentor-designed courses with clear milestones, assessments and certificates.",
                "cta_label": "Browse courses",
                "cta_href": "courses",
            }),
        })
        .await?;
    }

    let position = portal::next_position(home.id).await?;
    portal::add_block(&home, PortalBlockType::Testimonials, position).await?;

    Ok(())
}

async fn user(email: &str) -> laravel::Result<User> {
    User::query()
        .filter(User::email.eq(email))
        .first()
        .await?
        .ok_or_else(|| laravel::Error::msg(format!("Seed user {email} is missing; run the default seeder first.")))
}
