use app::actions::learning;
use app::models::{
    Assessment, AssessmentSubmission, Certificate, Course, CourseSection, Enrollment, EnrollmentStatus,
    ExternalPackage, ExternalPackageAttempt, Lesson, LessonProgress, User,
};
use laravel::model::create;
use laravel::testing::prelude::*;

struct Fixture {
    course: Course,
    lessons: Vec<Lesson>,
}

async fn course_with_lessons(slug: &str, count: usize) -> laravel::Result<Fixture> {
    let course = create!(Course::factory().published() { slug, title: format!("Course {slug}") }).await?;
    let section = create!(CourseSection {
        course: &course,
        title: "Section one",
        position: 0
    })
    .await?;

    let mut lessons = Vec::with_capacity(count);
    for position in 0..count {
        lessons.push(
            create!(Lesson {
                section: &section,
                title: format!("Lesson {}", position + 1),
                slug: format!("lesson-{}", position + 1),
                content: "## Heading\n\nSome **bold** text.\n\n<script>alert('x')</script>",
                position: position as i32,
                preview: position == 0,
            })
            .await?,
        );
    }

    Ok(Fixture { course, lessons })
}

async fn enrol(user: &User, course: &Course) -> laravel::Result<Enrollment> {
    create!(Enrollment {
        user_id: user.id,
        course_id: course.id
    })
    .await
}

fn lesson_url(fixture: &Fixture, index: usize) -> String {
    format!("/learn/{}/lessons/{}", fixture.course.slug, fixture.lessons[index].id)
}

fn completion_url(fixture: &Fixture, index: usize) -> String {
    format!("{}/completion", lesson_url(fixture, index))
}

