use app::mail::community::CommunityNotice;
use app::models::{
    Cohort, CohortMembership, Course, DiscussionThread, Enrollment, LiveSession, LiveSessionAttendance,
    NotificationDelivery, User,
};
use laravel::mail;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::{Dates, ToSpan};
use serde_json::Value;

struct Fixture {
    teacher: User,
    learner: User,
    classmate: User,
    course: Course,
}

async fn fixture() -> laravel::Result<Fixture> {
    let teacher = User::factory().instructor().create().await?;
    let learner = create!(User::factory() { name: "Lena Learner" }).await?;
    let classmate = create!(User::factory() { name: "Cal Classmate" }).await?;
    let course = create!(Course::factory() { instructor: &teacher }).await?;
    for user in [&learner, &classmate] {
        create!(Enrollment {
            user_id: user.id,
            course_id: course.id
        })
        .await?;
    }

    Ok(Fixture {
        teacher,
        learner,
        classmate,
        course,
    })
}

fn discussions(fixture: &Fixture) -> String {
    format!("/learn/{}/discussions", fixture.course.slug)
}

async fn latest_thread(fixture: &Fixture) -> laravel::Result<DiscussionThread> {
    DiscussionThread::query()
        .filter(DiscussionThread::course_id.eq(fixture.course.id))
        .order_by(DiscussionThread::id.desc())
        .first_or_fail()
        .await
}

async fn inbox(user: &User) -> laravel::Result<Vec<NotificationDelivery>> {
    NotificationDelivery::query()
        .filter(NotificationDelivery::user_id.eq(user.id) & NotificationDelivery::channel.eq("in_app"))
        .get()
        .await
}

#[laravel::test]
async fn followers_and_mentions_are_notified_in_app_and_by_email(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let mail = mail::fake();

    app.post(discussions(&fixture))
        .acting_as(&fixture.learner)
        .form([("title", "Group project"), ("body", "Who wants to team up?")])
        .await
        .assert_redirect();
    let thread = latest_thread(&fixture).await?;
    let thread_url = format!("{}/{}", discussions(&fixture), thread.id);

    app.post(format!("{thread_url}/posts"))
        .acting_as(&fixture.classmate)
        .form([("body", "Me! cc @LenaLearner")])
        .await
        .assert_redirect();

    let notices = inbox(&fixture.learner).await?;
    assert_eq!(
        notices.len(),
        1,
        "the author follows the thread; the mention dedupes with it"
    );
    assert_eq!(notices[0].template, "discussion_mention");
    mail.assert_queued_where::<CommunityNotice>(|queued| queued.has_to(&fixture.learner.email));

    app.post(format!("{thread_url}/subscription"))
        .acting_as(&fixture.teacher)
        .await
        .assert_redirect();
    app.post(format!("{thread_url}/posts"))
        .acting_as(&fixture.classmate)
        .form([("body", "Second reply")])
        .await
        .assert_redirect();

    let learner_notices = inbox(&fixture.learner).await?;
    assert_eq!(learner_notices.len(), 2);
    assert!(
        learner_notices
            .iter()
            .any(|notice| notice.template == "discussion_reply")
    );
    assert_eq!(inbox(&fixture.teacher).await?.len(), 1);
    assert!(
        inbox(&fixture.classmate).await?.is_empty(),
        "authors aren't notified of their own posts"
    );

    app.delete(format!("{thread_url}/subscription"))
        .acting_as(&fixture.learner)
        .await
        .assert_redirect();
    app.post(format!("{thread_url}/posts"))
        .acting_as(&fixture.classmate)
        .form([("body", "Third reply")])
        .await
        .assert_redirect();
    assert_eq!(inbox(&fixture.learner).await?.len(), 2);

    app.get("/dashboard/notifications")
        .acting_as(&fixture.learner)
        .await
        .assert_inertia()
        .has_count("notifications.data", 2);

    Ok(())
}

#[laravel::test]
async fn threads_show_unread_counts_until_opened(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let _mail = mail::fake();
    app.post(discussions(&fixture))
        .acting_as(&fixture.classmate)
        .form([("title", "Reading list"), ("body", "Share your favourites")])
        .await
        .assert_redirect();
    let thread = latest_thread(&fixture).await?;

    app.get(discussions(&fixture))
        .acting_as(&fixture.learner)
        .await
        .assert_inertia()
        .equals("threads.0.unread", 1);
    app.get(format!("{}/{}", discussions(&fixture), thread.id))
        .acting_as(&fixture.learner)
        .await
        .assert_inertia()
        .equals("posts.0.unread", true);
    app.get(discussions(&fixture))
        .acting_as(&fixture.learner)
        .await
        .assert_inertia()
        .equals("threads.0.unread", 0);

    Ok(())
}

