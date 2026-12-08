use app::actions::activities::{self, outline};
use app::actions::developer::{NewApiKey, create_api_key};
use app::actions::learning;
use app::models::{
    Assessment, AssessmentSubmission, Certificate, Course, CourseModule, CourseSection, Enrollment, EnrollmentStatus,
    ExternalPackage, LearningEvent, Lesson, LiveSession, Organization, OrganizationMembership, OrganizationRole,
    PageActivity, UrlActivity, User,
};
use laravel::model::{create, update};
use laravel::testing::prelude::*;

struct Fixture {
    teacher: User,
    course: Course,
    first: CourseSection,
    second: CourseSection,
    lessons: Vec<Lesson>,
}

async fn fixture() -> laravel::Result<Fixture> {
    let teacher = User::factory().instructor().create().await?;
    let course = create!(Course::factory().published() { instructor: &teacher }).await?;
    let first = create!(CourseSection {
        course: &course,
        title: "Start here",
        position: 0
    })
    .await?;
    let second = create!(CourseSection {
        course: &course,
        title: "Go further",
        position: 1
    })
    .await?;
    let mut lessons = Vec::new();
    for (index, section) in [&first, &first, &second].into_iter().enumerate() {
        lessons.push(
            create!(Lesson {
                section: section,
                title: format!("Lesson {}", index + 1),
                slug: format!("lesson-{}", index + 1),
                content: "Body",
                position: index as i32,
            })
            .await?,
        );
    }

    Ok(Fixture {
        teacher,
        course,
        first,
        second,
        lessons,
    })
}

async fn learner(course: &Course) -> laravel::Result<User> {
    let user = User::factory().create().await?;
    create!(Enrollment {
        user_id: user.id,
        course_id: course.id
    })
    .await?;
    Ok(user)
}

async fn module(course: &Course, kind: &str, ref_id: i64) -> laravel::Result<CourseModule> {
    outline::reconcile(course.id).await?;
    CourseModule::query()
        .filter(CourseModule::course_id.eq(course.id) & CourseModule::kind.eq(kind) & CourseModule::ref_id.eq(ref_id))
        .first_or_fail()
        .await
}

fn base(course: &Course) -> String {
    format!("/dashboard/courses/{}", course.slug)
}

// --- Registry & outline --------------------------------------------------------------------------

#[laravel::test]
async fn every_registered_kind_has_a_unique_key_and_default_rule(_app: Application) -> laravel::Result<()> {
    let mut keys: Vec<&str> = activities::REGISTRY.iter().map(|kind| kind.key).collect();
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), activities::REGISTRY.len());

    for kind in activities::REGISTRY {
        let rule = kind.default_completion();
        assert!(
            rule.signals().iter().all(|signal| kind.supports(*signal)),
            "{} defaults to a rule it can't evaluate",
            kind.key
        );
    }
    assert!(
        ["lesson", "assessment", "scorm", "live_session", "forum", "url", "page"]
            .iter()
            .all(|key| activities::kind(key).is_some())
    );

    Ok(())
}

#[laravel::test]
async fn the_outline_picks_up_lessons_assessments_packages_and_sessions(_app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let quiz = create!(Assessment {
        course_id: fixture.course.id,
        section_id: Some(fixture.second.id),
        title: "Check"
    })
    .await?;
    let package = create!(ExternalPackage {
        course_id: fixture.course.id,
        lesson_id: Some(fixture.lessons[0].id),
        uploaded_by_id: fixture.teacher.id,
        title: "Sim",
    })
    .await?;
    let session = create!(LiveSession {
        course_id: fixture.course.id,
        title: "Kick-off",
        provider_url: "https://meet.example.com/x",
        starts_at: laravel::now(),
    })
    .await?;

    let modules = outline::modules(fixture.course.id).await?;
    let kinds: Vec<(&str, i64)> = modules
        .iter()
        .map(|module| (module.kind.as_str(), module.section_id))
        .collect();
    assert_eq!(
        kinds,
        vec![
            ("lesson", fixture.first.id),
            ("lesson", fixture.first.id),
            ("scorm", fixture.first.id),
            ("lesson", fixture.second.id),
            ("assessment", fixture.second.id),
            ("live_session", fixture.second.id),
        ]
    );
    let _ = (quiz, package, session);

    Lesson::query()
        .filter(Lesson::id.eq(fixture.lessons[1].id))
        .delete()
        .await?;
    assert_eq!(
        outline::modules(fixture.course.id).await?.len(),
        5,
        "deleted records drop out"
    );

    Ok(())
}

