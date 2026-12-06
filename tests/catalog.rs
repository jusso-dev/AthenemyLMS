use app::actions::learning;
use app::models::{
    Certificate, Course, CourseCategory, CourseSection, CourseVisibility, Enrollment, EnrollmentStatus, Lesson,
    Organization, OrganizationMembership, User,
};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn published_course(title: &str) -> laravel::Result<Course> {
    create!(Course::factory().published() { title, subtitle: format!("{title} subtitle") }).await
}

#[laravel::test]
async fn guests_can_browse_the_catalogue(app: Application) -> laravel::Result<()> {
    published_course("Visible Course").await?;
    create!(Course::factory() { title: "Draft Course" }).await?;
    create!(Course::factory().published() { title: "Hidden Course", visibility: CourseVisibility::Hidden }).await?;

    app.get("/courses")
        .await
        .assert_ok()
        .assert_inertia()
        .component("catalog/Index")
        .has_count("courses.data", 1)
        .equals("courses.data.0.title", "Visible Course")
        .equals("courses.total", 1);

    Ok(())
}

#[laravel::test]
async fn the_catalogue_filters_by_search_category_level_and_price(app: Application) -> laravel::Result<()> {
    let design = create!(CourseCategory::factory() { name: "Design", slug: "design" }).await?;
    create!(Course::factory().published() { title: "Rust for Designers", category_id: design.id, level: "Advanced" })
        .await?;
    create!(Course::factory().published() { title: "Rust Basics", subtitle: "Learn the borrow checker", level: "Beginner" }).await?;
    create!(Course::factory().published().priced(2500) { title: "Pottery", subtitle: "Wheel throwing", level: "Intermediate" }).await?;

    app.get("/courses?search=rust")
        .await
        .assert_inertia()
        .has_count("courses.data", 2);
    app.get("/courses?search=borrow")
        .await
        .assert_inertia()
        .has_count("courses.data", 1);
    app.get("/courses?category=design")
        .await
        .assert_inertia()
        .has_count("courses.data", 1)
        .equals("courses.data.0.title", "Rust for Designers")
        .has_count("categories", 1);
    app.get("/courses?level=Beginner")
        .await
        .assert_inertia()
        .has_count("courses.data", 1);
    app.get("/courses?price=paid")
        .await
        .assert_inertia()
        .has_count("courses.data", 1)
        .equals("courses.data.0.title", "Pottery");
    app.get("/courses?level=bogus&price=nope")
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("courses.data", 3)
        .equals("filters.level", json!(null));

    Ok(())
}

#[laravel::test]
async fn the_catalogue_paginates_in_a_stable_order(app: Application) -> laravel::Result<()> {
    Course::factory().published().count(14).create().await?;

    let page_one = std::cell::RefCell::new(Vec::new());
    let page_two = std::cell::RefCell::new(Vec::new());
    let ids = |data: &Vec<serde_json::Value>| data.iter().filter_map(|item| item["id"].as_i64()).collect::<Vec<_>>();

    app.get("/courses")
        .await
        .assert_inertia()
        .has_count("courses.data", 12)
        .equals("courses.last_page", 2)
        .satisfies("courses.data", |data: Vec<serde_json::Value>| {
            *page_one.borrow_mut() = ids(&data);
            true
        });
    app.get("/courses?page=2")
        .await
        .assert_inertia()
        .has_count("courses.data", 2)
        .satisfies("courses.data", |data: Vec<serde_json::Value>| {
            *page_two.borrow_mut() = ids(&data);
            true
        });

    let (page_one, page_two) = (page_one.into_inner(), page_two.into_inner());
    assert!(page_two.iter().all(|id| !page_one.contains(id)));

    Ok(())
}

