//! Gap #24: API coverage, idempotency, request logs, lifecycle events, presets, run detail,
//! dry-runs, notification preferences, and queue-level webhook retries.

use app::actions::automations::{presets, runs, scans};
use app::actions::developer::{NewApiKey, api_logs, create_api_key};
use app::jobs::automations::{DeliverWebhook, RunAutomation};
use app::mail::automations::LifecycleEmail;
use app::models::{
    ApiKey, ApiRequestLog, Assessment, AutomationRule, AutomationRun, Course, LearningEvent, Organization,
    OrganizationInvitation, OrganizationMembership, OrganizationRole, Payment, PaymentStatus, User, WebhookDelivery,
};
use laravel::http::client;
use laravel::mail;
use laravel::model::{create, update};
use laravel::queue;
use laravel::testing::prelude::*;

struct Org {
    organization: Organization,
    owner: User,
    course: Course,
}

async fn org() -> laravel::Result<Org> {
    let organization = Organization::factory().create().await?;
    let owner = User::factory().create().await?;
    create!(OrganizationMembership {
        organization_id: organization.id,
        user_id: owner.id,
        role: OrganizationRole::Owner,
    })
    .await?;
    let mut course = Course::factory().published().create().await?;
    update!(course {
        organization_id: organization.id
    })
    .await?;
    Ok(Org {
        organization,
        owner,
        course,
    })
}

async fn key(org: &Org, scopes: &[&str]) -> laravel::Result<(ApiKey, String)> {
    let scopes: Vec<String> = scopes.iter().map(|scope| (*scope).to_owned()).collect();
    create_api_key(
        &org.owner,
        NewApiKey {
            organization_id: org.organization.id,
            name: "Gap key",
            scopes: &scopes,
            expires_at: None,
            rate_limit_per_minute: 1000,
        },
    )
    .await
}

async fn member(org: &Org, role: OrganizationRole) -> laravel::Result<(User, OrganizationMembership)> {
    let user = User::factory().create().await?;
    let membership = create!(OrganizationMembership {
        organization_id: org.organization.id,
        user_id: user.id,
        role,
    })
    .await?;
    Ok((user, membership))
}

async fn events_of(kind: &str) -> laravel::Result<Vec<LearningEvent>> {
    LearningEvent::query().filter(LearningEvent::kind.eq(kind)).get().await
}

// ---- API endpoints -------------------------------------------------------------------------

#[laravel::test]
async fn members_are_listed_role_changed_and_removed(app: Application) -> laravel::Result<()> {
    let org = org().await?;
    let other = self::org().await?;
    let (_, raw) = key(&org, &["members:read", "members:write"]).await?;
    let (learner, membership) = member(&org, OrganizationRole::Member).await?;
    let (_, foreign) = member(&other, OrganizationRole::Member).await?;

    app.get("/api/v1/members")
        .token(&raw)
        .await
        .assert_ok()
        .assert_json_count_at("data", 2)
        .assert_json_path("data.0.user.id", learner.id);

    app.patch(format!("/api/v1/members/{}", membership.id))
        .token(&raw)
        .json(json!({ "role": "instructor" }))
        .await
        .assert_ok()
        .assert_json_path("data.role", "instructor");

    app.patch(format!("/api/v1/members/{}", membership.id))
        .token(&raw)
        .json(json!({ "role": "owner" }))
        .await
        .assert_status(403);

    app.delete(format!("/api/v1/members/{}", foreign.id))
        .token(&raw)
        .await
        .assert_status(404);

    app.delete(format!("/api/v1/members/{}", membership.id))
        .token(&raw)
        .await
        .assert_status(204);
    app.assert_model_missing(&membership).await;
    let removed = events_of("member.removed").await?;
    assert_eq!(removed.len(), 1);
    assert_eq!(removed[0].user_id, Some(learner.id));

    Ok(())
}