#[laravel::test]
async fn teachers_reorder_activities_across_sections(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let modules = outline::modules(fixture.course.id).await?;
    let ids: Vec<i64> = modules.iter().map(|module| module.id).collect();

    app.put(format!("{}/curriculum", base(&fixture.course)))
        .acting_as(&fixture.teacher)
        .json(json!({ "sections": [
            { "id": fixture.second.id, "activities": [ids[2], ids[0]] },
            { "id": fixture.first.id, "activities": [ids[1]] },
        ]}))
        .await
        .assert_redirect();

    let moved = Lesson::find_or_fail(fixture.lessons[0].id).await?;
    assert_eq!(
        moved.section_id, fixture.second.id,
        "moving a lesson module moves the lesson"
    );
    assert_eq!(CourseSection::find_or_fail(fixture.second.id).await?.position, 0);
    let ordered: Vec<i64> = outline::modules(fixture.course.id)
        .await?
        .iter()
        .map(|m| m.id)
        .collect();
    assert_eq!(ordered, vec![ids[2], ids[0], ids[1]]);

    app.put(format!("{}/curriculum", base(&fixture.course)))
        .acting_as(&fixture.teacher)
        .json(json!({ "sections": [
            { "id": fixture.second.id, "activities": [ids[2]] },
            { "id": fixture.first.id, "activities": [ids[1]] },
        ]}))
        .await
        .assert_invalid(&["sections"]);

    let other = fixture_for_other().await?;
    let foreign = outline::modules(other.course.id).await?;
    app.put(format!("{}/curriculum", base(&fixture.course)))
        .acting_as(&fixture.teacher)
        .json(json!({ "sections": [
            { "id": fixture.second.id, "activities": [ids[2], ids[0], foreign[0].id] },
            { "id": fixture.first.id, "activities": [ids[1]] },
        ]}))
        .await
        .assert_invalid(&["sections"]);

    Ok(())
}

async fn fixture_for_other() -> laravel::Result<Fixture> {
    fixture().await
}

