use app::actions::activities::outline;
use app::actions::learning;
use app::models::{
    Assessment, AssessmentSubmission, Course, CourseGroup, CourseGroupMember, CourseModule, CourseSection, Enrollment,
    ExternalPackage, Lesson, PageActivity, UrlActivity, User,
};
use laravel::model::{create, update};
use laravel::testing::prelude::*;

struct Fixture {
    teacher: User,
    course: Course,
    section: CourseSection,
    intro: Lesson,
    locked: Lesson,
}

async fn fixture() -> laravel::Result<Fixture> {
    let teacher = User::factory().instructor().create().await?;
    let course = create!(Course::factory().published() { instructor: &teacher }).await?;
    let section = create!(CourseSection {
        course: &course,
        title: "Unit 1",
        position: 0
    })
    .await?;
    let intro = create!(Lesson {
        section: &section,
        title: "Intro",
        slug: "intro",
        content: "Hello",
        position: 0
    })
    .await?;
    let locked = create!(Lesson {
        section: &section,
        title: "Deep dive",
        slug: "deep-dive",
        content: "Secret content",
        position: 1
    })
    .await?;

    Ok(Fixture {
        teacher,
        course,
        section,
        intro,
        locked,
    })
}

async fn learner(course: &Course, email: Option<&str>) -> laravel::Result<User> {
    let user = match email {
        Some(email) => create!(User::factory() { email }).await?,
        None => User::factory().create().await?,
    };
    create!(Enrollment {
        user_id: user.id,
        course_id: course.id
    })
    .await?;
    Ok(user)
}

async fn module_for(course: &Course, kind: &str, ref_id: i64) -> laravel::Result<CourseModule> {
    outline::reconcile(course.id).await?;
    CourseModule::query()
        .filter(CourseModule::course_id.eq(course.id) & CourseModule::kind.eq(kind) & CourseModule::ref_id.eq(ref_id))
        .first_or_fail()
        .await
}

async fn restrict(module: &CourseModule, rule: serde_json::Value) -> laravel::Result<()> {
    let mut module = module.clone();
    update!(module {
        restrictions: Some(rule)
    })
    .await?;
    Ok(())
}

fn lesson_url(course: &Course, lesson: &Lesson) -> String {
    format!("/learn/{}/lessons/{}", course.slug, lesson.id)
}