#[laravel::test]
async fn member_scopes_are_enforced(app: Application) -> laravel::Result<()> {
    let org = org().await?;
    let (_, raw) = key(&org, &["members:read"]).await?;
    let (_, membership) = member(&org, OrganizationRole::Member).await?;

    app.delete(format!("/api/v1/members/{}", membership.id))
        .token(&raw)
        .await
        .assert_status(403)
        .assert_json_path("error.code", "permission_denied");
    app.get("/api/v1/assessments").token(&raw).await.assert_status(403);
    Ok(())
}

#[laravel::test]
async fn invitations_are_created_with_user_invited_events(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let org = org().await?;
    let (_, raw) = key(&org, &["members:read", "members:write"]).await?;

    app.post("/api/v1/invitations")
        .token(&raw)
        .json(json!({ "email": "New.Person@Example.com", "role": "instructor" }))
        .await
        .assert_created()
        .assert_json_path("data.email", "new.person@example.com")
        .assert_json_path("data.role", "instructor")
        .assert_json_path("data.status", "pending");

    app.post("/api/v1/invitations")
        .token(&raw)
        .json(json!({ "email": "new.person@example.com" }))
        .await
        .assert_status(409);

    app.get("/api/v1/invitations")
        .token(&raw)
        .await
        .assert_ok()
        .assert_json_count_at("data", 1);
    assert_eq!(events_of("user.invited").await?.len(), 1);
    mail.assert_queued_times::<app::mail::organizations::OrganizationInvitationMail>(1);

    Ok(())
}