#[laravel::test]
async fn forum_search_matches_titles_and_posts(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let _mail = mail::fake();
    for (title, body) in [
        ("Rubrics", "How strict is marking?"),
        ("Deadlines", "Is 100% late okay?"),
    ] {
        app.post(discussions(&fixture))
            .acting_as(&fixture.learner)
            .form([("title", title), ("body", body)])
            .await
            .assert_redirect();
    }

    app.get(format!("{}?q=marking", discussions(&fixture)))
        .acting_as(&fixture.learner)
        .await
        .assert_inertia()
        .has_count("threads", 1)
        .equals("threads.0.title", "Rubrics");
    app.get(format!("{}?q=100%25", discussions(&fixture)))
        .acting_as(&fixture.learner)
        .await
        .assert_inertia()
        .has_count("threads", 1)
        .equals("threads.0.title", "Deadlines");

    Ok(())
}

#[laravel::test]
async fn cohort_threads_are_only_visible_to_their_members(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let _mail = mail::fake();
    let cohort = create!(Cohort {
        course_id: fixture.course.id,
        name: "Evening group"
    })
    .await?;
    create!(CohortMembership {
        cohort_id: cohort.id,
        user_id: fixture.learner.id
    })
    .await?;
    let cohort_id = cohort.id.to_string();

    app.post(discussions(&fixture))
        .acting_as(&fixture.classmate)
        .form([("title", "Sneaky"), ("body", "Hi"), ("cohort_id", cohort_id.as_str())])
        .await
        .assert_invalid(&["cohort_id"]);
    app.post(discussions(&fixture))
        .acting_as(&fixture.learner)
        .form([
            ("title", "Evening only"),
            ("body", "Hi group"),
            ("cohort_id", cohort_id.as_str()),
        ])
        .await
        .assert_redirect();
    let thread = latest_thread(&fixture).await?;
    assert_eq!(thread.cohort_id, Some(cohort.id));
    let thread_url = format!("{}/{}", discussions(&fixture), thread.id);

    app.get(discussions(&fixture))
        .acting_as(&fixture.classmate)
        .await
        .assert_inertia()
        .has_count("threads", 0);
    app.get(&thread_url)
        .acting_as(&fixture.classmate)
        .await
        .assert_not_found();
    app.post(format!("{thread_url}/posts"))
        .acting_as(&fixture.classmate)
        .form([("body", "Let me in")])
        .await
        .assert_not_found();
    app.get(&thread_url).acting_as(&fixture.teacher).await.assert_ok();
    app.get(discussions(&fixture))
        .acting_as(&fixture.learner)
        .await
        .assert_inertia()
        .has_count("threads", 1);

    Ok(())
}

#[laravel::test]
async fn joining_records_attendance_and_teachers_can_adjust_it(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let session = create!(LiveSession {
        course_id: fixture.course.id,
        title: "Kick-off",
        provider_url: "https://meet.example.com/kickoff",
        starts_at: laravel::now().plus(1.hour()),
    })
    .await?;
    let base = format!("/learn/{}/live-sessions/{}", fixture.course.slug, session.id);

    app.get(format!("{base}/join"))
        .acting_as(&fixture.learner)
        .await
        .assert_redirect_to("https://meet.example.com/kickoff");
    let outsider = User::factory().create().await?;
    app.get(format!("{base}/join"))
        .acting_as(&outsider)
        .await
        .assert_not_found();

    let attendance = LiveSessionAttendance::query()
        .filter(LiveSessionAttendance::live_session_id.eq(session.id))
        .first_or_fail()
        .await?;
    assert_eq!(attendance.user_id, fixture.learner.id);
    assert!(attendance.attended && attendance.joined_at.is_some());

    let register = format!(
        "/dashboard/courses/{}/live-sessions/{}/attendances",
        fixture.course.slug, session.id
    );
    app.get(&register)
        .acting_as(&fixture.teacher)
        .await
        .assert_inertia()
        .component("social/Attendance")
        .has_count("attendees", 2);
    let classmate_id = fixture.classmate.id.to_string();
    app.post(&register)
        .acting_as(&fixture.teacher)
        .form([("user_id", classmate_id.as_str()), ("attended", "1")])
        .await
        .assert_redirect();
    app.post(&register)
        .acting_as(&fixture.learner)
        .form([("user_id", classmate_id.as_str()), ("attended", "1")])
        .await
        .assert_not_found();

    let marked = LiveSessionAttendance::query()
        .filter(LiveSessionAttendance::user_id.eq(fixture.classmate.id))
        .first_or_fail()
        .await?;
    assert!(marked.attended);
    assert_eq!(marked.marked_by_id, Some(fixture.teacher.id));

    Ok(())
}