#[laravel::test]
async fn the_chooser_adds_pages_links_and_forums(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let url = format!("{}/activities", base(&fixture.course));
    let events_before = LearningEvent::query().count().await?;

    app.post(&url)
        .acting_as(&fixture.teacher)
        .form([
            ("section_id", fixture.first.id.to_string().as_str()),
            ("kind", "page"),
            ("title", "Reading list"),
            ("body", "# Read *this*"),
        ])
        .await
        .assert_redirect();
    app.post(&url)
        .acting_as(&fixture.teacher)
        .form([
            ("section_id", fixture.first.id.to_string().as_str()),
            ("kind", "url"),
            ("title", "Docs"),
            ("url", "javascript:alert(1)"),
        ])
        .await
        .assert_invalid(&["url"]);
    app.post(&url)
        .acting_as(&fixture.teacher)
        .form([
            ("section_id", fixture.first.id.to_string().as_str()),
            ("kind", "url"),
            ("title", "Docs"),
            ("url", "https://docs.example.com/a"),
        ])
        .await
        .assert_redirect();
    app.post(&url)
        .acting_as(&fixture.teacher)
        .form([
            ("section_id", fixture.second.id.to_string().as_str()),
            ("kind", "forum"),
            ("title", "Introduce yourself"),
        ])
        .await
        .assert_redirect();
    app.post(&url)
        .acting_as(&fixture.teacher)
        .form([
            ("section_id", fixture.first.id.to_string().as_str()),
            ("kind", "assessment"),
            ("title", "Quiz"),
        ])
        .await
        .assert_invalid(&["kind"]);

    let modules = outline::modules(fixture.course.id).await?;
    let kinds: Vec<&str> = modules.iter().map(|module| module.kind.as_str()).collect();
    assert_eq!(kinds, vec!["lesson", "lesson", "page", "url", "lesson", "forum"]);
    assert_eq!(
        LearningEvent::query()
            .filter(LearningEvent::kind.eq("course_module.created"))
            .count()
            .await?,
        3
    );
    assert!(LearningEvent::query().count().await? > events_before);

    let stranger = User::factory().instructor().create().await?;
    app.post(&url)
        .acting_as(&stranger)
        .form([
            ("section_id", fixture.first.id.to_string().as_str()),
            ("kind", "page"),
            ("title", "Nope"),
        ])
        .await
        .assert_not_found();

    let page = modules.iter().find(|module| module.kind == "page").expect("page");
    app.delete(format!("{}/activities/{}", base(&fixture.course), page.id))
        .acting_as(&fixture.teacher)
        .await
        .assert_redirect();
    assert_eq!(PageActivity::query().count().await?, 0, "removing a page deletes it");
    let lesson = modules.iter().find(|module| module.kind == "lesson").expect("lesson");
    app.delete(format!("{}/activities/{}", base(&fixture.course), lesson.id))
        .acting_as(&fixture.teacher)
        .await
        .assert_status(422);

    Ok(())
}

