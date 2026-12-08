use app::actions::events::{self, NewEvent};
use app::actions::{audit, site_reports, timeline};
use app::models::{Assessment, Course, Enrollment, LiveSession, RequestLog, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

#[laravel::test]
async fn site_reports_are_for_site_admins(app: Application) -> laravel::Result<()> {
    let student = User::factory().create().await?;
    for path in [
        "/dashboard/admin/logs",
        "/dashboard/admin/reports/active-users",
        "/dashboard/admin/reports/config-changes",
        "/dashboard/admin/health",
    ] {
        app.get(path).await.assert_redirect_to("/login");
        app.get(path).acting_as(&student).await.assert_forbidden();
    }

    Ok(())
}

#[laravel::test]
async fn the_log_viewer_merges_events_audit_and_requests_with_filters(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let learner = User::factory().create().await?;
    let course = Course::factory().create().await?;
    events::record(NewEvent {
        kind: "lesson.completed",
        organization_id: None,
        user_id: Some(learner.id),
        course_id: Some(course.id),
        payload: json!({}),
        idempotency_key: None,
    })
    .await?;
    audit::log(None, Some(admin.id), "user.suspended", "user", learner.id, json!({})).await?;

    app.get("/dashboard").acting_as(&learner).await.assert_ok();
    assert!(
        RequestLog::query()
            .filter(RequestLog::user_id.eq(learner.id))
            .exists()
            .await?,
        "requests are logged"
    );

    app.get("/dashboard/admin/logs")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("reports/Logs")
        .has("entries.2");

    let filtered = app
        .get(format!("/dashboard/admin/logs?source=learning&course={}", course.id))
        .acting_as(&admin)
        .await;
    filtered
        .assert_inertia()
        .has_count("entries", 1)
        .equals("entries.0.action", "lesson.completed")
        .equals("entries.0.user_name", learner.name.as_str());

    app.get("/dashboard/admin/logs?source=audit&action=suspend")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("entries", 1);

    app.travel(10.minutes());
    app.get("/dashboard/admin/logs?live=1&source=learning")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("entries", 0);

    Ok(())
}

#[laravel::test]
async fn participation_and_active_users_reports(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let teacher = User::factory().instructor().create().await?;
    let learner = User::factory().create().await?;
    let course = create!(Course::factory() { instructor: &teacher }).await?;
    create!(Enrollment {
        user_id: learner.id,
        course_id: course.id
    })
    .await?;
    events::record(NewEvent {
        kind: "lesson.completed",
        organization_id: None,
        user_id: Some(learner.id),
        course_id: Some(course.id),
        payload: json!({}),
        idempotency_key: None,
    })
    .await?;

    app.get(format!("/dashboard/courses/{}/participation", course.slug))
        .acting_as(&learner)
        .await
        .assert_not_found();
    app.get(format!("/dashboard/courses/{}/participation", course.slug))
        .acting_as(&teacher)
        .await
        .assert_inertia()
        .component("reports/Participation")
        .equals("learners.0.email", learner.email.as_str());

    let series = site_reports::active_users(7).await?;
    assert!(series.iter().any(|day| day["users"].as_i64() >= Some(1)));
    app.get("/dashboard/admin/reports/active-users?days=7")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("reports/ActiveUsers")
        .has("series.0");

    Ok(())
}

#[laravel::test]
async fn config_changes_and_health_render(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    audit::log(
        None,
        Some(admin.id),
        "user.role_changed",
        "user",
        admin.id,
        json!({ "role": "admin" }),
    )
    .await?;
    audit::log(None, Some(admin.id), "course.backup_requested", "course", 1, json!({})).await?;

    app.get("/dashboard/admin/reports/config-changes")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("reports/ConfigChanges")
        .has_count("changes", 1)
        .equals("changes.0.action", "user.role_changed");

    site_reports::scheduler_ran().await?;
    app.get("/dashboard/admin/health")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("reports/Health")
        .has("health.queue")
        .has("health.storage.course_media_bytes")
        .has("health.mail.mailer")
        .has("health.scheduler_last_run")
        .equals("health.failed_job_count", 0);

    app.post("/dashboard/admin/health/failed-jobs/999999/retry")
        .acting_as(&admin)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn request_logs_are_purged_after_a_fortnight(app: Application) -> laravel::Result<()> {
    site_reports::record_request(None, "GET", "/old", 200, 5, None).await;
    app.travel(15.days());
    site_reports::record_request(None, "GET", "/new", 200, 5, None).await;

    assert_eq!(site_reports::purge_request_logs().await?, 1);
    assert_eq!(RequestLog::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn the_timeline_lists_upcoming_and_overdue_work(app: Application) -> laravel::Result<()> {
    let learner = User::factory().create().await?;
    let course = Course::factory().published().create().await?;
    create!(Enrollment {
        user_id: learner.id,
        course_id: course.id,
        due_at: (laravel::now() + 20.days()).timestamp(),
    })
    .await?;
    create!(Assessment {
        course_id: course.id,
        title: "Essay",
        closes_at: (laravel::now() + 3.days()).timestamp()
    })
    .await?;
    create!(Assessment {
        course_id: course.id,
        title: "Missed quiz",
        closes_at: (laravel::now() - 2.days()).timestamp()
    })
    .await?;
    create!(LiveSession {
        course_id: course.id,
        title: "Office hours",
        provider_url: "https://meet.example.com/x",
        starts_at: (laravel::now() + 1.days()).timestamp(),
    })
    .await?;

    let week = timeline::for_user(learner.id, timeline::Window::Next7).await?;
    let titles: Vec<&str> = week.iter().map(|item| item.title.as_str()).collect();
    assert_eq!(titles, ["Office hours", "Essay"]);

    let month = timeline::for_user(learner.id, timeline::Window::Next30).await?;
    assert!(month.iter().any(|item| item.kind == "course_due"));

    let overdue = timeline::for_user(learner.id, timeline::Window::Overdue).await?;
    assert_eq!(overdue.len(), 1);
    assert_eq!(overdue[0].title, "Missed quiz");

    app.get("/dashboard?timeline=overdue")
        .acting_as(&learner)
        .await
        .assert_inertia()
        .equals("timeline_window", "overdue")
        .equals("timeline.0.title", "Missed quiz");

    Ok(())
}

#[laravel::test]
async fn users_and_organisations_choose_a_language(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.put("/dashboard/settings/locale")
        .acting_as(&user)
        .form([("locale", "klingon")])
        .await
        .assert_invalid(&["locale"]);

    app.put("/dashboard/settings/locale")
        .acting_as(&user)
        .form([("locale", "es")])
        .await
        .assert_redirect();
    let user = User::find_or_fail(user.id).await?;
    assert_eq!(user.locale.as_deref(), Some("es"));

    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("locale", "es")
        .equals("dir", "ltr");

    app.get("/login")
        .header("accept-language", "es-ES,es;q=0.9")
        .await
        .assert_inertia()
        .equals("locale", "es");

    Ok(())
}