#[laravel::test]
async fn assessments_submissions_analytics_cohorts_sessions_and_categories(app: Application) -> laravel::Result<()> {
    let org = org().await?;
    let other = self::org().await?;
    let (_, raw) = key(
        &org,
        &[
            "assessments:read",
            "analytics:read",
            "cohorts:read",
            "live_sessions:read",
            "courses:read",
        ],
    )
    .await?;
    let assessment = create!(Assessment {
        course_id: org.course.id,
        title: "Final quiz",
    })
    .await?;
    let foreign = create!(Assessment {
        course_id: other.course.id,
        title: "Elsewhere",
    })
    .await?;
    let (learner, _) = member(&org, OrganizationRole::Member).await?;
    create!(app::models::AssessmentSubmission {
        assessment_id: assessment.id,
        user_id: learner.id,
        score: 80,
        passed: true,
    })
    .await?;

    app.get("/api/v1/assessments")
        .token(&raw)
        .await
        .assert_ok()
        .assert_json_count_at("data", 1)
        .assert_json_path("data.0.title", "Final quiz");
    app.get(format!("/api/v1/assessments/{}", assessment.id))
        .token(&raw)
        .await
        .assert_ok()
        .assert_json_path("data.summary.submissions", 1)
        .assert_json_path("data.summary.passed", 1);
    app.get(format!("/api/v1/assessments/{}", foreign.id))
        .token(&raw)
        .await
        .assert_status(404);
    app.get(format!("/api/v1/assessments/{}/submissions", assessment.id))
        .token(&raw)
        .await
        .assert_ok()
        .assert_json_path("data.0.user.id", learner.id)
        .assert_json_path("data.0.score", 80);

    app::actions::enrollments::enroll(&learner, &org.course, "self").await?;
    app.get("/api/v1/analytics/organization")
        .token(&raw)
        .await
        .assert_ok()
        .assert_json_path("data.members", 2)
        .assert_json_path("data.totals.enrollments", 1);
    app.get(format!("/api/v1/analytics/courses/{}", org.course.id))
        .token(&raw)
        .await
        .assert_ok()
        .assert_json_path("data.totals.learners", 1);
    app.get(format!("/api/v1/analytics/courses/{}", other.course.id))
        .token(&raw)
        .await
        .assert_status(404);

    let cohort = create!(app::models::Cohort {
        organization_id: org.organization.id,
        course_id: org.course.id,
        name: "Spring",
    })
    .await?;
    create!(app::models::LiveSession {
        course_id: org.course.id,
        cohort_id: cohort.id,
        title: "Kick-off",
        provider_url: "https://zoom.us/j/1",
        starts_at: laravel::now().plus(1.day()),
    })
    .await?;
    app.get("/api/v1/cohorts")
        .token(&raw)
        .await
        .assert_ok()
        .assert_json_path("data.0.name", "Spring");
    app.get("/api/v1/live-sessions?upcoming=true")
        .token(&raw)
        .await
        .assert_ok()
        .assert_json_path("data.0.title", "Kick-off");
    app.get("/api/v1/categories").token(&raw).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn the_openapi_document_covers_the_new_endpoints(app: Application) {
    let spec = app.get("/api/v1/openapi.json").await.json();
    for path in [
        "/members",
        "/members/{id}",
        "/invitations",
        "/assessments/{id}/submissions",
        "/analytics/organization",
        "/analytics/courses/{id}",
        "/cohorts",
        "/live-sessions",
        "/categories",
    ] {
        assert!(spec["paths"].get(path).is_some(), "{path} is documented");
    }
    assert!(
        spec["x-event-types"]
            .as_array()
            .is_some_and(|events| events.iter().any(|event| event == "course.overdue"))
    );
}

// ---- Idempotency and request logs ----------------------------------------------------------

#[laravel::test]
async fn idempotency_keys_replay_the_first_response_and_reject_a_different_body(
    app: Application,
) -> laravel::Result<()> {
    let org = org().await?;
    let (_, raw) = key(&org, &["webhooks:write"]).await?;
    let body = json!({ "url": "https://hooks.example.com/a" });

    let first = app
        .post("/api/v1/webhook-endpoints")
        .token(&raw)
        .header("idempotency-key", "create-hook-1")
        .json(body.clone())
        .await;
    first.assert_created();
    let id = first.json()["data"]["id"].as_i64().unwrap();

    let replay = app
        .post("/api/v1/webhook-endpoints")
        .token(&raw)
        .header("idempotency-key", "create-hook-1")
        .json(body)
        .await;
    replay
        .assert_created()
        .assert_header("idempotent-replayed", "true")
        .assert_json_path("data.id", id);
    app.assert_database_count("webhook_endpoints", 1).await;

    app.post("/api/v1/webhook-endpoints")
        .token(&raw)
        .header("idempotency-key", "create-hook-1")
        .json(json!({ "url": "https://hooks.example.com/b" }))
        .await
        .assert_status(409)
        .assert_json_path("error.code", "idempotency_key_reused");

    app.travel(25.hours());
    app.post("/api/v1/webhook-endpoints")
        .token(&raw)
        .header("idempotency-key", "create-hook-1")
        .json(json!({ "url": "https://hooks.example.com/b" }))
        .await
        .assert_created();

    let replays = ApiRequestLog::query()
        .filter(ApiRequestLog::idempotent_replay.eq(true))
        .count()
        .await?;
    assert_eq!(replays, 1);

    Ok(())
}

#[laravel::test]
async fn requests_are_logged_viewable_and_purged_after_thirty_days(app: Application) -> laravel::Result<()> {
    let org = org().await?;
    let (api_key, raw) = key(&org, &["courses:read"]).await?;

    app.get("/api/v1/me").token(&raw).await.assert_ok();
    app.get("/api/v1/enrollments").token(&raw).await.assert_status(403);

    let logs = ApiRequestLog::query().order_by(ApiRequestLog::id).get().await?;
    assert_eq!(logs.len(), 2);
    assert_eq!(logs[0].api_key_id, Some(api_key.id));
    assert_eq!(logs[0].method, "GET");
    assert_eq!(logs[0].path, "/api/v1/me");
    assert_eq!(logs[1].status, 403);
    assert!(logs[0].request_id.is_some());

    app.get(format!(
        "/dashboard/developer/api-logs?organization={}&status=client_error",
        org.organization.id
    ))
    .acting_as(&org.owner)
    .await
    .assert_ok()
    .assert_inertia()
    .component("developer/ApiLogs")
    .has_count("logs", 1)
    .equals("logs.0.status", 403);

    let (stranger, _) = member(&org, OrganizationRole::Member).await?;
    app.get("/dashboard/developer/api-logs")
        .acting_as(&stranger)
        .await
        .assert_forbidden();

    app.travel(31.days());
    app.get("/api/v1/me").token(&raw).await.assert_ok();
    assert_eq!(api_logs::purge().await?, 2);
    app.assert_database_count("api_request_logs", 1).await;

    Ok(())
}

// ---- Lifecycle events ----------------------------------------------------------------------

#[laravel::test]
async fn registration_and_invitation_acceptance_record_events(app: Application) -> laravel::Result<()> {
    let org = org().await?;
    create!(OrganizationInvitation {
        organization_id: org.organization.id,
        email: "joiner@example.com",
        token: "tok",
        invited_by_id: org.owner.id,
        expires_at: laravel::now().plus(3.days()),
    })
    .await?;

    app.post("/register")
        .form([
            ("name", "Joiner"),
            ("email", "joiner@example.com"),
            ("password", "Sup3r-Secret-Pass!"),
            ("password_confirmation", "Sup3r-Secret-Pass!"),
        ])
        .await
        .assert_redirect();

    let registered = events_of("user.registered").await?;
    assert_eq!(registered.len(), 2, "one for the organisation, one platform-wide");
    assert!(
        registered
            .iter()
            .any(|event| event.organization_id == Some(org.organization.id))
    );
    assert_eq!(events_of("member.joined").await?.len(), 1);
    Ok(())
}

#[laravel::test]
async fn cancellations_failures_replies_and_live_sessions_record_events(app: Application) -> laravel::Result<()> {
    let org = org().await?;
    let (learner, _) = member(&org, OrganizationRole::Member).await?;
    let enrollment = app::actions::enrollments::enroll(&learner, &org.course, "self").await?;

    app.put(format!(
        "/dashboard/courses/{}/participants/{}",
        org.course.slug, enrollment.id
    ))
    .acting_as(&org.owner)
    .form([("status", "cancelled")])
    .await
    .assert_redirect();
    assert_eq!(events_of("enrollment.cancelled").await?.len(), 1);

    let payment = create!(Payment {
        user_id: learner.id,
        course_id: org.course.id,
        amount_cents: 1000,
        currency: "usd",
    })
    .await?;
    app::actions::commerce::payments::fail(payment.id).await?;
    app::actions::commerce::payments::fail(payment.id).await?;
    assert_eq!(Payment::find_or_fail(payment.id).await?.status, PaymentStatus::Failed);
    assert_eq!(events_of("payment.failed").await?.len(), 1);

    let mut thread =
        app::actions::social::start_thread(&org.course, &learner, "Question", "How do I start?", None, None).await?;
    app::actions::social::reply(&mut thread, &org.owner, "Like this.", None).await?;
    app::actions::social::reply(&mut thread, &learner, "Thanks!", None).await?;
    let replies = events_of("discussion.replied").await?;
    assert_eq!(replies.len(), 1, "replying to your own thread notifies nobody");
    assert_eq!(replies[0].user_id, Some(learner.id));

    app.post(format!("/dashboard/courses/{}/live-sessions", org.course.slug))
        .acting_as(&org.owner)
        .form([
            ("title", "Office hours"),
            ("provider_url", "https://meet.example.com/x"),
            ("starts_at", "2030-01-01T10:00:00Z"),
            ("duration_minutes", "60"),
            ("status", "scheduled"),
        ])
        .await
        .assert_redirect();
    assert_eq!(events_of("live_session.scheduled").await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn required_courses_record_assignment_and_overdue_events_once_a_day(app: Application) -> laravel::Result<()> {
    let mut org = org().await?;
    update!(org.course {
        required_for_members: true,
        required_due_days: Some(5),
    })
    .await?;
    let (learner, _) = member(&org, OrganizationRole::Member).await?;
    app::actions::enrollments::enroll(&learner, &org.course, "organization").await?;

    let assigned = events_of("required_course.assigned").await?;
    assert_eq!(assigned.len(), 1);
    assert!(assigned[0].payload["due_at"].is_string());

    assert_eq!(scans::overdue().await?, 0);
    app.travel(6.days());
    scans::overdue().await?;
    scans::overdue().await?;
    assert_eq!(events_of("course.overdue").await?.len(), 1, "once per day");
    app.travel(1.day());
    scans::overdue().await?;
    assert_eq!(events_of("course.overdue").await?.len(), 2);

    Ok(())
}

// ---- Presets, run detail, dry-run, filters --------------------------------------------------

#[laravel::test]
async fn presets_install_rules_and_overdue_escalation_emails_admins(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let mut org = org().await?;
    update!(org.course {
        required_for_members: true,
        required_due_days: Some(1),
    })
    .await?;

    for preset in ["required_course_assigned", "overdue_escalation"] {
        app.post(format!(
            "/dashboard/automations/organizations/{}/presets",
            org.organization.id
        ))
        .acting_as(&org.owner)
        .form([("preset", preset)])
        .await
        .assert_redirect();
    }
    app.post(format!(
        "/dashboard/automations/organizations/{}/presets",
        org.organization.id
    ))
    .acting_as(&org.owner)
    .form([("preset", "nope")])
    .await
    .assert_invalid(&["preset"]);
    assert_eq!(AutomationRule::query().count().await?, 2);

    let (learner, _) = member(&org, OrganizationRole::Member).await?;
    app::actions::enrollments::enroll(&learner, &org.course, "organization").await?;
    mail.assert_sent_where::<LifecycleEmail>(|sent| sent.has_to(&learner.email) && sent.subject().contains("assigned"));

    app.travel(2.days());
    scans::overdue().await?;
    app.job(app::jobs::automations::DispatchLearningEvents)
        .await
        .assert_succeeded();
    mail.assert_sent_where::<LifecycleEmail>(|sent| {
        sent.has_to(&org.owner.email) && sent.subject().contains("overdue")
    });

    Ok(())
}

#[laravel::test]
async fn run_detail_shows_event_rule_and_notifications(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let org = org().await?;
    presets::install(&org.owner, org.organization.id, presets::find("welcome").unwrap()).await?;
    let (learner, _) = member(&org, OrganizationRole::Member).await?;
    app::actions::enrollments::enroll(&learner, &org.course, "self").await?;
    let run = AutomationRun::query().first().await?.expect("a run");

    app.get(format!("/dashboard/automations/runs/{}", run.id))
        .acting_as(&org.owner)
        .await
        .assert_ok()
        .assert_inertia()
        .component("automations/Run")
        .equals("run.status", "succeeded")
        .equals("event.type", "enrollment.created")
        .equals("rule.name", "Welcome new learners")
        .has_count("notifications", 1);

    let other = self::org().await?;
    app.get(format!("/dashboard/automations/runs/{}", run.id))
        .acting_as(&other.owner)
        .await
        .assert_not_found();

    app.get(format!(
        "/dashboard/automations/runs?organization={}&status=failed",
        org.organization.id
    ))
    .acting_as(&org.owner)
    .await
    .assert_inertia()
    .component("automations/Runs")
    .has_count("runs", 0);
    app.get(format!(
        "/dashboard/automations/runs?organization={}&status=succeeded&from=2000-01-01",
        org.organization.id
    ))
    .acting_as(&org.owner)
    .await
    .assert_inertia()
    .has_count("runs", 1)
    .equals("pagination.total", 1);
    app.get(format!(
        "/dashboard/automations/notifications?organization={}&channel=email",
        org.organization.id
    ))
    .acting_as(&org.owner)
    .await
    .assert_inertia()
    .component("automations/Notifications")
    .has_count("notifications", 1);

    Ok(())
}

#[laravel::test]
async fn testing_a_recipe_previews_without_sending(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let org = org().await?;
    let rule = presets::install(
        &org.owner,
        org.organization.id,
        presets::find("completion_congrats").unwrap(),
    )
    .await?;

    let preview = runs::dry_run(&rule, &org.owner).await?;
    assert_eq!(preview["event"]["type"], "course.completed");
    assert!(
        preview["preview"]["subject"]
            .as_str()
            .is_some_and(|subject| subject.contains(&org.course.title))
    );

    app.post(format!("/dashboard/automations/rules/{}/test", rule.id))
        .acting_as(&org.owner)
        .await
        .assert_redirect();
    mail.assert_nothing_sent();
    app.assert_database_count("automation_runs", 0).await;
    app.assert_database_count("notification_deliveries", 0).await;

    let other = self::org().await?;
    app.post(format!("/dashboard/automations/rules/{}/test", rule.id))
        .acting_as(&other.owner)
        .await
        .assert_not_found();
    Ok(())
}

// ---- Notification preferences ---------------------------------------------------------------

#[laravel::test]
async fn preferences_and_signed_unsubscribe_links_stop_emails(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let org = org().await?;
    presets::install(&org.owner, org.organization.id, presets::find("welcome").unwrap()).await?;
    let (learner, _) = member(&org, OrganizationRole::Member).await?;

    app.get("/dashboard/notifications/preferences")
        .acting_as(&learner)
        .await
        .assert_ok()
        .assert_inertia()
        .component("notifications/Preferences")
        .equals("preferences.0.email", true);

    let mut first = Course::factory().published().create().await?;
    update!(first {
        organization_id: org.organization.id
    })
    .await?;
    app::actions::enrollments::enroll(&learner, &first, "self").await?;
    let sent = mail.sent::<LifecycleEmail>();
    assert_eq!(sent.len(), 1);
    let link = sent[0].mailable().unsubscribe_url.clone().expect("an unsubscribe link");
    let path = link.split_once("://").map_or(link.as_str(), |(_, rest)| {
        rest.find('/').map_or(rest, |index| &rest[index..])
    });
    assert!(path.contains("/notifications/unsubscribe/"));

    app.get(format!("/notifications/unsubscribe/{}/enrollment", learner.id))
        .await
        .assert_forbidden();
    app.get(path)
        .await
        .assert_ok()
        .assert_inertia()
        .component("notifications/Unsubscribed");

    app::actions::enrollments::enroll(&learner, &org.course, "self").await?;
    mail.assert_sent_times::<LifecycleEmail>(1);
    let skipped = AutomationRun::query()
        .filter(AutomationRun::status.eq("skipped"))
        .count()
        .await?;
    assert_eq!(skipped, 1);

    app.put("/dashboard/notifications/preferences")
        .acting_as(&learner)
        .form([("email[]", "enrollment"), ("in_app[]", "progress")])
        .await
        .assert_redirect();
    assert!(
        app::actions::automations::preferences::allows(
            learner.id,
            "enrollment",
            app::actions::automations::preferences::Channel::Email
        )
        .await?
    );
    assert!(
        !app::actions::automations::preferences::allows(
            learner.id,
            "reminders",
            app::actions::automations::preferences::Channel::InApp
        )
        .await?
    );

    Ok(())
}

// ---- Webhook queue retries and real-network SSRF checks -------------------------------------

#[laravel::test]
async fn webhook_and_run_jobs_release_themselves_with_backoff(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("hooks.example.com/*", 503);
    let _queue = queue::fake();
    let org = org().await?;
    app::actions::developer::webhooks::create_endpoint(
        Some(&org.owner),
        org.organization.id,
        app::actions::developer::webhooks::EndpointInput {
            url: "https://hooks.example.com/x",
            description: None,
            event_types: &["enrollment.created".to_owned()],
        },
    )
    .await?;
    create!(AutomationRule {
        organization_id: org.organization.id,
        name: "Broken",
        event_type: "enrollment.created",
        action_type: "send_email",
        config: json!({ "template": "welcome" }),
    })
    .await?;
    let (learner, _) = member(&org, OrganizationRole::Member).await?;
    app::actions::enrollments::enroll(&learner, &org.course, "self").await?;
    let result = app::actions::automations::fanout::dispatch_pending(100).await?;

    app.job(DeliverWebhook {
        delivery_id: result.deliveries[0],
    })
    .await
    .assert_released_after(60.seconds());
    assert_eq!(
        WebhookDelivery::find_or_fail(result.deliveries[0]).await?.status,
        "retrying"
    );

    app.job(RunAutomation { run_id: result.runs[0] })
        .await
        .assert_succeeded();
    Ok(())
}

fn loopback_allowed() -> Application {
    app::testing::configure()
        .with_env("WEBHOOK_ALLOWED_HOSTS", "127.0.0.1")
        .create()
}

/// A one-shot HTTP server on 127.0.0.1 that records whether it was hit and answers 204.
async fn receiver() -> (u16, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let hits = Arc::new(AtomicUsize::new(0));
    let counter = hits.clone();
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut buffer = vec![0_u8; 65536];
            let _ = socket.read(&mut buffer).await;
            counter.fetch_add(1, Ordering::SeqCst);
            let _ = socket
                .write_all(b"HTTP/1.1 204 No Content\r\ncontent-length: 0\r\nconnection: close\r\n\r\n")
                .await;
        }
    });
    (port, hits)
}