#[laravel::test]
async fn learners_see_the_unified_outline_with_completion(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let link = create!(UrlActivity {
        course_id: fixture.course.id,
        title: "Style guide",
        url: "https://example.com/guide"
    })
    .await?;
    outline::add(
        &fixture.teacher,
        &fixture.course,
        &fixture.first,
        "url",
        Some(link.id),
        None,
    )
    .await?;
    let user = learner(&fixture.course).await?;

    app.get(format!("/learn/{}", fixture.course.slug))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("learning/Course")
        .has_count("sections.0.activities", 3)
        .equals("sections.0.activities.2.kind", "url")
        .equals("sections.0.activities.2.completed", false)
        .equals("sections.0.tracked", 3)
        .has_count("sections.0.lessons", 2);

    app.get(format!("/learn/{}/links/{}", fixture.course.slug, link.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("https://example.com/guide");

    app.get(format!("/learn/{}", fixture.course.slug))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("sections.0.activities.2.completed", true)
        .equals("sections.0.completed", 1);
    assert_eq!(
        LearningEvent::query()
            .filter(LearningEvent::kind.eq("activity.completed"))
            .count()
            .await?,
        1
    );

    Ok(())
}

#[laravel::test]
async fn pages_render_safe_markdown_and_complete_on_view(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let page = create!(PageActivity {
        course_id: fixture.course.id,
        title: "Notes",
        body: "**Bold** <script>x</script>"
    })
    .await?;
    outline::add(
        &fixture.teacher,
        &fixture.course,
        &fixture.first,
        "page",
        Some(page.id),
        None,
    )
    .await?;
    let user = learner(&fixture.course).await?;
    let stranger = User::factory().create().await?;
    let url = format!("/learn/{}/pages/{}", fixture.course.slug, page.id);

    app.get(&url).acting_as(&stranger).await.assert_not_found();
    let response = app.get(&url).acting_as(&user).await;
    response.assert_ok();
    let html = response
        .assert_inertia()
        .prop("page.html")
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default();
    assert!(html.contains("<strong>Bold</strong>") && !html.contains("<script>"));

    let other = fixture_for_other().await?;
    app.get(format!("/learn/{}/pages/{}", other.course.slug, page.id))
        .acting_as(&user)
        .await
        .assert_not_found();

    Ok(())
}

// --- Activity completion rules -----------------------------------------------------------------

#[laravel::test]
async fn manual_activities_tick_on_and_off(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let user = learner(&fixture.course).await?;
    outline::add(
        &fixture.teacher,
        &fixture.course,
        &fixture.first,
        "forum",
        None,
        Some("Chat".into()),
    )
    .await?;
    let mut forum = CourseModule::query()
        .filter(CourseModule::kind.eq("forum"))
        .first_or_fail()
        .await?;
    update!(forum {
        completion: json!({ "mode": "manual" })
    })
    .await?;
    let url = format!("/learn/{}/activities/{}/completion", fixture.course.slug, forum.id);

    app.post(&url).acting_as(&user).await.assert_redirect();
    let states = app::actions::activities::completion::sync(&user, &fixture.course).await?;
    assert!(states[&forum.id].complete);

    app.delete(&url).acting_as(&user).await.assert_redirect();
    let states = app::actions::activities::completion::sync(&user, &fixture.course).await?;
    assert!(!states[&forum.id].complete);

    let automatic = module(&fixture.course, "lesson", fixture.lessons[0].id).await?;
    let mut automatic = automatic;
    update!(automatic {
        completion: json!({ "mode": "automatic", "view": true })
    })
    .await?;
    app.post(format!(
        "/learn/{}/activities/{}/completion",
        fixture.course.slug, automatic.id
    ))
    .acting_as(&user)
    .await
    .assert_status(422);

    let stranger = User::factory().create().await?;
    app.post(&url).acting_as(&stranger).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn view_rules_complete_lessons_by_opening_them(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let user = learner(&fixture.course).await?;
    let mut lesson = module(&fixture.course, "lesson", fixture.lessons[0].id).await?;
    update!(lesson {
        completion: json!({ "mode": "automatic", "view": true })
    })
    .await?;

    app.get(format!(
        "/learn/{}/lessons/{}",
        fixture.course.slug, fixture.lessons[0].id
    ))
    .acting_as(&user)
    .await
    .assert_ok()
    .assert_inertia()
    .equals("lesson.manual_completion", false);

    assert!(
        app::models::LessonProgress::completed_lesson_ids(user.id, fixture.course.id)
            .await?
            .contains(&fixture.lessons[0].id)
    );

    Ok(())
}

#[laravel::test]
async fn untracked_lessons_do_not_block_course_completion(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let user = learner(&fixture.course).await?;
    let mut optional = module(&fixture.course, "lesson", fixture.lessons[2].id).await?;
    update!(optional {
        completion: json!({ "mode": "none" })
    })
    .await?;

    for lesson in &fixture.lessons[..2] {
        learning::complete_lesson(&user, &fixture.course, lesson).await?;
    }

    let enrollment = Enrollment::find_for(user.id, fixture.course.id)
        .await?
        .expect("enrolled");
    assert_eq!(enrollment.status, EnrollmentStatus::Completed);
    let _ = app;

    Ok(())
}

#[laravel::test]
async fn assessment_rules_complete_on_pass_and_forums_on_post_count(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let user = learner(&fixture.course).await?;
    let quiz = create!(Assessment {
        course_id: fixture.course.id,
        section_id: Some(fixture.first.id),
        title: "Quiz"
    })
    .await?;
    let quiz_module = module(&fixture.course, "assessment", quiz.id).await?;

    create!(AssessmentSubmission {
        assessment_id: quiz.id,
        user_id: user.id,
        score: 40,
        passed: false
    })
    .await?;
    let states = app::actions::activities::completion::sync(&user, &fixture.course).await?;
    assert!(!states[&quiz_module.id].complete);
    assert_eq!(states[&quiz_module.id].passed, Some(false));

    create!(AssessmentSubmission {
        assessment_id: quiz.id,
        user_id: user.id,
        score: 90,
        passed: true,
        attempt_number: 2
    })
    .await?;
    let states = app::actions::activities::completion::sync(&user, &fixture.course).await?;
    assert!(states[&quiz_module.id].complete);

    let forum = outline::add(
        &fixture.teacher,
        &fixture.course,
        &fixture.second,
        "forum",
        None,
        Some("Talk".into()),
    )
    .await?;
    let mut forum = forum;
    update!(forum {
        completion: json!({ "mode": "automatic", "posts": 2 })
    })
    .await?;
    let thread_url = format!("/learn/{}/discussions", fixture.course.slug);
    app.post(&thread_url)
        .acting_as(&user)
        .form([("title", "Hello"), ("body", "First post")])
        .await
        .assert_redirect();
    let states = app::actions::activities::completion::sync(&user, &fixture.course).await?;
    assert!(!states[&forum.id].complete);
    let thread = app::models::DiscussionThread::query().first_or_fail().await?;
    app.post(format!("{thread_url}/{}/posts", thread.id))
        .acting_as(&user)
        .form([("body", "Second post")])
        .await
        .assert_redirect();
    let states = app::actions::activities::completion::sync(&user, &fixture.course).await?;
    assert!(states[&forum.id].complete);

    Ok(())
}

#[laravel::test]
async fn teachers_cannot_pick_rules_an_activity_cannot_report(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let lesson = module(&fixture.course, "lesson", fixture.lessons[0].id).await?;
    let url = format!("{}/activities/{}", base(&fixture.course), lesson.id);

    app.put(&url)
        .acting_as(&fixture.teacher)
        .form([
            ("completion_mode", "automatic"),
            ("completion_pass", "1"),
            ("visible", "1"),
        ])
        .await
        .assert_invalid(&["completion_mode"]);
    app.put(&url)
        .acting_as(&fixture.teacher)
        .form([("completion_mode", "automatic"), ("visible", "1")])
        .await
        .assert_invalid(&["completion_mode"]);
    app.put(&url)
        .acting_as(&fixture.teacher)
        .form([
            ("completion_mode", "automatic"),
            ("completion_view", "1"),
            ("visible", "1"),
            ("completion_expected_at", "2030-01-01T00:00:00Z"),
        ])
        .await
        .assert_redirect();

    let saved = CourseModule::find_or_fail(lesson.id).await?;
    assert_eq!(saved.completion["mode"], "automatic");
    assert_eq!(saved.completion["view"], true);
    assert!(saved.completion_expected_at.is_some());

    app.get(format!("{}/activities/{}/edit", base(&fixture.course), lesson.id))
        .acting_as(&fixture.teacher)
        .await
        .assert_ok()
        .assert_inertia()
        .component("course_structure/ActivitySettings")
        .equals("activity.kind", "lesson");

    Ok(())
}

// --- Course completion criteria ----------------------------------------------------------------

#[laravel::test]
async fn default_criteria_keep_the_original_rules(_app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let user = learner(&fixture.course).await?;
    for lesson in &fixture.lessons[..2] {
        learning::complete_lesson(&user, &fixture.course, lesson).await?;
    }
    assert_eq!(
        Enrollment::find_for(user.id, fixture.course.id)
            .await?
            .expect("enrolled")
            .status,
        EnrollmentStatus::Active
    );
    learning::complete_lesson(&user, &fixture.course, &fixture.lessons[2]).await?;
    assert_eq!(
        Enrollment::find_for(user.id, fixture.course.id)
            .await?
            .expect("enrolled")
            .status,
        EnrollmentStatus::Completed
    );
    assert!(Certificate::find_for(user.id, fixture.course.id).await?.is_some());

    Ok(())
}

#[laravel::test]
async fn any_of_selected_activities_completes_the_course(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let user = learner(&fixture.course).await?;
    let modules = outline::modules(fixture.course.id).await?;

    app.put(format!("{}/completion", base(&fixture.course)))
        .acting_as(&fixture.teacher)
        .form([
            ("custom", "1"),
            ("aggregation", "all"),
            ("activity_aggregation", "any"),
            ("activities[]", modules[1].id.to_string().as_str()),
            ("activities[]", modules[2].id.to_string().as_str()),
        ])
        .await
        .assert_redirect();
    let course = Course::find_or_fail(fixture.course.id).await?;
    assert_eq!(
        course
            .completion_criteria
            .as_ref()
            .map(|criteria| criteria["activities"].clone()),
        Some(json!([modules[1].id, modules[2].id]))
    );

    learning::complete_lesson(&user, &course, &fixture.lessons[0]).await?;
    assert_eq!(
        Enrollment::find_for(user.id, fixture.course.id)
            .await?
            .expect("enrolled")
            .status,
        EnrollmentStatus::Active,
        "lesson 1 isn't one of the chosen activities"
    );
    learning::complete_lesson(&user, &course, &fixture.lessons[2]).await?;
    assert_eq!(
        Enrollment::find_for(user.id, fixture.course.id)
            .await?
            .expect("enrolled")
            .status,
        EnrollmentStatus::Completed
    );

    let other = fixture_for_other().await?;
    let foreign = outline::modules(other.course.id).await?;
    app.put(format!("{}/completion", base(&fixture.course)))
        .acting_as(&fixture.teacher)
        .form([
            ("custom", "1"),
            ("aggregation", "all"),
            ("activity_aggregation", "all"),
            ("activities[]", foreign[0].id.to_string().as_str()),
        ])
        .await
        .assert_invalid(&["activities"]);

    Ok(())
}

#[laravel::test]
async fn self_completion_and_teacher_marks(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let learner_a = learner(&fixture.course).await?;
    let learner_b = learner(&fixture.course).await?;
    let mut course = fixture.course.clone();

    app.post(format!("/learn/{}/completion", course.slug))
        .acting_as(&learner_a)
        .await
        .assert_not_found();

    update!(course {
        completion_criteria: json!({ "aggregation": "any", "self_completion": true, "teacher_mark": true })
    })
    .await?;

    app.post(format!("/learn/{}/completion", course.slug))
        .acting_as(&learner_a)
        .await
        .assert_redirect();
    assert_eq!(
        Enrollment::find_for(learner_a.id, course.id)
            .await?
            .expect("enrolled")
            .status,
        EnrollmentStatus::Completed
    );

    app.post(format!("{}/completion-marks", base(&course)))
        .acting_as(&learner_a)
        .form([("user_id", learner_b.id.to_string().as_str())])
        .await
        .assert_not_found();
    app.post(format!("{}/completion-marks", base(&course)))
        .acting_as(&fixture.teacher)
        .form([("user_id", learner_b.id.to_string().as_str())])
        .await
        .assert_redirect();
    assert_eq!(
        Enrollment::find_for(learner_b.id, course.id)
            .await?
            .expect("enrolled")
            .status,
        EnrollmentStatus::Completed
    );

    app.get(format!("/learn/{}", course.slug))
        .acting_as(&learner_b)
        .await
        .assert_inertia()
        .equals("criteria.complete", true)
        .equals("criteria.aggregation", "any");

    Ok(())
}

#[laravel::test]
async fn grade_and_duration_criteria(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let user = learner(&fixture.course).await?;
    let mut course = fixture.course.clone();
    let quiz = create!(Assessment {
        course_id: course.id,
        title: "Final"
    })
    .await?;
    update!(course {
        completion_criteria: json!({ "aggregation": "all", "min_grade": 70.0, "duration_days": 3 })
    })
    .await?;

    create!(AssessmentSubmission {
        assessment_id: quiz.id,
        user_id: user.id,
        score: 80,
        passed: true
    })
    .await?;
    learning::evaluate_completion(&user, &course).await?;
    assert_eq!(
        Enrollment::find_for(user.id, course.id)
            .await?
            .expect("enrolled")
            .status,
        EnrollmentStatus::Active,
        "enrolled for less than three days"
    );

    app.travel(4.days());
    learning::evaluate_completion(&user, &course).await?;
    assert_eq!(
        Enrollment::find_for(user.id, course.id)
            .await?
            .expect("enrolled")
            .status,
        EnrollmentStatus::Completed
    );

    Ok(())
}

// --- Report & API ------------------------------------------------------------------------------

#[laravel::test]
async fn the_completion_report_lists_learners_by_activity(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let done = learner(&fixture.course).await?;
    let _fresh = learner(&fixture.course).await?;
    learning::complete_lesson(&done, &fixture.course, &fixture.lessons[0]).await?;

    let url = format!("{}/completion-report", base(&fixture.course));
    app.get(&url).acting_as(&done).await.assert_not_found();
    let response = app.get(&url).acting_as(&fixture.teacher).await;
    response.assert_ok();
    let page = response.assert_inertia();
    page.component("course_structure/CompletionReport")
        .has_count("columns", 3)
        .has_count("rows", 2);
    let rows = page.prop("rows").cloned().unwrap_or_default();
    let row = rows
        .as_array()
        .and_then(|rows| rows.iter().find(|row| row["user_id"] == done.id))
        .cloned()
        .unwrap_or_default();
    assert_eq!(row["completed"][0], true);
    assert_eq!(row["done"], 1);

    Ok(())
}

#[laravel::test]
async fn the_api_returns_the_outline_with_the_courses_read_scope(app: Application) -> laravel::Result<()> {
    let organization = Organization::factory().create().await?;
    let owner = User::factory().create().await?;
    create!(OrganizationMembership {
        organization_id: organization.id,
        user_id: owner.id,
        role: OrganizationRole::Owner
    })
    .await?;
    let fixture = fixture().await?;
    let mut course = fixture.course.clone();
    update!(course {
        organization_id: organization.id
    })
    .await?;
    let scoped = |scopes: Vec<String>| {
        let owner = owner.clone();
        let organization_id = organization.id;
        async move {
            create_api_key(
                &owner,
                NewApiKey {
                    organization_id,
                    name: "k",
                    scopes: &scopes,
                    expires_at: None,
                    rate_limit_per_minute: 120,
                },
            )
            .await
        }
    };
    let (_, reader) = scoped(vec!["courses:read".into()]).await?;
    let (_, other) = scoped(vec!["progress:read".into()]).await?;
    let url = format!("/api/v1/courses/{}/outline", course.id);

    app.get(&url).token(&other).await.assert_forbidden();
    app.get(&url)
        .token(&reader)
        .await
        .assert_ok()
        .assert_json_path("data.sections.0.activities.0.kind", "lesson")
        .assert_json_path("data.sections.1.title", "Go further");

    let foreign = fixture_for_other().await?;
    app.get(format!("/api/v1/courses/{}/outline", foreign.course.id))
        .token(&reader)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn weekly_courses_date_their_sections(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let mut course = fixture.course.clone();
    let start: laravel::time::Timestamp = "2030-03-04T00:00:00Z".parse().expect("timestamp");
    update!(course {
        format: "weekly",
        starts_at: start
    })
    .await?;
    let user = learner(&course).await?;

    app.get(format!("/learn/{}", course.slug))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("course.format", "weekly")
        .equals("sections.0.starts_at", "2030-03-04T00:00:00Z")
        .equals("sections.1.starts_at", "2030-03-11T00:00:00Z")
        .equals("sections.1.ends_at", "2030-03-18T00:00:00Z");

    Ok(())
}
