use app::models::{
    Course, CourseCategory, CourseSection, Enrollment, Lesson, Organization, OrganizationMembership, OrganizationRole,
    User,
};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;

const DECK: &str = "tests/fixtures/presentations/photosynthesis.pptx";

async fn org_with(role: OrganizationRole) -> laravel::Result<(Organization, User)> {
    let organization = Organization::factory().create().await?;
    let user = User::factory().instructor().create().await?;
    create!(OrganizationMembership {
        organization_id: organization.id,
        user_id: user.id,
        role
    })
    .await?;

    Ok((organization, user))
}

// --- Categories -----------------------------------------------------------------------------------

#[laravel::test]
async fn site_admins_manage_global_categories_with_nesting(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.post("/dashboard/courses/categories")
        .acting_as(&admin)
        .form([("name", "Science")])
        .await
        .assert_redirect();
    let science = CourseCategory::first_where(CourseCategory::slug.eq("science"))
        .await?
        .expect("created");
    assert_eq!(science.organization_id, None);

    let parent = science.id.to_string();
    app.post("/dashboard/courses/categories")
        .acting_as(&admin)
        .form([("name", "Biology"), ("parent_id", parent.as_str())])
        .await
        .assert_redirect();
    let biology = CourseCategory::first_where(CourseCategory::slug.eq("biology"))
        .await?
        .expect("created");
    assert_eq!(biology.parent_id, Some(science.id));

    let child = biology.id.to_string();
    app.put(format!("/dashboard/courses/categories/{}", science.id))
        .acting_as(&admin)
        .form([("name", "Science"), ("parent_id", child.as_str())])
        .await
        .assert_invalid(&["parent_id"]);

    app.get("/dashboard/courses/categories")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("catalog/Categories")
        .has_count("categories", 2)
        .equals("categories.0.name", "Science")
        .equals("categories.1.path", "Science › Biology")
        .equals("categories.1.depth", 1);

    app.put(format!("/dashboard/courses/categories/{}", biology.id))
        .acting_as(&admin)
        .form([
            ("name", "Life sciences"),
            ("position", "4"),
            ("parent_id", parent.as_str()),
        ])
        .await
        .assert_redirect();
    let biology = CourseCategory::find_or_fail(biology.id).await?;
    assert_eq!((biology.name.as_str(), biology.position), ("Life sciences", 4));

    let course = create!(Course::factory() { category_id: science.id }).await?;
    app.delete(format!("/dashboard/courses/categories/{}", science.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    app.assert_database_missing("course_categories", json!({ "id": science.id }))
        .await;
    assert_eq!(CourseCategory::find_or_fail(biology.id).await?.parent_id, None);
    assert_eq!(Course::find_or_fail(course.id).await?.category_id, None);

    Ok(())
}

#[laravel::test]
async fn org_admins_manage_only_their_organisations_categories(app: Application) -> laravel::Result<()> {
    let (organization, admin) = org_with(OrganizationRole::Admin).await?;
    let (_, instructor) = org_with(OrganizationRole::Instructor).await?;
    let other = Organization::factory().create().await?;
    let global = create!(CourseCategory::factory() { name: "Global" }).await?;
    let theirs = create!(CourseCategory::factory() { organization_id: other.id }).await?;
    let org = organization.id.to_string();

    app.post("/dashboard/courses/categories")
        .acting_as(&admin)
        .form([("name", "Onboarding"), ("organization_id", org.as_str())])
        .await
        .assert_redirect();
    let mine = CourseCategory::first_where(CourseCategory::name.eq("Onboarding"))
        .await?
        .expect("created");
    assert_eq!(mine.organization_id, Some(organization.id));

    app.get("/dashboard/courses/categories")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("organization_id", organization.id)
        .has_count("categories", 1)
        .has_count("scopes", 1);

    app.post("/dashboard/courses/categories")
        .acting_as(&admin)
        .form([("name", "Sneaky")])
        .await
        .assert_not_found();
    let foreign_parent = theirs.id.to_string();
    app.post("/dashboard/courses/categories")
        .acting_as(&admin)
        .form([
            ("name", "Nested"),
            ("organization_id", org.as_str()),
            ("parent_id", foreign_parent.as_str()),
        ])
        .await
        .assert_invalid(&["parent_id"]);
    app.put(format!("/dashboard/courses/categories/{}", global.id))
        .acting_as(&admin)
        .form([("name", "Hijacked")])
        .await
        .assert_not_found();
    app.delete(format!("/dashboard/courses/categories/{}", theirs.id))
        .acting_as(&admin)
        .await
        .assert_not_found();
    app.get(format!("/dashboard/courses/categories?organization_id={}", other.id))
        .acting_as(&admin)
        .await
        .assert_not_found();

    app.get("/dashboard/courses/categories")
        .acting_as(&instructor)
        .await
        .assert_not_found();
    app.get("/dashboard/courses/categories").await.assert_redirect();

    Ok(())
}

#[laravel::test]
async fn the_catalogue_shows_the_category_tree_and_parent_filters_include_children(
    app: Application,
) -> laravel::Result<()> {
    let science = create!(CourseCategory::factory() { name: "Science", slug: "science" }).await?;
    let biology =
        create!(CourseCategory::factory() { name: "Biology", slug: "biology", parent_id: science.id }).await?;
    let _unused = create!(CourseCategory::factory() { name: "Empty", slug: "empty" }).await?;
    create!(Course::factory().published() { title: "Cells 101", category_id: biology.id }).await?;
    create!(Course::factory().published() { title: "Poetry", slug: "poetry" }).await?;

    app.get("/courses")
        .await
        .assert_inertia()
        .has_count("categories", 2)
        .equals("categories.0.slug", "science")
        .equals("categories.0.depth", 0)
        .equals("categories.1.slug", "biology")
        .equals("categories.1.depth", 1);

    app.get("/courses?category=science")
        .await
        .assert_inertia()
        .has_count("courses.data", 1)
        .equals("courses.data.0.title", "Cells 101");

    Ok(())
}

// --- Presentation import -------------------------------------------------------------------------

#[laravel::test]
async fn instructors_import_a_presentation_as_one_lesson_per_slide(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let instructor = User::factory().instructor().create().await?;

    app.post("/dashboard/courses/import/presentation")
        .acting_as(&instructor)
        .attach("presentation", Attachment::from_path(DECK))
        .await
        .assert_redirect();

    let course = Course::first_where(Course::instructor_id.eq(instructor.id))
        .await?
        .expect("course created");
    assert_eq!(course.title, "photosynthesis");
    assert!(!course.is_published());

    let section = CourseSection::first_where(CourseSection::course_id.eq(course.id))
        .await?
        .expect("section");
    let lessons = Lesson::query()
        .filter(Lesson::section_id.eq(section.id))
        .order_by(Lesson::position)
        .get()
        .await?;
    assert_eq!(lessons.len(), 2);
    assert_eq!(lessons[0].title, "Welcome to Photosynthesis");
    assert_eq!(lessons[1].title, "Key equation");

    let content = lessons[0].content.clone().unwrap_or_default();
    assert!(content.contains("- Chlorophyll"), "{content}");
    assert!(content.contains("### Speaker notes"), "{content}");
    let image = content
        .split("](")
        .nth(1)
        .and_then(|rest| rest.split(')').next())
        .expect("image link");
    disk.assert_exists(image.split("/storage/").nth(1).expect("public disk url"))
        .await;

    create!(Enrollment {
        user_id: instructor.id,
        course_id: course.id
    })
    .await?;
    app.get(format!("/learn/{}/lessons/{}", course.slug, lessons[1].id))
        .acting_as(&instructor)
        .await
        .assert_inertia()
        .satisfies("lesson.html", |html: String| {
            html.contains("&lt;script&gt;") && !html.contains("<script")
        });

    Ok(())
}

#[laravel::test]
async fn presentation_imports_reject_other_files_and_learners(app: Application) -> laravel::Result<()> {
    let instructor = User::factory().instructor().create().await?;
    let learner = User::factory().create().await?;

    app.post("/dashboard/courses/import/presentation")
        .acting_as(&instructor)
        .attach(
            "presentation",
            Attachment::from_data(b"not a zip".to_vec(), "deck.pptx"),
        )
        .await
        .assert_invalid(&["presentation"]);
    app.post("/dashboard/courses/import/presentation")
        .acting_as(&instructor)
        .attach("presentation", Attachment::from_path(DECK).named("deck.pdf"))
        .await
        .assert_invalid(&["presentation"]);
    app.post("/dashboard/courses/import/presentation")
        .acting_as(&learner)
        .attach("presentation", Attachment::from_path(DECK))
        .await
        .assert_forbidden();

    app.assert_database_count("courses", 0).await;

    Ok(())
}

// --- Markdown preview ----------------------------------------------------------------------------

#[laravel::test]
async fn lesson_previews_use_the_learner_renderer(app: Application) -> laravel::Result<()> {
    let owner = User::factory().instructor().create().await?;
    let course = create!(Course::factory() { instructor: &owner }).await?;
    let outsider = User::factory().instructor().create().await?;
    let url = format!("/dashboard/courses/{}/lesson-previews", course.slug);
    let markdown = "| A | B |\n| - | - |\n| 1 | 2 |\n\n- [x] done\n\n~~gone~~\n\n```rust\nfn main() {}\n```\n\n<img src=x onerror=alert(1)>";

    let html = app
        .post(&url)
        .acting_as(&owner)
        .json(json!({ "content": markdown }))
        .await
        .assert_ok()
        .json()["html"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(html.contains("<table>"), "{html}");
    assert!(html.contains("type=\"checkbox\""), "{html}");
    assert!(html.contains("<del>gone</del>"), "{html}");
    assert!(html.contains("hl-"), "{html}");
    assert!(!html.contains("onerror"), "{html}");

    app.post(&url)
        .acting_as(&outsider)
        .json(json!({ "content": markdown }))
        .await
        .assert_not_found();

    Ok(())
}
