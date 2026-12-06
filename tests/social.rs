use app::models::{
    Assessment, Cohort, CohortMembership, Course, CourseSection, DiscussionPost, DiscussionThread, Enrollment, Lesson,
    LiveSession, User,
};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::Dates;
use serde_json::Value;

struct Fixture {
    teacher: User,
    learner: User,
    course: Course,
}

async fn fixture() -> laravel::Result<Fixture> {
    let teacher = User::factory().instructor().create().await?;
    let learner = User::factory().create().await?;
    let course = create!(Course::factory() { instructor: &teacher }).await?;
    create!(Enrollment {
        user_id: learner.id,
        course_id: course.id
    })
    .await?;

    Ok(Fixture {
        teacher,
        learner,
        course,
    })
}

async fn thread(fixture: &Fixture, author: &User) -> laravel::Result<(DiscussionThread, DiscussionPost)> {
    let thread =
        app::actions::social::start_thread(&fixture.course, author, "Week 1 questions", "Hello **all**", None).await?;
    let post = DiscussionPost::query()
        .filter(DiscussionPost::discussion_thread_id.eq(thread.id))
        .first_or_fail()
        .await?;

    Ok((thread, post))
}

fn thread_url(fixture: &Fixture, thread: &DiscussionThread) -> String {
    format!("/learn/{}/discussions/{}", fixture.course.slug, thread.id)
}

