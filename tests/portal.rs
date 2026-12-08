use app::actions::{organizations, portal};
use app::models::{
    AuditLog, Course, Organization, OrganizationMembership, OrganizationPortal, OrganizationRole, PortalBlock,
    PortalBlockType, PortalPage, PortalPageType, PortalStatus, User,
};
use laravel::http::client::Attachment;
use laravel::model::{create, update};
use laravel::storage;
use laravel::testing::prelude::*;

async fn managed_portal() -> laravel::Result<(Organization, User, OrganizationPortal)> {
    let organization = Organization::factory().create().await?;
    let owner = User::factory().create().await?;
    create!(OrganizationMembership {
        organization_id: organization.id,
        user_id: owner.id,
        role: OrganizationRole::Owner,
    })
    .await?;
    let site = portal::ensure(organization.id).await?;

    Ok((organization, owner, site))
}

async fn home_page(site: &OrganizationPortal) -> laravel::Result<PortalPage> {
    Ok(PortalPage::query()
        .filter(PortalPage::portal_id.eq(site.id))
        .filter(PortalPage::kind.eq(PortalPageType::Home))
        .first()
        .await?
        .expect("home page"))
}

async fn hero(page: &PortalPage) -> laravel::Result<PortalBlock> {
    Ok(PortalBlock::query()
        .filter(PortalBlock::page_id.eq(page.id))
        .filter(PortalBlock::kind.eq(PortalBlockType::Hero))
        .first()
        .await?
        .expect("hero"))
}

#[laravel::test]
async fn new_portals_start_with_draft_pages_and_blocks(app: Application) -> laravel::Result<()> {
    let (organization, owner, site) = managed_portal().await?;

    app.get(format!("/dashboard/site?organization={}", organization.id))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("portal/Builder")
        .equals("portal.status", "draft")
        .has_count("pages", 2)
        .has_count("pages.0.blocks", 5);

    assert_eq!(site.status, PortalStatus::Draft);

    Ok(())
}