#[laravel::test]
async fn publishing_a_recording_notifies_attendees_once(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let _mail = mail::fake();
    let session = create!(LiveSession {
        course_id: fixture.course.id,
        title: "Week 1",
        provider_url: "https://meet.example.com/w1",
        starts_at: laravel::now().minus(1.hour()),
    })
    .await?;
    let url = format!(
        "/dashboard/courses/{}/live-sessions/{}",
        fixture.course.slug, session.id
    );
    let starts_at = session.starts_at.to_string();
    let form = [
        ("title", "Week 1"),
        ("provider_url", "https://meet.example.com/w1"),
        ("starts_at", starts_at.as_str()),
        ("duration_minutes", "60"),
        ("status", "completed"),
        ("recording_url", "https://video.example.com/w1"),
    ];

    app.put(&url)
        .acting_as(&fixture.teacher)
        .form(form)
        .await
        .assert_redirect();
    app.put(&url)
        .acting_as(&fixture.teacher)
        .form(form)
        .await
        .assert_redirect();

    for user in [&fixture.learner, &fixture.classmate] {
        let notices = inbox(user).await?;
        assert_eq!(notices.len(), 1);
        assert_eq!(notices[0].template, "recording_published");
    }

    Ok(())
}

#[laravel::test]
async fn calendar_months_follow_the_users_timezone(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let mut learner = fixture.learner.clone();
    update!(learner {
        timezone: "Pacific/Auckland"
    })
    .await?;
    // 2027-03-31 20:00 UTC is already April 1st in Auckland (UTC+13)...
    let starts_at: laravel::time::Timestamp = "2027-03-31T20:00:00Z".parse().unwrap();
    create!(LiveSession {
        course_id: fixture.course.id,
        title: "Boundary session",
        provider_url: "https://meet.example.com/b",
        starts_at,
    })
    .await?;

    app.get("/dashboard/calendar?month=2027-04")
        .acting_as(&learner)
        .await
        .assert_inertia()
        .equals("timezone", "Pacific/Auckland")
        .has_count("items", 1);
    app.get("/dashboard/calendar?month=2027-03")
        .acting_as(&learner)
        .await
        .assert_inertia()
        .has_count("items", 0);
    app.get("/dashboard/calendar?month=2027-03")
        .acting_as(&fixture.classmate)
        .await
        .assert_inertia()
        .equals("timezone", "UTC")
        .has_count("items", 1);

    Ok(())
}

#[laravel::test]
async fn calendar_feed_links_are_secret_and_rotatable(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    create!(LiveSession {
        course_id: fixture.course.id,
        title: "Feed session",
        provider_url: "https://zoom.us/j/3",
        starts_at: laravel::now().plus(3.days()),
    })
    .await?;

    app.get("/calendar/feeds/nope.ics").await.assert_not_found();

    let feed_url = |response: laravel::testing::TestResponse| {
        response
            .assert_inertia()
            .page()
            .flash
            .get("feed_url")
            .and_then(Value::as_str)
            .unwrap()
            .to_string()
    };
    let first = feed_url(
        app.post("/dashboard/calendar/feed")
            .acting_as(&fixture.learner)
            .follow_redirects()
            .await,
    );
    let path = first
        .split_once("/calendar/")
        .map(|(_, rest)| format!("/calendar/{rest}"))
        .unwrap();
    let response = app.get(&path).await;
    response
        .assert_ok()
        .assert_header_contains("content-type", "text/calendar")
        .assert_see("SUMMARY:Live: Feed session")
        .assert_see("DTSTART:");
    assert!(
        response
            .text()
            .lines()
            .any(|line| line.starts_with("DTSTART:") && line.ends_with('Z'))
    );

    let second = feed_url(
        app.post("/dashboard/calendar/feed")
            .acting_as(&fixture.learner)
            .follow_redirects()
            .await,
    );
    assert_ne!(first, second);
    app.get(&path).await.assert_not_found();
    let new_path = second
        .split_once("/calendar/")
        .map(|(_, rest)| format!("/calendar/{rest}"))
        .unwrap();
    app.get(new_path).await.assert_ok();

    app.get("/dashboard/calendar")
        .acting_as(&fixture.learner)
        .await
        .assert_inertia()
        .equals("has_feed", true);

    Ok(())
}
