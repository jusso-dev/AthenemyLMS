use app::http::handlers::authoring::{courses, curriculum, lessons};
use app::models::{
    Assessment, AssessmentQuestion, Course, CourseLifecycleEvent, CourseSection, CourseStatus, Enrollment,
    EnrollmentStatus, Lesson, LessonResource, Organization, OrganizationMembership, OrganizationRole, User,
};
use app::seeders;
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;

async fn instructor() -> laravel::Result<User> {
    User::factory().instructor().create().await
}

async fn course_for(owner: &User) -> laravel::Result<Course> {
    create!(Course::factory() { instructor: owner }).await
}

async fn outline(course: &Course, lessons: usize) -> laravel::Result<(CourseSection, Vec<Lesson>)> {
    let section = create!(CourseSection::factory() { course: course }).await?;
    let mut created = Vec::new();
    for position in 0..lessons {
        created.push(create!(Lesson::factory() { section: &section, position: position as i32 }).await?);
    }

    Ok((section, created))
}

async fn member(organization: &Organization, role: OrganizationRole) -> laravel::Result<User> {
    let user = User::factory().create().await?;
    create!(OrganizationMembership {
        organization_id: organization.id,
        user_id: user.id,
        role
    })
    .await?;

    Ok(user)
}

fn course_form<'a>(title: &'a str, extra: &[(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
    let mut fields = vec![
        ("title", title),
        ("level", "Beginner"),
        ("currency", "usd"),
        ("visibility", "public"),
        ("format", "topics"),
        ("self_enrollment", "1"),
        ("certificates_enabled", "1"),
    ];
    fields.extend_from_slice(extra);
    fields
}

// --- Access -----------------------------------------------------------------------------------

#[laravel::test]
async fn guests_are_sent_to_login(app: Application) {
    app.get("/dashboard/courses").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn students_cannot_reach_course_management(app: Application) -> laravel::Result<()> {
    let student = User::factory().create().await?;

    app.get("/dashboard/courses")
        .acting_as(&student)
        .await
        .assert_forbidden();
    app.get("/dashboard/courses/create")
        .acting_as(&student)
        .await
        .assert_forbidden();
    app.post("/dashboard/courses")
        .acting_as(&student)
        .form(course_form("Sneaky course", &[]))
        .await
        .assert_forbidden();
    app.assert_database_missing("courses", json!({ "title": "Sneaky course" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn other_instructors_get_not_found_for_foreign_courses(app: Application) -> laravel::Result<()> {
    let owner = instructor().await?;
    let stranger = instructor().await?;
    let course = course_for(&owner).await?;

    app.get(route!(courses::edit, &course)?)
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.get(route!(curriculum::show, &course)?)
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.put(route!(courses::update, &course)?)
        .acting_as(&stranger)
        .form(course_form("Hijacked", &[]))
        .await
        .assert_not_found();
    app.post(format!("/dashboard/courses/{}/publication", course.slug))
        .acting_as(&stranger)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn organisation_instructors_manage_org_courses(app: Application) -> laravel::Result<()> {
    let organization = Organization::factory().create().await?;
    let owner = instructor().await?;
    let colleague = member(&organization, OrganizationRole::Instructor).await?;
    let learner = member(&organization, OrganizationRole::Member).await?;
    let course = create!(Course::factory() { instructor: &owner, organization_id: organization.id }).await?;

    app.get(route!(courses::edit, &course)?)
        .acting_as(&colleague)
        .await
        .assert_ok();
    app.get("/dashboard/courses")
        .acting_as(&colleague)
        .await
        .assert_inertia()
        .component("authoring/Courses/Index")
        .has_count("courses.data", 1)
        .equals("courses.data.0.id", course.id);
    app.get(route!(courses::edit, &course)?)
        .acting_as(&learner)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_course_list_filters_by_status_and_counts_enrolments(app: Application) -> laravel::Result<()> {
    let owner = instructor().await?;
    let draft = course_for(&owner).await?;
    let live = create!(Course::factory().published() { instructor: &owner }).await?;
    Course::factory().create().await?;
    let learner = User::factory().create().await?;
    create!(Enrollment {
        user_id: learner.id,
        course_id: live.id
    })
    .await?;

    app.get("/dashboard/courses?status=published")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .has_count("courses.data", 1)
        .equals("courses.data.0.id", live.id)
        .equals("courses.data.0.enrollments", 1)
        .equals("counts.all", 2)
        .equals("counts.draft", 1);

    app.get("/dashboard/courses")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .has_count("courses.data", 2)
        .satisfies("courses.data", |rows: Vec<serde_json::Value>| {
            rows.iter().any(|row| row["id"] == draft.id)
        });

    Ok(())
}

// --- Create & update --------------------------------------------------------------------------

#[laravel::test]
async fn instructors_create_draft_courses_with_generated_slugs(app: Application) -> laravel::Result<()> {
    let owner = instructor().await?;
    create!(Course::factory() { slug: "intro-to-rust" }).await?;

    app.post("/dashboard/courses")
        .acting_as(&owner)
        .form(course_form(
            "Intro to Rust",
            &[("price", "19.99"), ("starts_on", "2027-01-10")],
        ))
        .await
        .assert_redirect();

    let course = Course::first_where(Course::title.eq("Intro to Rust"))
        .await?
        .expect("course created");
    assert_eq!(course.slug, "intro-to-rust-2");
    assert_eq!(course.status, CourseStatus::Draft);
    assert_eq!(course.instructor_id, owner.id);
    assert_eq!(course.price_cents, 1999);
    assert!(course.starts_at.is_some());
    app.assert_database_has(
        "course_lifecycle_events",
        json!({ "course_id": course.id, "action": "created" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn course_creation_validates_input(app: Application) -> laravel::Result<()> {
    let owner = instructor().await?;

    app.post("/dashboard/courses")
        .acting_as(&owner)
        .from("/dashboard/courses/create")
        .form(course_form(
            "No",
            &[
                ("slug", "Bad Slug"),
                ("price", "-5"),
                ("starts_on", "2027-02-01"),
                ("ends_on", "2027-01-01"),
            ],
        ))
        .await
        .assert_invalid(&["title", "slug", "price"]);

    app.post("/dashboard/courses")
        .acting_as(&owner)
        .from("/dashboard/courses/create")
        .form(course_form(
            "Valid title",
            &[("starts_on", "2027-02-01"), ("ends_on", "2027-01-01")],
        ))
        .await
        .assert_invalid(&["ends_on"]);

    Ok(())
}

#[laravel::test]
async fn instructors_cannot_create_courses_for_foreign_organisations(app: Application) -> laravel::Result<()> {
    let owner = instructor().await?;
    let foreign = Organization::factory().create().await?;
    let organization_id = foreign.id.to_string();

    app.post("/dashboard/courses")
        .acting_as(&owner)
        .from("/dashboard/courses/create")
        .form(course_form("Foreign course", &[("organization_id", &organization_id)]))
        .await
        .assert_invalid(&["organization_id"]);

    let organization = Organization::factory().create().await?;
    let org_instructor = member(&organization, OrganizationRole::Instructor).await?;
    let organization_id = organization.id.to_string();

    app.post("/dashboard/courses")
        .acting_as(&org_instructor)
        .form(course_form(
            "Org course",
            &[("organization_id", &organization_id), ("visibility", "organization")],
        ))
        .await
        .assert_redirect();
    app.assert_database_has(
        "courses",
        json!({ "title": "Org course", "organization_id": organization.id }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn course_settings_update(app: Application) -> laravel::Result<()> {
    let owner = instructor().await?;
    let course = course_for(&owner).await?;

    app.put(route!(courses::update, &course)?)
        .acting_as(&owner)
        .form(course_form(
            "Renamed course",
            &[
                ("slug", "renamed-course"),
                ("enrollment_key", "secret"),
                ("visibility", "hidden"),
            ],
        ))
        .await
        .assert_redirect();

    let course = Course::find_or_fail(course.id).await?;
    assert_eq!(course.title, "Renamed course");
    assert_eq!(course.slug, "renamed-course");
    assert_eq!(course.enrollment_key.as_deref(), Some("secret"));
    assert!(!course.completion_tracking);

    Ok(())
}

// --- Lifecycle --------------------------------------------------------------------------------

#[laravel::test]
async fn publishing_is_blocked_until_the_course_is_ready(app: Application) -> laravel::Result<()> {
    let owner = instructor().await?;
    let course = course_for(&owner).await?;
    let publication = format!("/dashboard/courses/{}/publication", course.slug);

    app.post(&publication)
        .acting_as(&owner)
        .from(&route!(courses::edit, &course)?)
        .await
        .assert_invalid(&["publish"]);
    assert_eq!(Course::find_or_fail(course.id).await?.status, CourseStatus::Draft);

    outline(&course, 1).await?;

    app.post(&publication).acting_as(&owner).await.assert_redirect();
    let published = Course::find_or_fail(course.id).await?;
    assert_eq!(published.status, CourseStatus::Published);
    assert!(published.published_at.is_some());
    app.assert_database_has(
        "course_lifecycle_events",
        json!({ "course_id": course.id, "action": "published", "from_status": "draft", "to_status": "published" }),
    )
    .await;

    app.delete(&publication).acting_as(&owner).await.assert_redirect();
    assert_eq!(Course::find_or_fail(course.id).await?.status, CourseStatus::Draft);

    Ok(())
}

#[laravel::test]
async fn archiving_and_restoring_courses(app: Application) -> laravel::Result<()> {
    let owner = instructor().await?;
    let course =
        create!(Course::factory().published() { instructor: &owner, auto_enroll_future_members: true }).await?;
    let archive = format!("/dashboard/courses/{}/archive", course.slug);

    app.post(&archive).acting_as(&owner).await.assert_redirect();
    let archived = Course::find_or_fail(course.id).await?;
    assert_eq!(archived.status, CourseStatus::Archived);
    assert_eq!(archived.archived_by_id, Some(owner.id));
    assert!(!archived.auto_enroll_future_members);

    app.delete(&archive).acting_as(&owner).await.assert_redirect();
    let restored = Course::find_or_fail(course.id).await?;
    assert_eq!(restored.status, CourseStatus::Draft);
    assert!(restored.archived_at.is_none());
    assert_eq!(
        CourseLifecycleEvent::query()
            .filter(CourseLifecycleEvent::course_id.eq(course.id))
            .count()
            .await?,
        2
    );

    Ok(())
}

#[laravel::test]
async fn only_drafts_without_learners_can_be_deleted(app: Application) -> laravel::Result<()> {
    let owner = instructor().await?;
    let course = course_for(&owner).await?;
    let learner = User::factory().create().await?;
    let enrollment = create!(Enrollment {
        user_id: learner.id,
        course_id: course.id
    })
    .await?;

    app.delete(route!(courses::destroy, &course)?)
        .acting_as(&owner)
        .form([("confirm_title", course.title.as_str())])
        .await
        .assert_invalid(&["confirm_title"]);
    app.assert_model_exists(&course).await;

    enrollment.delete().await?;
    app.delete(route!(courses::destroy, &course)?)
        .acting_as(&owner)
        .form([("confirm_title", "wrong")])
        .await
        .assert_invalid(&["confirm_title"]);

    app.delete(route!(courses::destroy, &course)?)
        .acting_as(&owner)
        .form([("confirm_title", course.title.as_str())])
        .await
        .assert_redirect_to(route!(courses::index)?);
    app.assert_model_missing(&course).await;
    app.assert_database_has(
        "course_lifecycle_events",
        json!({ "action": "deleted", "actor_id": owner.id }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn duplicating_copies_the_outline_as_a_draft(app: Application) -> laravel::Result<()> {
    let owner = instructor().await?;
    let course = create!(Course::factory().published() { instructor: &owner }).await?;
    outline(&course, 2).await?;

    app.post(format!("/dashboard/courses/{}/duplicates", course.slug))
        .acting_as(&owner)
        .await
        .assert_redirect();

    let copy = Course::first_where(Course::title.eq(format!("{} (copy)", course.title)))
        .await?
        .expect("copy");
    assert_eq!(copy.status, CourseStatus::Draft);
    assert_ne!(copy.slug, course.slug);
    let sections = CourseSection::query()
        .filter(CourseSection::course_id.eq(copy.id))
        .pluck(CourseSection::id)
        .await?;
    assert_eq!(
        Lesson::query()
            .filter(Lesson::section_id.is_in(sections))
            .count()
            .await?,
        2
    );

    Ok(())
}

// --- Curriculum -------------------------------------------------------------------------------

#[laravel::test]
async fn sections_and_lessons_are_managed_inside_the_course(app: Application) -> laravel::Result<()> {
    let owner = instructor().await?;
    let course = course_for(&owner).await?;

    app.post(format!("/dashboard/courses/{}/sections", course.slug))
        .acting_as(&owner)
        .form([("title", "Week 1"), ("visible", "1")])
        .await
        .assert_redirect_to(route!(curriculum::show, &course)?);
    let section = CourseSection::first_where(CourseSection::course_id.eq(course.id))
        .await?
        .expect("section");
    assert_eq!(section.position, 0);

    let section_id = section.id.to_string();
    app.post(format!("/dashboard/courses/{}/lessons", course.slug))
        .acting_as(&owner)
        .form([("section_id", section_id.as_str()), ("title", "Hello, world!")])
        .await
        .assert_redirect();
    let lesson = Lesson::first_where(Lesson::section_id.eq(section.id))
        .await?
        .expect("lesson");
    assert_eq!(lesson.slug, "hello-world");

    app.put(route!(lessons::update, &course, &lesson)?)
        .acting_as(&owner)
        .form([
            ("title", "Hello, world!"),
            ("slug", "hello-world"),
            ("content", "# Welcome\n\nRead **this**."),
            ("duration_minutes", "12"),
            ("preview", "1"),
            ("visible", "1"),
            ("available_from", "2027-03-01T09:00:00Z"),
        ])
        .await
        .assert_redirect();
    let lesson = Lesson::find_or_fail(lesson.id).await?;
    assert_eq!(lesson.duration_minutes, 12);
    assert!(lesson.preview);
    assert!(lesson.available_from.is_some());

    app.get(route!(curriculum::show, &course)?)
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("authoring/Curriculum/Show")
        .has_count("sections", 1)
        .equals("sections.0.lessons.0.has_content", true);

    Ok(())
}

#[laravel::test]
async fn lessons_cannot_be_added_to_another_courses_section(app: Application) -> laravel::Result<()> {
    let owner = instructor().await?;
    let course = course_for(&owner).await?;
    let (foreign_section, foreign_lessons) = outline(&course_for(&instructor().await?).await?, 1).await?;
    let section_id = foreign_section.id.to_string();

    app.post(format!("/dashboard/courses/{}/lessons", course.slug))
        .acting_as(&owner)
        .form([("section_id", section_id.as_str()), ("title", "Sneaky lesson")])
        .await
        .assert_invalid(&["section_id"]);
    app.get(route!(lessons::edit, &course, &foreign_lessons[0])?)
        .acting_as(&owner)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_outline_reorders_and_moves_lessons_between_sections(app: Application) -> laravel::Result<()> {
    let owner = instructor().await?;
    let course = course_for(&owner).await?;
    let (first, first_lessons) = outline(&course, 2).await?;
    let (second, second_lessons) = outline(&course, 1).await?;
    laravel::model::update!(Lesson::query().filter(Lesson::id.eq(second_lessons[0].id)) {
        slug: &first_lessons[1].slug,
    })
    .await?;

    app.put(route!(curriculum::update, &course)?)
        .acting_as(&owner)
        .json(json!({
            "sections": [
                { "id": second.id, "lessons": [first_lessons[1].id, second_lessons[0].id] },
                { "id": first.id, "lessons": [first_lessons[0].id] },
            ]
        }))
        .await
        .assert_redirect();

    assert_eq!(CourseSection::find_or_fail(second.id).await?.position, 0);
    assert_eq!(CourseSection::find_or_fail(first.id).await?.position, 1);
    let moved = Lesson::find_or_fail(first_lessons[1].id).await?;
    assert_eq!((moved.section_id, moved.position), (second.id, 0));
    assert_eq!(moved.slug, format!("{}-2", first_lessons[1].slug));
    assert_eq!(Lesson::find_or_fail(second_lessons[0].id).await?.position, 1);

    app.put(route!(curriculum::update, &course)?)
        .acting_as(&owner)
        .json(json!({ "sections": [{ "id": first.id, "lessons": [first_lessons[0].id] }] }))
        .await
        .assert_invalid(&["sections"]);

    Ok(())
}

#[laravel::test]
async fn lesson_videos_accept_known_providers_and_uploads(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let owner = instructor().await?;
    let course = course_for(&owner).await?;
    let (_, lessons) = outline(&course, 1).await?;
    let video = format!("/dashboard/courses/{}/lessons/{}/video", course.slug, lessons[0].id);

    app.post(&video)
        .acting_as(&owner)
        .form([("video_url", "https://example.com/not-a-video")])
        .await
        .assert_invalid(&["video_url"]);

    app.post(&video)
        .acting_as(&owner)
        .form([("video_url", "https://www.youtube.com/watch?v=dQw4w9WgXcQ")])
        .await
        .assert_redirect();
    assert_eq!(
        Lesson::find_or_fail(lessons[0].id).await?.video_provider.as_deref(),
        Some("youtube")
    );

    app.post(&video)
        .acting_as(&owner)
        .attach("video", Attachment::from_data(fake_mp4(), "intro.mp4"))
        .await
        .assert_redirect();
    let lesson = Lesson::find_or_fail(lessons[0].id).await?;
    assert_eq!(lesson.video_provider.as_deref(), Some("upload"));
    disk.assert_exists(lesson.video_asset_key.as_deref().expect("stored key"))
        .await;

    app.post(&video)
        .acting_as(&owner)
        .attach("video", Attachment::from_data(b"not a video".to_vec(), "intro.mp4"))
        .await
        .assert_invalid(&["video"]);

    Ok(())
}

#[laravel::test]
async fn lesson_resources_accept_links_and_files(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let owner = instructor().await?;
    let course = course_for(&owner).await?;
    let (_, lessons) = outline(&course, 1).await?;
    let resources = format!("/dashboard/courses/{}/lessons/{}/resources", course.slug, lessons[0].id);

    app.post(&resources)
        .acting_as(&owner)
        .form([("title", "Slides"), ("url", "https://example.com/slides")])
        .await
        .assert_redirect();
    app.post(&resources)
        .acting_as(&owner)
        .form([("title", "Workbook")])
        .attach("file", Attachment::from_data(fake_pdf(), "workbook.pdf"))
        .await
        .assert_redirect();
    app.post(&resources)
        .acting_as(&owner)
        .form([("title", "Script")])
        .attach("file", Attachment::from_data(b"#!/bin/sh\necho hi".to_vec(), "run.sh"))
        .await
        .assert_invalid(&["file"]);

    let stored = LessonResource::first_where(LessonResource::title.eq("Workbook"))
        .await?
        .expect("resource");
    disk.assert_exists(stored.file_key.as_deref().expect("key")).await;
    assert_eq!(
        LessonResource::query()
            .filter(LessonResource::lesson_id.eq(lessons[0].id))
            .count()
            .await?,
        2
    );

    Ok(())
}

// --- Import / export --------------------------------------------------------------------------

#[laravel::test]
async fn exports_import_back_as_draft_copies(app: Application) -> laravel::Result<()> {
    let owner = instructor().await?;
    let course = create!(Course::factory().published() { instructor: &owner }).await?;
    let (_, lessons) = outline(&course, 2).await?;
    create!(LessonResource {
        lesson_id: lessons[0].id,
        title: "Guide",
        file_url: "https://cdn.test/guide.pdf"
    })
    .await?;

    let response = app
        .get(format!("/dashboard/courses/{}/export", course.slug))
        .acting_as(&owner)
        .await;
    response
        .assert_ok()
        .assert_download(&format!("{}.athenemy-course.json", course.slug));
    let exported = response.text();
    assert!(exported.contains("athenemy.course.v1"));

    app.post("/dashboard/courses/import")
        .acting_as(&owner)
        .attach("file", Attachment::from_data(exported.into_bytes(), "course.json"))
        .await
        .assert_redirect();

    let imported = Course::query()
        .filter(Course::title.eq(course.title.as_str()) & Course::id.ne(course.id))
        .first()
        .await?
        .expect("imported course");
    assert_eq!(imported.status, CourseStatus::Draft);
    assert_eq!(imported.instructor_id, owner.id);
    assert_ne!(imported.slug, course.slug);
    let sections = CourseSection::query()
        .filter(CourseSection::course_id.eq(imported.id))
        .pluck(CourseSection::id)
        .await?;
    let imported_lessons = Lesson::query()
        .filter(Lesson::section_id.is_in(sections))
        .pluck(Lesson::id)
        .await?;
    assert_eq!(imported_lessons.len(), 2);
    assert_eq!(
        LessonResource::query()
            .filter(LessonResource::lesson_id.is_in(imported_lessons))
            .count()
            .await?,
        1
    );

    Ok(())
}

#[laravel::test]
async fn imports_reject_unknown_formats(app: Application) -> laravel::Result<()> {
    let owner = instructor().await?;
    let bogus = json!({ "format": "other.v9", "exported_at": "", "course": { "title": "Nope", "slug": "nope" } });

    app.post("/dashboard/courses/import")
        .acting_as(&owner)
        .attach(
            "file",
            Attachment::from_data(bogus.to_string().into_bytes(), "course.json"),
        )
        .await
        .assert_invalid(&["file"]);

    let student = User::factory().create().await?;
    app.post("/dashboard/courses/import")
        .acting_as(&student)
        .attach("file", Attachment::from_data(b"{}".to_vec(), "course.json"))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn exports_are_private_to_course_managers(app: Application) -> laravel::Result<()> {
    let course = course_for(&instructor().await?).await?;

    app.get(format!("/dashboard/courses/{}/export", course.slug))
        .acting_as(&instructor().await?)
        .await
        .assert_not_found();

    Ok(())
}

// --- Library ----------------------------------------------------------------------------------

#[laravel::test]
async fn the_library_lists_seeded_templates(app: Application) -> laravel::Result<()> {
    app.seed(seeders::course_templates).await;
    let owner = instructor().await?;

    app.get("/dashboard/library")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("authoring/Library/Index")
        .has_count("templates", 15);

    app.get("/dashboard/library?category=Policy")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .has_count("templates", 1);

    Ok(())
}

#[laravel::test]
async fn using_a_template_creates_an_org_course_with_lessons_and_a_quiz(app: Application) -> laravel::Result<()> {
    app.seed(seeders::course_templates).await;
    let organization = Organization::factory().create().await?;
    let admin = member(&organization, OrganizationRole::Admin).await?;
    let organization_id = organization.id.to_string();
    let adopt = "/dashboard/library/phishing-awareness/adoptions";

    app.post(adopt)
        .acting_as(&admin)
        .form([("organization_id", organization_id.as_str()), ("required", "1")])
        .await
        .assert_redirect();

    let course = Course::first_where(Course::source_template_id.eq("phishing-awareness"))
        .await?
        .expect("course");
    assert_eq!(course.organization_id, Some(organization.id));
    assert_eq!(course.source_template_version, Some(2));
    assert_eq!(course.template_category.as_deref(), Some("Security Awareness"));
    assert!(course.required_for_members);
    assert_eq!(course.status, CourseStatus::Draft);

    let sections = CourseSection::query()
        .filter(CourseSection::course_id.eq(course.id))
        .pluck(CourseSection::id)
        .await?;
    assert_eq!(
        Lesson::query()
            .filter(Lesson::section_id.is_in(sections))
            .count()
            .await?,
        4
    );
    let assessment = Assessment::first_where(Assessment::course_id.eq(course.id))
        .await?
        .expect("assessment");
    assert!(assessment.required_for_completion);
    assert_eq!(
        AssessmentQuestion::query()
            .filter(AssessmentQuestion::assessment_id.eq(assessment.id))
            .count()
            .await?,
        7
    );

    app.post(adopt)
        .acting_as(&admin)
        .form([("organization_id", organization_id.as_str())])
        .await
        .assert_invalid(&["organization_id"]);

    let student = User::factory().create().await?;
    app.post(adopt).acting_as(&student).await.assert_forbidden();

    Ok(())
}

// --- Participants -----------------------------------------------------------------------------

#[laravel::test]
async fn instructors_manually_enrol_and_manage_participants(app: Application) -> laravel::Result<()> {
    let owner = instructor().await?;
    let course = course_for(&owner).await?;
    let learner = create!(User::factory() { email: "learner@example.com" }).await?;
    let participants = format!("/dashboard/courses/{}/participants", course.slug);

    app.post(&participants)
        .acting_as(&owner)
        .form([("email", "nobody@example.com")])
        .await
        .assert_invalid(&["email"]);

    app.post(&participants)
        .acting_as(&owner)
        .form([("email", "Learner@Example.com"), ("due_on", "2027-06-30")])
        .await
        .assert_redirect();
    let enrollment = Enrollment::find_for(learner.id, course.id).await?.expect("enrolled");
    assert_eq!(enrollment.method, "manual");
    assert!(enrollment.due_at.is_some());
    app.assert_database_has(
        "learning_events",
        json!({ "type": "enrollment.created", "user_id": learner.id }),
    )
    .await;

    app.get(&participants)
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("authoring/Participants/Index")
        .has_count("participants.data", 1)
        .equals("participants.data.0.email", "learner@example.com");

    app.put(format!("{participants}/{}", enrollment.id))
        .acting_as(&owner)
        .form([("status", "suspended")])
        .await
        .assert_redirect();
    let enrollment = Enrollment::find_or_fail(enrollment.id).await?;
    assert_eq!(enrollment.status, EnrollmentStatus::Suspended);
    assert!(enrollment.due_at.is_none());

    app.put(format!("{participants}/{}", enrollment.id))
        .acting_as(&owner)
        .form([("status", "cancelled")])
        .await
        .assert_redirect();
    assert_eq!(
        Enrollment::find_or_fail(enrollment.id).await?.status,
        EnrollmentStatus::Cancelled
    );

    Ok(())
}

#[laravel::test]
async fn participants_from_other_courses_are_not_found(app: Application) -> laravel::Result<()> {
    let owner = instructor().await?;
    let course = course_for(&owner).await?;
    let other = course_for(&owner).await?;
    let learner = User::factory().create().await?;
    let enrollment = create!(Enrollment {
        user_id: learner.id,
        course_id: other.id
    })
    .await?;

    app.put(format!(
        "/dashboard/courses/{}/participants/{}",
        course.slug, enrollment.id
    ))
    .acting_as(&owner)
    .form([("status", "suspended")])
    .await
    .assert_not_found();
    app.get(format!("/dashboard/courses/{}/participants", other.slug))
        .acting_as(&instructor().await?)
        .await
        .assert_not_found();

    Ok(())
}

fn fake_mp4() -> Vec<u8> {
    let mut bytes = vec![0x00, 0x00, 0x00, 0x18];
    bytes.extend_from_slice(b"ftypmp42");
    bytes.extend_from_slice(&[0x00, 0x00, 0x00, 0x00]);
    bytes.extend_from_slice(b"mp42isom");
    bytes.extend_from_slice(&[0u8; 64]);
    bytes
}

fn fake_pdf() -> Vec<u8> {
    b"%PDF-1.4\n1 0 obj<<>>endobj\ntrailer<<>>\n%%EOF\n".to_vec()
}

#[laravel::test]
async fn org_colleagues_cannot_move_courses_out_of_the_organisation(app: Application) -> laravel::Result<()> {
    let organization = Organization::factory().create().await?;
    let owner = member(&organization, OrganizationRole::Instructor).await?;
    let colleague = member(&organization, OrganizationRole::Instructor).await?;
    let course = create!(Course::factory() { instructor: &owner, organization_id: organization.id }).await?;

    app.put(route!(courses::update, &course)?)
        .acting_as(&colleague)
        .form(course_form("Moved away", &[]))
        .await
        .assert_invalid(&["organization_id"]);
    assert_eq!(
        Course::find_or_fail(course.id).await?.organization_id,
        Some(organization.id)
    );

    Ok(())
}