#[laravel::test]
async fn loopback_receivers_are_refused_over_the_real_network(_app: Application) -> laravel::Result<()> {
    use std::sync::atomic::Ordering;

    let (port, hits) = receiver().await;
    let org = org().await?;
    let endpoint = create!(app::models::WebhookEndpoint {
        organization_id: org.organization.id,
        url: format!("http://127.0.0.1:{port}/hook"),
        signing_secret: "whsec_x",
        event_types: json!([]),
    })
    .await?;
    let id =
        app::actions::developer::webhooks::enqueue(endpoint.id, "endpoint.test", "test_loopback", &json!({}), None)
            .await?
            .unwrap();

    app::actions::developer::webhooks::deliver(id).await?;
    let delivery = WebhookDelivery::find_or_fail(id).await?;
    assert_eq!(delivery.status, "failed");
    assert_eq!(
        hits.load(Ordering::SeqCst),
        0,
        "the private receiver was never contacted"
    );

    assert!(
        app::support::developer::webhook_url::validate_with("https://localhost./x", &[]).is_err(),
        "trailing-dot hostnames are normalised"
    );
    Ok(())
}

#[laravel::test]
async fn dns_answers_pointing_at_loopback_are_refused(_app: Application) -> laravel::Result<()> {
    use laravel::http::client::reqwest::dns::{Name, Resolve};
    use std::str::FromStr;

    let resolver = app::support::developer::webhook_url::PublicOnlyResolver::default();
    let answer = resolver.resolve(Name::from_str("localhost").unwrap()).await;
    assert!(
        answer.is_err(),
        "a name resolving to 127.0.0.1 is refused at connect time"
    );
    Ok(())
}

#[laravel::test(app = loopback_allowed)]
async fn an_allowlisted_loopback_receiver_gets_a_signed_delivery(app: Application) -> laravel::Result<()> {
    use std::sync::atomic::Ordering;

    let (port, hits) = receiver().await;
    let org = org().await?;
    let url = format!("http://127.0.0.1:{port}/hook");
    let (endpoint, _) = app::actions::developer::webhooks::create_endpoint(
        Some(&org.owner),
        org.organization.id,
        app::actions::developer::webhooks::EndpointInput {
            url: &url,
            description: None,
            event_types: &[],
        },
    )
    .await?;

    app.post(format!("/dashboard/developer/webhooks/{}/test", endpoint.id))
        .acting_as(&org.owner)
        .await
        .assert_redirect();

    let delivery = WebhookDelivery::query().first().await?.expect("a delivery");
    assert_eq!(delivery.status, "delivered");
    assert_eq!(delivery.status_code, Some(204));
    assert_eq!(hits.load(Ordering::SeqCst), 1);
    Ok(())
}