#[laravel::test]
async fn a_lesson_unlocks_after_its_prerequisite_is_completed(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let user = learner(&fixture.course, None).await?;
    let intro = module_for(&fixture.course, "lesson", fixture.intro.id).await?;
    let locked = module_for(&fixture.course, "lesson", fixture.locked.id).await?;
    restrict(
        &locked,
        json!({ "op": "and", "show": true, "conditions": [
            { "type": "completion", "module_id": intro.id, "need": "complete" }
        ]}),
    )
    .await?;

    let response = app
        .get(lesson_url(&fixture.course, &fixture.locked))
        .acting_as(&user)
        .await;
    response.assert_forbidden();
    assert!(response.text().contains("Available after you complete Intro"));

    app.post(format!("{}/completion", lesson_url(&fixture.course, &fixture.locked)))
        .acting_as(&user)
        .await
        .assert_forbidden();
    assert!(
        !app::models::LessonProgress::completed_lesson_ids(user.id, fixture.course.id)
            .await?
            .contains(&fixture.locked.id),
        "a locked lesson can't be completed by posting directly"
    );

    app.get(format!("/learn/{}", fixture.course.slug))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("sections.0.activities.1.available", false)
        .equals("sections.0.activities.1.reason", "Available after you complete Intro")
        .equals("next_lesson", fixture.intro.id);

    app.get(lesson_url(&fixture.course, &fixture.intro))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("next", serde_json::Value::Null);

    learning::complete_lesson(&user, &fixture.course, &fixture.intro).await?;
    app.get(lesson_url(&fixture.course, &fixture.locked))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("lesson.title", "Deep dive");

    app.get(lesson_url(&fixture.course, &fixture.locked))
        .acting_as(&fixture.teacher)
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn hidden_restrictions_remove_the_activity_and_404_direct_urls(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let user = learner(&fixture.course, None).await?;
    let locked = module_for(&fixture.course, "lesson", fixture.locked.id).await?;
    restrict(
        &locked,
        json!({ "op": "and", "show": false, "conditions": [
            { "type": "profile", "field": "email", "operator": "ends_with", "value": "@staff.example" }
        ]}),
    )
    .await?;

    app.get(lesson_url(&fixture.course, &fixture.locked))
        .acting_as(&user)
        .await
        .assert_not_found();
    app.get(format!("/learn/{}", fixture.course.slug))
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("sections.0.activities", 1);

    let staff = learner(&fixture.course, Some("kim@staff.example")).await?;
    app.get(lesson_url(&fixture.course, &fixture.locked))
        .acting_as(&staff)
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn nested_and_or_sets_are_enforced_on_the_server(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let intro = module_for(&fixture.course, "lesson", fixture.intro.id).await?;
    let locked = module_for(&fixture.course, "lesson", fixture.locked.id).await?;
    let blue = create!(CourseGroup {
        course_id: fixture.course.id,
        name: "Blue"
    })
    .await?;
    restrict(
        &locked,
        json!({ "op": "and", "show": true, "conditions": [
            { "type": "completion", "module_id": intro.id, "need": "complete" },
            { "type": "set", "op": "or", "show": true, "conditions": [
                { "type": "group", "group_id": blue.id },
                { "type": "profile", "field": "email", "operator": "ends_with", "value": "@acme.test" }
            ]}
        ]}),
    )
    .await?;

    let outsider = learner(&fixture.course, Some("sam@other.test")).await?;
    let acme = learner(&fixture.course, Some("ada@acme.test")).await?;
    let grouped = learner(&fixture.course, Some("lee@other.test")).await?;
    create!(CourseGroupMember {
        course_group_id: blue.id,
        user_id: grouped.id
    })
    .await?;

    for user in [&outsider, &acme, &grouped] {
        learning::complete_lesson(user, &fixture.course, &fixture.intro).await?;
    }

    app.get(lesson_url(&fixture.course, &fixture.locked))
        .acting_as(&outsider)
        .await
        .assert_forbidden();
    app.get(lesson_url(&fixture.course, &fixture.locked))
        .acting_as(&acme)
        .await
        .assert_ok();
    app.get(lesson_url(&fixture.course, &fixture.locked))
        .acting_as(&grouped)
        .await
        .assert_ok();

    let fresh = learner(&fixture.course, Some("new@acme.test")).await?;
    app.get(lesson_url(&fixture.course, &fixture.locked))
        .acting_as(&fresh)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn assessments_pages_links_and_packages_are_gated_too(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let user = learner(&fixture.course, None).await?;
    let intro = module_for(&fixture.course, "lesson", fixture.intro.id).await?;
    let rule = json!({ "op": "and", "show": true, "conditions": [
        { "type": "completion", "module_id": intro.id, "need": "complete" }
    ]});

    let quiz = create!(Assessment {
        course_id: fixture.course.id,
        section_id: Some(fixture.section.id),
        title: "Quiz"
    })
    .await?;
    restrict(&module_for(&fixture.course, "assessment", quiz.id).await?, rule.clone()).await?;
    let page = create!(PageActivity {
        course_id: fixture.course.id,
        title: "Page",
        body: "Hidden text"
    })
    .await?;
    let page_module = outline::add(
        &fixture.teacher,
        &fixture.course,
        &fixture.section,
        "page",
        Some(page.id),
        None,
    )
    .await?;
    restrict(&page_module, rule.clone()).await?;
    let link = create!(UrlActivity {
        course_id: fixture.course.id,
        title: "Link",
        url: "https://example.com"
    })
    .await?;
    let link_module = outline::add(
        &fixture.teacher,
        &fixture.course,
        &fixture.section,
        "url",
        Some(link.id),
        None,
    )
    .await?;
    restrict(&link_module, rule.clone()).await?;
    let package = create!(ExternalPackage {
        course_id: fixture.course.id,
        uploaded_by_id: fixture.teacher.id,
        title: "Sim",
        storage_key: "scorm/1",
        launch_path: "index.html",
    })
    .await?;
    restrict(&module_for(&fixture.course, "scorm", package.id).await?, rule).await?;

    let slug = &fixture.course.slug;
    app.get(format!("/learn/{slug}/assessments/{}", quiz.id))
        .acting_as(&user)
        .await
        .assert_forbidden();
    app.post(format!("/learn/{slug}/assessments/{}/attempts", quiz.id))
        .acting_as(&user)
        .await
        .assert_forbidden();
    let response = app
        .get(format!("/learn/{slug}/pages/{}", page.id))
        .acting_as(&user)
        .await;
    response.assert_forbidden();
    assert!(!response.text().contains("Hidden text"));
    app.get(format!("/learn/{slug}/links/{}", link.id))
        .acting_as(&user)
        .await
        .assert_forbidden();
    app.get(format!("/learn/{slug}/packages/{}", package.id))
        .acting_as(&user)
        .await
        .assert_forbidden();
    app.post(format!("/learn/{slug}/packages/{}/sessions", package.id))
        .acting_as(&user)
        .await
        .assert_forbidden();

    learning::complete_lesson(&user, &fixture.course, &fixture.intro).await?;
    app.get(format!("/learn/{slug}/assessments/{}", quiz.id))
        .acting_as(&user)
        .await
        .assert_ok();
    app.get(format!("/learn/{slug}/pages/{}", page.id))
        .acting_as(&user)
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn grade_ranges_and_failed_attempts_open_remedial_work(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let user = learner(&fixture.course, None).await?;
    let quiz = create!(Assessment {
        course_id: fixture.course.id,
        section_id: Some(fixture.section.id),
        title: "Diagnostic"
    })
    .await?;
    let quiz_module = module_for(&fixture.course, "assessment", quiz.id).await?;
    let remedial = module_for(&fixture.course, "lesson", fixture.locked.id).await?;
    restrict(
        &remedial,
        json!({ "op": "and", "show": true, "conditions": [
            { "type": "grade", "module_id": quiz_module.id, "max": 60.0 }
        ]}),
    )
    .await?;

    app.get(lesson_url(&fixture.course, &fixture.locked))
        .acting_as(&user)
        .await
        .assert_forbidden();
    create!(AssessmentSubmission {
        assessment_id: quiz.id,
        user_id: user.id,
        score: 45,
        passed: false
    })
    .await?;
    app.get(lesson_url(&fixture.course, &fixture.locked))
        .acting_as(&user)
        .await
        .assert_ok();

    let strong = learner(&fixture.course, None).await?;
    create!(AssessmentSubmission {
        assessment_id: quiz.id,
        user_id: strong.id,
        score: 95,
        passed: true
    })
    .await?;
    app.get(lesson_url(&fixture.course, &fixture.locked))
        .acting_as(&strong)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn dates_and_section_rules_apply(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let user = learner(&fixture.course, None).await?;
    let mut locked = module_for(&fixture.course, "lesson", fixture.locked.id).await?;
    let tomorrow = (laravel::now() + 1.days()).timestamp();
    update!(locked {
        available_from: tomorrow
    })
    .await?;

    let response = app
        .get(lesson_url(&fixture.course, &fixture.locked))
        .acting_as(&user)
        .await;
    response.assert_forbidden();
    assert!(response.text().contains("Available from"));
    app.travel(2.days());
    app.get(lesson_url(&fixture.course, &fixture.locked))
        .acting_as(&user)
        .await
        .assert_ok();

    let second = create!(CourseSection {
        course: &fixture.course,
        title: "Unit 2",
        position: 1
    })
    .await?;
    let gated = create!(Lesson {
        section: &second,
        title: "Unit 2 lesson",
        slug: "u2",
        content: "x"
    })
    .await?;
    let mut section = second.clone();
    update!(section {
        restrictions: Some(json!({ "op": "and", "show": true, "conditions": [
            { "type": "group", "group_id": null }
        ]}))
    })
    .await?;

    app.get(lesson_url(&fixture.course, &gated))
        .acting_as(&user)
        .await
        .assert_forbidden();
    app.get(format!("/learn/{}", fixture.course.slug))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("sections.1.available", false)
        .equals("sections.1.reason", "Available to members of a group");

    Ok(())
}

#[laravel::test]
async fn teachers_cannot_save_rules_that_point_outside_the_course(app: Application) -> laravel::Result<()> {
    let other = fixture().await?;
    let fixture = fixture().await?;
    let locked = module_for(&fixture.course, "lesson", fixture.locked.id).await?;
    let foreign = module_for(&other.course, "lesson", other.intro.id).await?;
    let foreign_group = create!(CourseGroup {
        course_id: other.course.id,
        name: "Theirs"
    })
    .await?;
    let url = format!("/dashboard/courses/{}/activities/{}", fixture.course.slug, locked.id);
    let save = |rule: serde_json::Value| {
        app.put(&url).acting_as(&fixture.teacher).form([
            ("completion_mode", "manual".to_owned()),
            ("visible", "1".to_owned()),
            ("restrictions", rule.to_string()),
        ])
    };

    save(json!({ "op": "and", "conditions": [{ "type": "completion", "module_id": foreign.id, "need": "complete" }] }))
        .await
        .assert_invalid(&["restrictions"]);
    save(json!({ "op": "and", "conditions": [{ "type": "completion", "module_id": locked.id, "need": "complete" }] }))
        .await
        .assert_invalid(&["restrictions"]);
    save(json!({ "op": "and", "conditions": [{ "type": "group", "group_id": foreign_group.id }] }))
        .await
        .assert_invalid(&["restrictions"]);
    save(json!({ "op": "xor", "conditions": [] }))
        .await
        .assert_invalid(&["restrictions"]);
    save(json!({ "op": "and", "conditions": [{ "type": "set", "op": "or", "conditions": [{ "type": "set", "op": "or", "conditions": [
        { "type": "set", "op": "or", "conditions": [{ "type": "set", "op": "or", "conditions": [{ "type": "group", "group_id": null }] }] }
    ] }] }] }))
    .await
    .assert_invalid(&["restrictions"]);

    let intro = module_for(&fixture.course, "lesson", fixture.intro.id).await?;
    save(json!({ "op": "and", "show": false, "conditions": [{ "type": "completion", "module_id": intro.id, "need": "complete" }] }))
        .await
        .assert_redirect();
    let saved = CourseModule::find_or_fail(locked.id).await?;
    assert_eq!(saved.restrictions.expect("saved")["show"], false);

    Ok(())
}

#[laravel::test]
async fn external_lti_activities_join_the_outline_and_obey_restrictions(app: Application) -> laravel::Result<()> {
    use app::models::{LtiLink, LtiTool};

    let fixture = fixture().await?;
    let user = learner(&fixture.course, None).await?;
    let tool = create!(LtiTool {
        name: "Mock Tool",
        client_id: "client-1",
        issuer: "https://tool.test",
        jwks_url: "https://tool.test/jwks",
        login_url: "https://tool.test/login",
        launch_url: "https://tool.test/launch",
        deployment_id: "dep-1",
    })
    .await?;
    let link = create!(LtiLink {
        lti_tool_id: tool.id,
        course_id: fixture.course.id,
        section_id: Some(fixture.section.id),
        title: "Simulation",
        resource_link_id: "rl-sim",
    })
    .await?;

    let intro = module_for(&fixture.course, "lesson", fixture.intro.id).await?;
    let external = module_for(&fixture.course, "lti", link.id).await?;
    assert_eq!(external.section_id, fixture.section.id);
    restrict(
        &external,
        json!({ "op": "and", "show": true, "conditions": [
            { "type": "completion", "module_id": intro.id, "need": "complete" }
        ]}),
    )
    .await?;

    let page = format!("/learn/{}/tools/{}", fixture.course.slug, link.id);
    app.get(&page).acting_as(&user).await.assert_forbidden();
    app.post(format!("{page}/launch"))
        .acting_as(&user)
        .await
        .assert_forbidden();

    learning::complete_lesson(&user, &fixture.course, &fixture.intro).await?;
    app.get(&page).acting_as(&user).await.assert_ok();

    Ok(())
}