#[laravel::test]
async fn organisation_courses_are_listed_only_for_members(app: Application) -> laravel::Result<()> {
    let organization = Organization::factory().create().await?;
    create!(Course::factory().published() {
        title: "Members Only",
        organization_id: organization.id,
        visibility: CourseVisibility::Organization,
        slug: "members-only",
    })
    .await?;
    let member = User::factory().create().await?;
    create!(OrganizationMembership {
        organization_id: organization.id,
        user_id: member.id
    })
    .await?;
    let outsider = User::factory().create().await?;

    app.get("/courses").await.assert_inertia().has_count("courses.data", 0);
    app.get("/courses")
        .acting_as(&outsider)
        .await
        .assert_inertia()
        .has_count("courses.data", 0);
    app.get("/courses")
        .acting_as(&member)
        .await
        .assert_inertia()
        .has_count("courses.data", 1);

    app.get("/courses/members-only").await.assert_not_found();
    app.get("/courses/members-only")
        .acting_as(&outsider)
        .await
        .assert_not_found();
    app.get("/courses/members-only").acting_as(&member).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn the_course_page_shows_the_curriculum_with_previews(app: Application) -> laravel::Result<()> {
    let course = create!(Course::factory().published() { slug: "intro", title: "Intro", duration_minutes: 90 }).await?;
    let section = create!(CourseSection {
        course: &course,
        title: "Week 1",
        position: 0
    })
    .await?;
    create!(Lesson {
        section: &section,
        title: "Welcome",
        slug: "welcome",
        preview: true,
        position: 0
    })
    .await?;
    create!(Lesson {
        section: &section,
        title: "Deep dive",
        slug: "deep-dive",
        position: 1
    })
    .await?;
    create!(Lesson {
        section: &section,
        title: "Secret",
        slug: "secret",
        visible: false,
        position: 2
    })
    .await?;

    app.get("/courses/intro")
        .await
        .assert_ok()
        .assert_inertia()
        .component("catalog/Show")
        .equals("course.title", "Intro")
        .equals("lesson_count", 2)
        .has_count("sections.0.lessons", 2)
        .equals("sections.0.lessons.0.preview", true)
        .equals("sections.0.lessons.1.preview", false)
        .equals("viewer.signed_in", false)
        .missing("course.enrollment_key");

    Ok(())
}

#[laravel::test]
async fn drafts_are_hidden_from_the_public_but_visible_to_their_instructor(app: Application) -> laravel::Result<()> {
    let course = create!(Course::factory() { slug: "draft-course" }).await?;
    let instructor = User::find_or_fail(course.instructor_id).await?;

    app.get("/courses/draft-course").await.assert_not_found();
    app.get("/courses/draft-course")
        .acting_as(&instructor)
        .await
        .assert_ok();
    app.get("/courses/missing").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn guests_must_log_in_to_enrol(app: Application) -> laravel::Result<()> {
    published_course("Free").await?;
    let course = Course::query().first().await?.or_abort(500)?;

    app.post(format!("/courses/{}/enrollment", course.slug))
        .await
        .assert_redirect_to("/login");
    app.assert_database_count("enrollments", 0).await;

    Ok(())
}

#[laravel::test]
async fn learners_can_enrol_in_free_courses(app: Application) -> laravel::Result<()> {
    let course = create!(Course::factory().published() { slug: "free-course" }).await?;
    let user = User::factory().create().await?;

    app.post("/courses/free-course/enrollment")
        .acting_as(&user)
        .await
        .assert_redirect_to("/learn/free-course");

    app.assert_database_has(
        "enrollments",
        json!({ "user_id": user.id, "course_id": course.id, "status": "active", "method": "self" }),
    )
    .await;
    app.assert_database_has(
        "learning_events",
        json!({ "type": "enrollment.created", "user_id": user.id, "course_id": course.id }),
    )
    .await;

    app.post("/courses/free-course/enrollment")
        .acting_as(&user)
        .await
        .assert_redirect_to("/learn/free-course");
    app.assert_database_count("enrollments", 1).await;

    Ok(())
}

#[laravel::test]
async fn paid_courses_send_learners_to_checkout(app: Application) -> laravel::Result<()> {
    create!(Course::factory().published().priced(4900) { slug: "paid-course" }).await?;
    let user = User::factory().create().await?;

    app.post("/courses/paid-course/enrollment")
        .acting_as(&user)
        .await
        .assert_redirect_to("/courses/paid-course/checkout");
    app.assert_database_count("enrollments", 0).await;

    Ok(())
}

#[laravel::test]
async fn enrolment_keys_are_checked(app: Application) -> laravel::Result<()> {
    let course = create!(Course::factory().published() { slug: "keyed", enrollment_key: "OPEN-SESAME" }).await?;
    let user = User::factory().create().await?;

    app.post("/courses/keyed/enrollment")
        .acting_as(&user)
        .from("/courses/keyed")
        .await
        .assert_redirect_back_with_errors(&["enrollment_key"]);

    app.post("/courses/keyed/enrollment")
        .acting_as(&user)
        .from("/courses/keyed")
        .form([("enrollment_key", "wrong")])
        .await
        .assert_redirect_back_with_errors(&["enrollment_key"]);
    app.assert_database_count("enrollments", 0).await;

    app.post("/courses/keyed/enrollment")
        .acting_as(&user)
        .form([("enrollment_key", "OPEN-SESAME")])
        .await
        .assert_redirect_to("/learn/keyed");
    app.assert_database_has("enrollments", json!({ "user_id": user.id, "course_id": course.id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn closed_self_enrolment_is_refused(app: Application) -> laravel::Result<()> {
    create!(Course::factory().published() { slug: "closed", self_enrollment: false }).await?;
    let user = User::factory().create().await?;

    app.post("/courses/closed/enrollment")
        .acting_as(&user)
        .from("/courses/closed")
        .await
        .assert_redirect_back_with_errors(&["enrollment_key"]);
    app.assert_database_count("enrollments", 0).await;

    Ok(())
}

#[laravel::test]
async fn unlisted_courses_cannot_be_enrolled_in(app: Application) -> laravel::Result<()> {
    create!(Course::factory() { slug: "draft" }).await?;
    let user = User::factory().create().await?;

    app.post("/courses/draft/enrollment")
        .acting_as(&user)
        .await
        .assert_not_found();
    app.assert_database_count("enrollments", 0).await;

    Ok(())
}

#[laravel::test]
async fn static_pages_render(app: Application) {
    app.get("/about")
        .await
        .assert_ok()
        .assert_inertia()
        .component("catalog/About");
    app.get("/pricing")
        .await
        .assert_ok()
        .assert_inertia()
        .component("catalog/Pricing");
    app.get("/certificates/verify")
        .await
        .assert_ok()
        .assert_inertia()
        .component("catalog/certificates/Verify");
}

#[laravel::test]
async fn the_verify_form_redirects_to_the_certificate(app: Application) {
    app.get("/certificates/verify?number=ath-2026-abc")
        .await
        .assert_redirect_to("/certificates/ATH-2026-ABC");
}

#[laravel::test]
async fn certificates_can_be_verified_publicly(app: Application) -> laravel::Result<()> {
    let learner = create!(User::factory() { name: "Sam Q Student" }).await?;
    let course = create!(Course::factory().published() { title: "Verified Course" }).await?;
    let instructor = User::find_or_fail(course.instructor_id).await?;
    create!(Enrollment {
        user_id: learner.id,
        course_id: course.id,
        status: EnrollmentStatus::Completed
    })
    .await?;
    let certificate = learning::issue_certificate(&learner, &course).await?;

    app.get(format!("/certificates/{}", certificate.certificate_number))
        .await
        .assert_ok()
        .assert_inertia()
        .component("catalog/certificates/Show")
        .equals("certificate.status", "valid")
        .equals("certificate.learner", "Sam S.")
        .equals("certificate.course", "Verified Course")
        .equals("certificate.issuer", instructor.name.as_str());

    app.get(format!(
        "/certificates/{}",
        certificate.certificate_number.to_lowercase()
    ))
    .await
    .assert_inertia()
    .equals("certificate.status", "valid");

    Ok(())
}

#[laravel::test]
async fn revoked_and_unknown_certificates_are_reported(app: Application) -> laravel::Result<()> {
    let learner = User::factory().create().await?;
    let course = published_course("Revoked Course").await?;
    let mut certificate = learning::issue_certificate(&learner, &course).await?;
    laravel::model::update!(certificate {
        revoked_at: laravel::now()
    })
    .await?;

    app.get(format!("/certificates/{}", certificate.certificate_number))
        .await
        .assert_inertia()
        .equals("certificate.status", "revoked")
        .has("certificate.revoked_at");

    app.get("/certificates/ATH-0000-NOPE")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("certificate.status", "not_found")
        .equals("certificate.learner", json!(null));

    assert!(Certificate::generate_number().starts_with("ATH-"));

    Ok(())
}