#[laravel::test]
async fn guests_are_sent_to_login_for_learner_pages(app: Application) -> laravel::Result<()> {
    let fixture = course_with_lessons("guest", 2).await?;

    app.get("/dashboard/my-courses").await.assert_redirect_to("/login");
    app.get("/learn/guest").await.assert_redirect_to("/login");
    app.get("/learn/guest/certificate").await.assert_redirect_to("/login");
    app.post(completion_url(&fixture, 0)).await.assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn non_enrolled_learners_cannot_open_the_course(app: Application) -> laravel::Result<()> {
    let fixture = course_with_lessons("private", 2).await?;
    let stranger = User::factory().create().await?;

    app.get("/learn/private").acting_as(&stranger).await.assert_not_found();
    app.get(lesson_url(&fixture, 1))
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.post(completion_url(&fixture, 0))
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.get("/learn/private/certificate")
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.get("/learn/private/certificate/pdf")
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.assert_database_count("lesson_progress", 0).await;

    Ok(())
}

#[laravel::test]
async fn cancelled_enrolments_lose_access(app: Application) -> laravel::Result<()> {
    let fixture = course_with_lessons("cancelled", 1).await?;
    let user = User::factory().create().await?;
    create!(Enrollment {
        user_id: user.id,
        course_id: fixture.course.id,
        status: EnrollmentStatus::Cancelled
    })
    .await?;

    app.get("/learn/cancelled").acting_as(&user).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn preview_lessons_are_open_to_everyone(app: Application) -> laravel::Result<()> {
    let fixture = course_with_lessons("preview", 2).await?;
    let stranger = User::factory().create().await?;

    app.get(lesson_url(&fixture, 0))
        .await
        .assert_ok()
        .assert_inertia()
        .component("learning/Lesson")
        .equals("access", "preview")
        .equals("next", json!(null));

    app.get(lesson_url(&fixture, 0)).acting_as(&stranger).await.assert_ok();
    app.get(lesson_url(&fixture, 1))
        .await
        .assert_redirect_to("/courses/preview");
    app.assert_database_count("lesson_progress", 0).await;

    Ok(())
}

#[laravel::test]
async fn lessons_from_another_course_are_not_found(app: Application) -> laravel::Result<()> {
    let mine = course_with_lessons("mine", 1).await?;
    let other = course_with_lessons("other", 1).await?;
    let user = User::factory().create().await?;
    enrol(&user, &mine.course).await?;

    app.get(format!("/learn/mine/lessons/{}", other.lessons[0].id))
        .acting_as(&user)
        .await
        .assert_not_found();
    app.post(format!("/learn/mine/lessons/{}/completion", other.lessons[0].id))
        .acting_as(&user)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_course_home_shows_progress_and_next_lesson(app: Application) -> laravel::Result<()> {
    let fixture = course_with_lessons("home", 3).await?;
    let user = User::factory().create().await?;
    enrol(&user, &fixture.course).await?;
    learning::complete_lesson(&user, &fixture.course, &fixture.lessons[0]).await?;
    create!(Assessment {
        course_id: fixture.course.id,
        title: "Final quiz",
        required_for_completion: true
    })
    .await?;

    app.get("/learn/home")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("learning/Course")
        .equals("progress", 33)
        .equals("next_lesson", fixture.lessons[1].id)
        .equals("sections.0.lessons.0.completed", true)
        .equals("sections.0.lessons.1.completed", false)
        .has_count("assessments", 1)
        .equals("assessments.0.required", true)
        .has_count("completion.missing_assessments", 1)
        .equals("certificate", json!(null));

    Ok(())
}

#[laravel::test]
async fn the_lesson_player_renders_safe_markdown_and_records_the_visit(app: Application) -> laravel::Result<()> {
    let fixture = course_with_lessons("player", 3).await?;
    let user = User::factory().create().await?;
    let enrollment = enrol(&user, &fixture.course).await?;
    let mut lesson = fixture.lessons[1].clone();
    laravel::model::update!(lesson {
        video_url: "https://www.youtube.com/watch?v=ysz5S6PUM-U"
    })
    .await?;

    app.get(lesson_url(&fixture, 1))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("learning/Lesson")
        .equals("access", "enrolled")
        .equals("lesson.video.src", "https://www.youtube-nocookie.com/embed/ysz5S6PUM-U")
        .satisfies("lesson.html", |html: String| {
            html.contains("<strong>bold</strong>") && !html.contains("<script")
        })
        .equals("previous.id", fixture.lessons[0].id)
        .equals("next.id", fixture.lessons[2].id);

    let progress = LessonProgress::query()
        .filter(LessonProgress::user_id.eq(user.id) & LessonProgress::lesson_id.eq(fixture.lessons[1].id))
        .first()
        .await?
        .or_abort(500)?;
    assert!(progress.completed_at.is_none());
    let enrollment = Enrollment::find_or_fail(enrollment.id).await?;
    assert!(enrollment.last_accessed_at.is_some());

    Ok(())
}

#[laravel::test]
async fn completing_a_lesson_records_progress_once(app: Application) -> laravel::Result<()> {
    let fixture = course_with_lessons("progress", 2).await?;
    let user = User::factory().create().await?;
    enrol(&user, &fixture.course).await?;

    app.post(completion_url(&fixture, 0))
        .acting_as(&user)
        .await
        .assert_redirect_to(lesson_url(&fixture, 0));
    app.post(completion_url(&fixture, 0))
        .acting_as(&user)
        .await
        .assert_redirect();

    app.assert_database_count("lesson_progress", 1).await;
    app.assert_database_count("learning_events", 1).await;
    app.assert_database_has(
        "learning_events",
        json!({ "type": "lesson.completed", "user_id": user.id }),
    )
    .await;
    app.assert_database_has(
        "enrollments",
        json!({ "user_id": user.id, "course_id": fixture.course.id, "status": "active" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn finishing_every_lesson_completes_the_course_and_issues_a_certificate(app: Application) -> laravel::Result<()> {
    let fixture = course_with_lessons("finish", 2).await?;
    let user = User::factory().create().await?;
    enrol(&user, &fixture.course).await?;

    app.post(completion_url(&fixture, 0))
        .acting_as(&user)
        .await
        .assert_redirect();
    assert!(Certificate::find_for(user.id, fixture.course.id).await?.is_none());

    app.post(completion_url(&fixture, 1))
        .acting_as(&user)
        .await
        .assert_redirect();

    let enrollment = Enrollment::find_for(user.id, fixture.course.id).await?.or_abort(500)?;
    assert_eq!(enrollment.status, EnrollmentStatus::Completed);
    assert!(enrollment.completed_at.is_some());

    let certificate = Certificate::find_for(user.id, fixture.course.id).await?.or_abort(500)?;
    let year = laravel::now().year();
    assert!(certificate.certificate_number.starts_with(&format!("ATH-{year}-")));
    assert_eq!(certificate.certificate_number.len(), format!("ATH-{year}-").len() + 10);

    app.assert_database_has(
        "learning_events",
        json!({ "type": "course.completed", "user_id": user.id }),
    )
    .await;
    app.assert_database_has(
        "learning_events",
        json!({ "type": "certificate.issued", "user_id": user.id }),
    )
    .await;

    learning::evaluate_completion(&user, &fixture.course).await?;
    app.assert_database_count("certificates", 1).await;
    app.assert_database_count("learning_events", 4).await;

    app.get("/learn/finish/certificate")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("learning/Certificate")
        .equals("certificate.number", certificate.certificate_number.as_str())
        .equals("certificate.recipient", user.name.as_str());

    let pdf = app.get("/learn/finish/certificate/pdf").acting_as(&user).await;
    pdf.assert_ok()
        .assert_download(&format!("{}.pdf", certificate.certificate_number))
        .assert_header("content-type", "application/pdf");

    app.get("/learn/finish")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("enrollment.status", "completed")
        .equals("certificate", certificate.certificate_number.as_str());

    Ok(())
}

#[laravel::test]
async fn courses_without_certificates_complete_without_issuing_one(app: Application) -> laravel::Result<()> {
    let fixture = course_with_lessons("no-cert", 1).await?;
    let mut course = fixture.course.clone();
    laravel::model::update!(course {
        certificates_enabled: false
    })
    .await?;
    let user = User::factory().create().await?;
    enrol(&user, &course).await?;

    app.post(completion_url(&fixture, 0))
        .acting_as(&user)
        .await
        .assert_redirect();

    app.assert_database_has("enrollments", json!({ "user_id": user.id, "status": "completed" }))
        .await;
    app.assert_database_count("certificates", 0).await;
    app.get("/learn/no-cert/certificate/pdf")
        .acting_as(&user)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn required_assessments_must_be_passed_before_completion(app: Application) -> laravel::Result<()> {
    let fixture = course_with_lessons("assessed", 1).await?;
    let user = User::factory().create().await?;
    enrol(&user, &fixture.course).await?;
    let quiz = create!(Assessment {
        course_id: fixture.course.id,
        title: "Required quiz",
        required_for_completion: true
    })
    .await?;
    create!(Assessment {
        course_id: fixture.course.id,
        title: "Optional survey"
    })
    .await?;

    app.post(completion_url(&fixture, 0))
        .acting_as(&user)
        .await
        .assert_redirect();
    app.assert_database_has("enrollments", json!({ "user_id": user.id, "status": "active" }))
        .await;

    create!(AssessmentSubmission {
        assessment_id: quiz.id,
        user_id: user.id,
        score: 40,
        passed: false
    })
    .await?;
    learning::evaluate_completion(&user, &fixture.course).await?;
    app.assert_database_has("enrollments", json!({ "user_id": user.id, "status": "active" }))
        .await;

    create!(AssessmentSubmission {
        assessment_id: quiz.id,
        user_id: user.id,
        score: 90,
        passed: true,
        attempt_number: 2
    })
    .await?;
    let certificate = learning::evaluate_completion(&user, &fixture.course).await?;

    assert!(certificate.is_some());
    app.assert_database_has("enrollments", json!({ "user_id": user.id, "status": "completed" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn ready_scorm_packages_must_be_completed(app: Application) -> laravel::Result<()> {
    let fixture = course_with_lessons("scorm", 1).await?;
    let user = User::factory().create().await?;
    enrol(&user, &fixture.course).await?;
    let package = create!(ExternalPackage {
        course_id: fixture.course.id,
        lesson_id: fixture.lessons[0].id,
        uploaded_by_id: fixture.course.instructor_id,
        title: "Simulation",
    })
    .await?;

    app.post(completion_url(&fixture, 0))
        .acting_as(&user)
        .await
        .assert_redirect();
    let completion = learning::completion(user.id, fixture.course.id).await?;
    assert_eq!(completion.missing_packages.len(), 1);
    assert!(!completion.is_complete());

    create!(ExternalPackageAttempt {
        external_package_id: package.id,
        user_id: user.id,
        course_id: fixture.course.id,
        completion_status: "completed",
    })
    .await?;
    learning::evaluate_completion(&user, &fixture.course).await?;

    app.assert_database_has("enrollments", json!({ "user_id": user.id, "status": "completed" }))
        .await;
    assert!(Certificate::find_for(user.id, fixture.course.id).await?.is_some());

    Ok(())
}

#[laravel::test]
async fn evaluate_completion_ignores_learners_without_access(_app: Application) -> laravel::Result<()> {
    let fixture = course_with_lessons("no-access", 1).await?;
    let user = User::factory().create().await?;

    assert!(learning::evaluate_completion(&user, &fixture.course).await?.is_none());
    assert!(Enrollment::find_for(user.id, fixture.course.id).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn my_courses_lists_and_filters_enrolments(app: Application) -> laravel::Result<()> {
    let active = course_with_lessons("active-course", 2).await?;
    let done = course_with_lessons("done-course", 1).await?;
    let user = User::factory().create().await?;
    enrol(&user, &active.course).await?;
    enrol(&user, &done.course).await?;
    learning::complete_lesson(&user, &done.course, &done.lessons[0]).await?;
    let other = User::factory().create().await?;
    enrol(&other, &course_with_lessons("not-mine", 1).await?.course).await?;

    app.get("/dashboard/my-courses")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("learning/MyCourses")
        .has_count("courses", 2)
        .equals("counts.completed", 1)
        .equals("counts.in_progress", 1);

    app.get("/dashboard/my-courses?status=completed")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("courses", 1)
        .equals("courses.0.slug", "done-course")
        .equals("courses.0.progress", 100)
        .has("courses.0.certificate_number");

    app.get("/dashboard/my-courses?status=in_progress")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("courses", 1)
        .equals("courses.0.slug", "active-course");

    app.get("/dashboard/my-courses?status=bogus")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("courses", 2);

    Ok(())
}

#[laravel::test]
async fn the_certificate_page_explains_what_is_missing(app: Application) -> laravel::Result<()> {
    course_with_lessons("pending", 2).await?;
    let course = Course::query()
        .filter(Course::slug.eq("pending"))
        .first()
        .await?
        .or_abort(500)?;
    let user = User::factory().create().await?;
    enrol(&user, &course).await?;

    app.get("/learn/pending/certificate")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("certificate", json!(null))
        .equals("completion.total_lessons", 2);
    app.get("/learn/pending/certificate/pdf")
        .acting_as(&user)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn instructors_can_preview_any_lesson_without_tracking(app: Application) -> laravel::Result<()> {
    let fixture = course_with_lessons("teach", 2).await?;
    let instructor = User::find_or_fail(fixture.course.instructor_id).await?;

    app.get(lesson_url(&fixture, 1))
        .acting_as(&instructor)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("access", "manager");
    app.post(completion_url(&fixture, 1))
        .acting_as(&instructor)
        .await
        .assert_not_found();
    app.assert_database_count("lesson_progress", 0).await;

    Ok(())
}

#[laravel::test]
async fn certificates_render_non_latin_names_with_embedded_fonts(app: Application) -> laravel::Result<()> {
    let fixture = course_with_lessons("unicode", 1).await?;
    let user = create!(User::factory() { name: "Zoë Łukasz 王小明" }).await?;
    enrol(&user, &fixture.course).await?;

    app.post(completion_url(&fixture, 0))
        .acting_as(&user)
        .await
        .assert_redirect();

    app.get("/learn/unicode/certificate")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("certificate.recipient", "Zoë Łukasz 王小明");

    let pdf = app.get("/learn/unicode/certificate/pdf").acting_as(&user).await;
    pdf.assert_ok().assert_header("content-type", "application/pdf");
    let text = pdf.text();
    assert!(text.starts_with("%PDF"));
    assert!(
        text.matches("FontFile2").count() >= 2,
        "expected Noto Sans and Noto Sans SC embedded"
    );

    Ok(())
}