#[laravel::test]
async fn discussions_require_enrolment(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let outsider = User::factory().create().await?;
    let url = format!("/learn/{}/discussions", fixture.course.slug);

    app.get(&url).await.assert_redirect_to("/login");
    app.get(&url).acting_as(&outsider).await.assert_not_found();
    app.post(&url)
        .acting_as(&outsider)
        .form([("title", "Hi"), ("body", "Hello")])
        .await
        .assert_not_found();
    app.get(&url)
        .acting_as(&fixture.learner)
        .await
        .assert_inertia()
        .component("social/Discussions");
    app.get(&url).acting_as(&fixture.teacher).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn learners_start_threads_and_reply_with_safe_markdown(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let section = create!(CourseSection::factory() { course: &fixture.course }).await?;
    let lesson = create!(Lesson::factory() { section: &section }).await?;
    let lesson_id = lesson.id.to_string();

    app.post(format!("/learn/{}/discussions", fixture.course.slug))
        .acting_as(&fixture.learner)
        .form([
            ("title", "Stuck on lesson 1"),
            (
                "body",
                "See <script>alert(1)</script> and [link](javascript:alert(1)) **bold**",
            ),
            ("lesson_id", lesson_id.as_str()),
        ])
        .await
        .assert_redirect();

    let thread = DiscussionThread::query()
        .filter(DiscussionThread::course_id.eq(fixture.course.id))
        .first_or_fail()
        .await?;
    assert_eq!(thread.lesson_id, Some(lesson.id));

    let page = app.get(thread_url(&fixture, &thread)).acting_as(&fixture.learner).await;
    let inertia = page.assert_inertia();
    inertia
        .component("social/Thread")
        .satisfies("posts.0.html", |html: String| {
            html.contains("<strong>bold</strong>") && !html.contains("<script") && !html.contains("javascript:")
        });

    let first = DiscussionPost::query()
        .filter(DiscussionPost::discussion_thread_id.eq(thread.id))
        .first_or_fail()
        .await?;
    let first_id = first.id.to_string();
    app.post(format!("{}/posts", thread_url(&fixture, &thread)))
        .acting_as(&fixture.teacher)
        .form([("body", "Reply"), ("parent_id", first_id.as_str())])
        .await
        .assert_redirect();
    let reply = DiscussionPost::query()
        .filter(DiscussionPost::parent_id.eq(first.id))
        .first_or_fail()
        .await?;
    let reply_id = reply.id.to_string();

    app.post(format!("{}/posts", thread_url(&fixture, &thread)))
        .acting_as(&fixture.learner)
        .form([("body", "Nested reply"), ("parent_id", reply_id.as_str())])
        .await
        .assert_redirect();
    app.assert_database_has(
        "discussion_posts",
        json!({ "body": "Nested reply", "parent_id": first.id }),
    )
    .await;

    let other_lesson = Lesson::factory().create().await?;
    let other_lesson_id = other_lesson.id.to_string();
    app.post(format!("/learn/{}/discussions", fixture.course.slug))
        .acting_as(&fixture.learner)
        .form([("title", "Bad"), ("body", "x"), ("lesson_id", other_lesson_id.as_str())])
        .await
        .assert_invalid(&["lesson_id"]);

    Ok(())
}

#[laravel::test]
async fn locked_threads_block_learner_replies(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let (thread, _) = thread(&fixture, &fixture.learner).await?;
    let url = thread_url(&fixture, &thread);

    app.put(&url)
        .acting_as(&fixture.learner)
        .form([("locked", "1")])
        .await
        .assert_not_found();

    app.put(&url)
        .acting_as(&fixture.teacher)
        .form([("locked", "1"), ("pinned", "1")])
        .await
        .assert_redirect();

    let thread = DiscussionThread::find_or_fail(thread.id).await?;
    assert!(thread.locked && thread.pinned);

    app.post(format!("{url}/posts"))
        .acting_as(&fixture.learner)
        .form([("body", "Can I still post?")])
        .await
        .assert_forbidden();
    app.post(format!("{url}/posts"))
        .acting_as(&fixture.teacher)
        .form([("body", "Closing note")])
        .await
        .assert_redirect();

    Ok(())
}

#[laravel::test]
async fn authors_may_edit_only_within_thirty_minutes(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let (thread, post) = thread(&fixture, &fixture.learner).await?;
    let url = format!("{}/posts/{}", thread_url(&fixture, &thread), post.id);
    let classmate = User::factory().create().await?;
    create!(Enrollment {
        user_id: classmate.id,
        course_id: fixture.course.id
    })
    .await?;

    app.put(&url)
        .acting_as(&classmate)
        .form([("body", "Hijacked")])
        .await
        .assert_forbidden();

    app.put(&url)
        .acting_as(&fixture.learner)
        .form([("body", "Edited body")])
        .await
        .assert_redirect();
    assert_eq!(DiscussionPost::find_or_fail(post.id).await?.body, "Edited body");

    app.travel(31.minutes());

    app.put(&url)
        .acting_as(&fixture.learner)
        .form([("body", "Too late")])
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn teachers_hide_posts_and_learners_cannot_see_them(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let (thread, post) = thread(&fixture, &fixture.learner).await?;
    let hide_url = format!("{}/posts/{}/hidden", thread_url(&fixture, &thread), post.id);

    app.post(&hide_url).acting_as(&fixture.learner).await.assert_not_found();
    app.post(&hide_url).acting_as(&fixture.teacher).await.assert_redirect();
    assert_eq!(DiscussionPost::find_or_fail(post.id).await?.status, "hidden");

    app.get(thread_url(&fixture, &thread))
        .acting_as(&fixture.learner)
        .await
        .assert_inertia()
        .equals("posts.0.hidden", true)
        .equals("posts.0.html", Value::Null);

    app.get(thread_url(&fixture, &thread))
        .acting_as(&fixture.teacher)
        .await
        .assert_inertia()
        .satisfies("posts.0.html", |html: String| html.contains("Hello"));

    app.delete(&hide_url)
        .acting_as(&fixture.teacher)
        .await
        .assert_redirect();
    assert_eq!(DiscussionPost::find_or_fail(post.id).await?.status, "visible");

    Ok(())
}

#[laravel::test]
async fn thread_authors_and_teachers_mark_a_single_answer(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let (mut thread, _) = thread(&fixture, &fixture.learner).await?;
    let first = app::actions::social::reply(&mut thread, &fixture.teacher, "Answer one", None).await?;
    let second = app::actions::social::reply(&mut thread, &fixture.teacher, "Answer two", None).await?;
    let base = thread_url(&fixture, &thread);
    let classmate = User::factory().create().await?;
    create!(Enrollment {
        user_id: classmate.id,
        course_id: fixture.course.id
    })
    .await?;

    app.post(format!("{base}/posts/{}/answer", first.id))
        .acting_as(&classmate)
        .await
        .assert_forbidden();

    app.post(format!("{base}/posts/{}/answer", first.id))
        .acting_as(&fixture.learner)
        .await
        .assert_redirect();
    app.post(format!("{base}/posts/{}/answer", second.id))
        .acting_as(&fixture.teacher)
        .await
        .assert_redirect();

    assert!(!DiscussionPost::find_or_fail(first.id).await?.is_answer);
    assert!(DiscussionPost::find_or_fail(second.id).await?.is_answer);

    Ok(())
}

#[laravel::test]
async fn threads_from_another_course_are_not_found(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let other = fixture_for_other_course().await?;
    let (thread, _) = thread(&other, &other.learner).await?;

    app.get(format!("/learn/{}/discussions/{}", fixture.course.slug, thread.id))
        .acting_as(&fixture.learner)
        .await
        .assert_not_found();

    Ok(())
}

async fn fixture_for_other_course() -> laravel::Result<Fixture> {
    fixture().await
}

#[laravel::test]
async fn cohorts_respect_capacity_and_enrolment(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let base = format!("/dashboard/courses/{}/cohorts", fixture.course.slug);

    app.get(&base).acting_as(&fixture.learner).await.assert_not_found();
    app.post(&base)
        .acting_as(&fixture.teacher)
        .form([("name", "Spring"), ("capacity", "1"), ("status", "active")])
        .await
        .assert_redirect();

    let cohort = Cohort::query()
        .filter(Cohort::course_id.eq(fixture.course.id))
        .first_or_fail()
        .await?;
    assert_eq!(cohort.capacity, Some(1));

    let learner_id = fixture.learner.id.to_string();
    app.post(format!("{base}/{}/members", cohort.id))
        .acting_as(&fixture.teacher)
        .form([("user_id", learner_id.as_str())])
        .await
        .assert_redirect()
        .assert_valid(&["user_id"]);

    let second = User::factory().create().await?;
    create!(Enrollment {
        user_id: second.id,
        course_id: fixture.course.id
    })
    .await?;
    let second_id = second.id.to_string();
    app.post(format!("{base}/{}/members", cohort.id))
        .acting_as(&fixture.teacher)
        .form([("user_id", second_id.as_str())])
        .await
        .assert_invalid_messages(&[("user_id", "full")]);

    let outsider = User::factory().create().await?;
    let outsider_id = outsider.id.to_string();
    app.post(format!("{base}/{}/members", cohort.id))
        .acting_as(&fixture.teacher)
        .form([("user_id", outsider_id.as_str())])
        .await
        .assert_invalid_messages(&[("user_id", "enrolled")]);

    app.assert_database_count("cohort_memberships", 1).await;

    app.delete(format!("{base}/{}/members/{}", cohort.id, fixture.learner.id))
        .acting_as(&fixture.teacher)
        .await
        .assert_redirect();
    assert_eq!(
        CohortMembership::query()
            .filter(CohortMembership::cohort_id.eq(cohort.id))
            .count()
            .await?,
        0
    );

    let cohort_id = cohort.id;
    app.put(format!("{base}/{cohort_id}"))
        .acting_as(&fixture.teacher)
        .form([("name", "Spring 2027"), ("status", "archived")])
        .await
        .assert_redirect();
    let cohort = Cohort::find_or_fail(cohort_id).await?;
    assert_eq!(
        (cohort.name.as_str(), cohort.status.as_str(), cohort.capacity),
        ("Spring 2027", "archived", None)
    );

    Ok(())
}

#[laravel::test]
async fn live_sessions_are_scheduled_and_downloadable(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let base = format!("/dashboard/courses/{}/live-sessions", fixture.course.slug);
    let starts_at = laravel::now().plus(2.days()).timestamp().to_string();

    app.post(&base)
        .acting_as(&fixture.learner)
        .form([
            ("title", "Sneaky"),
            ("provider_url", "https://zoom.us/j/9"),
            ("starts_at", starts_at.as_str()),
            ("duration_minutes", "30"),
            ("status", "scheduled"),
        ])
        .await
        .assert_not_found();

    app.post(&base)
        .acting_as(&fixture.teacher)
        .form([
            ("title", "Kick-off"),
            ("provider_url", "javascript:alert(1)"),
            ("starts_at", starts_at.as_str()),
            ("duration_minutes", "60"),
            ("status", "scheduled"),
        ])
        .await
        .assert_invalid(&["provider_url"]);

    app.post(&base)
        .acting_as(&fixture.teacher)
        .form([
            ("title", "Kick-off, week 1"),
            ("provider_url", "https://meet.jit.si/athenemy-kickoff"),
            ("starts_at", starts_at.as_str()),
            ("duration_minutes", "45"),
            ("status", "scheduled"),
        ])
        .await
        .assert_redirect();

    let session = LiveSession::query()
        .filter(LiveSession::course_id.eq(fixture.course.id))
        .first_or_fail()
        .await?;

    app.get(format!("/learn/{}/live-sessions", fixture.course.slug))
        .acting_as(&fixture.learner)
        .await
        .assert_inertia()
        .component("social/LearnerLiveSessions")
        .has_count("sessions", 1);

    let ics = app
        .get(format!(
            "/learn/{}/live-sessions/{}/ics",
            fixture.course.slug, session.id
        ))
        .acting_as(&fixture.learner)
        .await;
    ics.assert_ok()
        .assert_header_contains("content-type", "text/calendar")
        .assert_see("BEGIN:VEVENT")
        .assert_see("SUMMARY:Kick-off\\, week 1")
        .assert_see("URL:https://meet.jit.si/athenemy-kickoff");

    let outsider = User::factory().create().await?;
    app.get(format!(
        "/learn/{}/live-sessions/{}/ics",
        fixture.course.slug, session.id
    ))
    .acting_as(&outsider)
    .await
    .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn cohort_sessions_are_only_visible_to_members(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let cohort = create!(Cohort {
        course_id: fixture.course.id,
        name: "Evening",
        status: "active"
    })
    .await?;
    create!(LiveSession {
        course_id: fixture.course.id,
        cohort_id: cohort.id,
        title: "Evening cohort call",
        provider_url: "https://zoom.us/j/1",
        starts_at: laravel::now().plus(1.day()),
    })
    .await?;

    app.get(format!("/learn/{}/live-sessions", fixture.course.slug))
        .acting_as(&fixture.learner)
        .await
        .assert_inertia()
        .has_count("sessions", 0);

    create!(CohortMembership {
        cohort_id: cohort.id,
        user_id: fixture.learner.id
    })
    .await?;

    app.get(format!("/learn/{}/live-sessions", fixture.course.slug))
        .acting_as(&fixture.learner)
        .await
        .assert_inertia()
        .has_count("sessions", 1);

    Ok(())
}

#[laravel::test]
async fn the_calendar_lists_sessions_assessments_and_due_dates(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let soon = laravel::now().plus(1.hour()).timestamp();
    let month = soon.strftime("%Y-%m").to_string();

    create!(LiveSession {
        course_id: fixture.course.id,
        title: "Office hours",
        provider_url: "https://meet.google.com/abc-defg-hij",
        starts_at: soon,
    })
    .await?;
    create!(Assessment {
        course_id: fixture.course.id,
        title: "Quiz 1",
        closes_at: soon
    })
    .await?;
    update!(Enrollment::query().filter(Enrollment::user_id.eq(fixture.learner.id)) { due_at: soon }).await?;

    let other = Course::factory().create().await?;
    create!(LiveSession {
        course_id: other.id,
        title: "Someone else's session",
        provider_url: "https://zoom.us/j/2",
        starts_at: soon,
    })
    .await?;

    app.get(format!("/dashboard/calendar?month={month}"))
        .acting_as(&fixture.learner)
        .await
        .assert_inertia()
        .component("social/Calendar")
        .has_count("items", 3)
        .satisfies("items", |items: Vec<Value>| {
            let kinds: Vec<&str> = items.iter().filter_map(|item| item["kind"].as_str()).collect();
            kinds.contains(&"live_session") && kinds.contains(&"assessment_due") && kinds.contains(&"enrollment_due")
        });

    app.get(format!("/dashboard/calendar?month={month}"))
        .acting_as(&fixture.teacher)
        .await
        .assert_inertia()
        .has_count("items", 1);

    Ok(())
}

#[laravel::test]
async fn the_calendar_feed_requires_a_valid_signature(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    create!(LiveSession {
        course_id: fixture.course.id,
        title: "Feed session",
        provider_url: "https://zoom.us/j/3",
        starts_at: laravel::now().plus(3.days()),
    })
    .await?;

    app.get(format!("/calendar/{}/feed.ics", fixture.learner.id))
        .await
        .assert_forbidden();

    let page = app.get("/dashboard/calendar").acting_as(&fixture.learner).await;
    let feed_url = page
        .assert_inertia()
        .prop("feed_url")
        .and_then(Value::as_str)
        .unwrap()
        .to_string();

    app.get(feed_url)
        .await
        .assert_ok()
        .assert_header_contains("content-type", "text/calendar")
        .assert_see("SUMMARY:Live: Feed session");

    Ok(())
}