#[laravel::test]
async fn unpublished_portals_are_not_public(app: Application) -> laravel::Result<()> {
    let (organization, _, _) = managed_portal().await?;

    app.get(format!("/s/{}", organization.slug)).await.assert_not_found();
    app.get(format!("/embed/{}/courses", organization.slug))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn publishing_copies_drafts_and_public_pages_hide_later_drafts(app: Application) -> laravel::Result<()> {
    let (organization, owner, site) = managed_portal().await?;
    let home = home_page(&site).await?;
    let block = hero(&home).await?;

    app.put(format!("/dashboard/site/blocks/{}", block.id))
        .acting_as(&owner)
        .form([(
            "config",
            r#"{"heading":"Version one","cta_href":"courses","unknown":"dropped"}"#,
        )])
        .await
        .assert_redirect();
    app.post(format!(
        "/dashboard/organizations/{}/portal/publication",
        organization.id
    ))
    .acting_as(&owner)
    .await
    .assert_redirect();

    let published = hero(&home).await?;
    assert_eq!(
        published.published_config,
        Some(json!({ "heading": "Version one", "cta_href": "courses" }))
    );
    assert_eq!(
        OrganizationPortal::find_or_fail(site.id).await?.status,
        PortalStatus::Published
    );

    app.put(format!("/dashboard/site/blocks/{}", block.id))
        .acting_as(&owner)
        .form([("config", r#"{"heading":"Secret draft"}"#)])
        .await
        .assert_redirect();

    app.get(format!("/s/{}", organization.slug))
        .await
        .assert_inertia()
        .component("portal/Show")
        .equals("page.blocks.0.config.heading", "Version one")
        .equals("preview", false);

    app.get(format!("/dashboard/site/pages/{}/preview", home.id))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("page.blocks.0.config.heading", "Secret draft")
        .equals("preview", true);

    assert!(
        AuditLog::query()
            .filter(AuditLog::organization_id.eq(organization.id))
            .filter(AuditLog::action.eq("portal.published"))
            .exists()
            .await?
    );

    Ok(())
}

#[laravel::test]
async fn blocks_added_after_publishing_stay_hidden(app: Application) -> laravel::Result<()> {
    let (organization, owner, site) = managed_portal().await?;
    let home = home_page(&site).await?;
    portal::publish(site).await?;

    app.post(format!("/dashboard/site/pages/{}/blocks", home.id))
        .acting_as(&owner)
        .form([("kind", "testimonials")])
        .await
        .assert_redirect();

    app.get(format!("/s/{}", organization.slug))
        .await
        .assert_inertia()
        .has_count("page.blocks", 5);

    Ok(())
}

#[laravel::test]
async fn unsafe_links_in_block_config_are_rejected(app: Application) -> laravel::Result<()> {
    let (_, owner, site) = managed_portal().await?;
    let block = hero(&home_page(&site).await?).await?;

    app.put(format!("/dashboard/site/blocks/{}", block.id))
        .acting_as(&owner)
        .from("/dashboard/site")
        .form([("config", r#"{"heading":"x","cta_href":"javascript:alert(1)"}"#)])
        .await
        .assert_redirect_back_with_errors(&["config"]);

    Ok(())
}

#[laravel::test]
async fn blocks_can_be_reordered(app: Application) -> laravel::Result<()> {
    let (_, owner, site) = managed_portal().await?;
    let home = home_page(&site).await?;
    let first = hero(&home).await?;

    app.put(format!("/dashboard/site/blocks/{}/position", first.id))
        .acting_as(&owner)
        .form([("direction", "down")])
        .await
        .assert_redirect();

    let order = PortalBlock::query()
        .filter(PortalBlock::page_id.eq(home.id))
        .order_by(PortalBlock::position)
        .pluck(PortalBlock::kind)
        .await?;
    assert_eq!(order[0], PortalBlockType::FeaturedCourses);
    assert_eq!(order[1], PortalBlockType::Hero);

    Ok(())
}

#[laravel::test]
async fn other_tenants_cannot_edit_a_portal(app: Application) -> laravel::Result<()> {
    let (organization, _, site) = managed_portal().await?;
    let (_, outsider, _) = managed_portal().await?;
    let block = hero(&home_page(&site).await?).await?;

    app.put(format!("/dashboard/site/blocks/{}", block.id))
        .acting_as(&outsider)
        .form([("config", r#"{"heading":"Hijacked"}"#)])
        .await
        .assert_not_found();
    app.post(format!(
        "/dashboard/organizations/{}/portal/publication",
        organization.id
    ))
    .acting_as(&outsider)
    .await
    .assert_not_found();
    app.get(format!("/dashboard/site?organization={}", organization.id))
        .acting_as(&outsider)
        .await
        .assert_not_found();

    assert_ne!(hero(&home_page(&site).await?).await?.config["heading"], "Hijacked");

    Ok(())
}

#[laravel::test]
async fn theme_updates_store_colours_links_and_logo(app: Application) -> laravel::Result<()> {
    let (organization, owner, site) = managed_portal().await?;
    let disk = storage::fake("public")?;

    app.put(format!("/dashboard/organizations/{}/portal/theme", organization.id))
        .acting_as(&owner)
        .form([
            ("primary_color", "#112233"),
            ("accent_color", "#ffcc00"),
            ("font_family", "serif"),
            ("button_style", "pill"),
            ("theme_mode", "dark"),
            (
                "nav_links",
                "Home|\nCourses|courses\nEvil|javascript:alert(1)\nBlog|https://example.com/blog",
            ),
        ])
        .attach("logo", Attachment::fake_image("logo.png", 120, 40))
        .await
        .assert_redirect();

    let site = OrganizationPortal::find_or_fail(site.id).await?;
    assert_eq!(site.primary_color, "#112233");
    assert_eq!(site.button_style, "pill");
    assert_eq!(
        site.nav_links,
        json!([
            { "label": "Home", "href": "" },
            { "label": "Courses", "href": "courses" },
            { "label": "Blog", "href": "https://example.com/blog" },
        ])
    );
    let logo = site.logo_url.expect("logo stored");
    let path = logo.split("/storage/").nth(1).expect("public disk url");
    disk.assert_exists(path).await;

    Ok(())
}

#[laravel::test]
async fn public_catalog_respects_privacy_settings(app: Application) -> laravel::Result<()> {
    let (organization, owner, site) = managed_portal().await?;
    let course = create!(Course::factory().published() { organization_id: organization.id }).await?;
    portal::publish(site).await?;

    app.get(format!("/s/{}/courses", organization.slug))
        .await
        .assert_inertia()
        .component("portal/Show")
        .has_count("courses", 1);
    app.get(format!("/s/{}/courses/{}", organization.slug, course.slug))
        .await
        .assert_inertia()
        .component("portal/Course")
        .equals("course.id", course.id);

    let mut privacy = organizations::privacy_settings(organization.id).await?;
    update!(privacy {
        allow_public_catalog: false
    })
    .await?;

    app.get(format!("/s/{}/courses", organization.slug))
        .await
        .assert_not_found();
    app.get(format!("/s/{}/courses/{}", organization.slug, course.slug))
        .await
        .assert_not_found();
    app.get(format!("/embed/{}/courses", organization.slug))
        .await
        .assert_not_found();
    app.get(format!("/s/{}", organization.slug))
        .await
        .assert_inertia()
        .equals("catalog_visible", false)
        .has_count("courses", 0);
    app.get(format!("/s/{}/courses", organization.slug))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .has_count("courses", 1);

    Ok(())
}

#[laravel::test]
async fn portal_course_pages_only_show_this_organizations_published_courses(app: Application) -> laravel::Result<()> {
    let (organization, _, site) = managed_portal().await?;
    let (other, _, _) = managed_portal().await?;
    let draft = create!(Course::factory() { organization_id: organization.id }).await?;
    let foreign = create!(Course::factory().published() { organization_id: other.id }).await?;
    portal::publish(site).await?;

    app.get(format!("/s/{}/courses/{}", organization.slug, draft.slug))
        .await
        .assert_not_found();
    app.get(format!("/s/{}/courses/{}", organization.slug, foreign.slug))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn custom_pages_publish_under_their_slug(app: Application) -> laravel::Result<()> {
    let (organization, owner, site) = managed_portal().await?;

    app.post(format!("/dashboard/organizations/{}/portal/pages", organization.id))
        .acting_as(&owner)
        .form([("title", "About us"), ("slug", "about")])
        .await
        .assert_redirect();
    app.get(format!("/s/{}/p/about", organization.slug))
        .await
        .assert_not_found();

    portal::publish(OrganizationPortal::find_or_fail(site.id).await?).await?;

    app.get(format!("/s/{}/p/about", organization.slug))
        .await
        .assert_inertia()
        .equals("page.title", "About us");
    app.get(format!("/s/{}/p/home", organization.slug))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_embed_widget_can_be_framed_by_other_sites(app: Application) -> laravel::Result<()> {
    let (organization, _, site) = managed_portal().await?;
    create!(Course::factory().published() { organization_id: organization.id }).await?;
    portal::publish(site).await?;

    app.get(format!("/embed/{}/courses?limit=3&layout=list", organization.slug))
        .await
        .assert_header("content-security-policy", "frame-ancestors *")
        .assert_header_missing("x-frame-options")
        .assert_inertia()
        .component("portal/Embed")
        .equals("layout", "list")
        .has_count("courses", 1);

    app.get(format!("/s/{}", organization.slug))
        .await
        .assert_header("x-frame-options", "SAMEORIGIN");

    Ok(())
}

#[laravel::test]
async fn the_seeded_academy_portal_is_live(app: Application) -> laravel::Result<()> {
    app.seed(app::seeders::database).await;

    app.get("/s/academy")
        .await
        .assert_inertia()
        .component("portal/Show")
        .equals("organization.name", "Athenemy Academy")
        .equals(
            "page.blocks.0.config.heading",
            "Learn with structure. Finish with confidence.",
        );
    app.get("/s/academy/p/about").await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn e2e_seeder_is_idempotent_and_dummy_creds_authenticate(app: Application) -> laravel::Result<()> {
    app.seed(app::seeders::database).await;
    app.seed(app::seeders::e2e::e2e).await;

    for email in [
        "e2e-admin@athenemy.test",
        "e2e-instructor@athenemy.test",
        "e2e-student@athenemy.test",
    ] {
        let user = User::query()
            .filter(User::email.eq(email))
            .first()
            .await?
            .expect("dummy E2E user seeded");

        app.post("/login")
            .from("/login")
            .form([("email", email), ("password", app::seeders::e2e::DEFAULT_E2E_PASSWORD)])
            .await
            .assert_redirect()
            .assert_authenticated_as(&user);

        app.post("/logout").await.assert_redirect().assert_guest();
    }

    Ok(())
}
