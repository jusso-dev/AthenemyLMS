use app::actions::automations::{fanout, runs, scans};
use app::actions::developer::webhooks::{self, EndpointInput};
use app::actions::events::{self, NewEvent};
use app::jobs::automations::{DeliverWebhook, DispatchLearningEvents, RetryDueWork};
use app::mail::automations::LifecycleEmail;
use app::models::{
    AutomationRule, AutomationRun, Cohort, Course, Enrollment, NotificationDelivery, Organization,
    OrganizationMembership, OrganizationRole, User, WebhookDelivery, WebhookDeliveryAttempt, WebhookEndpoint,
};
use app::support::developer::signing;
use laravel::http::client;
use laravel::mail;
use laravel::model::{create, update};
use laravel::queue;
use laravel::testing::prelude::*;
use serde_json::Value;

struct Org {
    organization: Organization,
    admin: User,
    course: Course,
}

async fn org() -> laravel::Result<Org> {
    let organization = Organization::factory().create().await?;
    let admin = User::factory().create().await?;
    create!(OrganizationMembership {
        organization_id: organization.id,
        user_id: admin.id,
        role: OrganizationRole::Admin,
    })
    .await?;
    let mut course = Course::factory().published().create().await?;
    update!(course {
        organization_id: organization.id
    })
    .await?;

    Ok(Org {
        organization,
        admin,
        course,
    })
}

async fn rule(org: &Org, event_type: &str, action_type: &str, config: Value) -> laravel::Result<AutomationRule> {
    create!(AutomationRule {
        organization_id: org.organization.id,
        name: format!("{event_type} → {action_type}"),
        event_type,
        action_type,
        enabled: true,
        config,
    })
    .await
}

async fn learner_enrolled(org: &Org) -> laravel::Result<User> {
    let learner = User::factory().create().await?;
    create!(OrganizationMembership {
        organization_id: org.organization.id,
        user_id: learner.id,
    })
    .await?;
    app::actions::enrollments::enroll(&learner, &org.course, "self").await?;
    Ok(learner)
}

async fn endpoint(org: &Org, event_types: &[&str]) -> laravel::Result<(WebhookEndpoint, String)> {
    let event_types: Vec<String> = event_types.iter().map(|event| (*event).to_owned()).collect();
    webhooks::create_endpoint(
        Some(&org.admin),
        org.organization.id,
        EndpointInput {
            url: "https://hooks.example.com/athenemy",
            description: None,
            event_types: &event_types,
        },
    )
    .await
}

#[laravel::test]
async fn recording_an_event_queues_the_dispatcher(_app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let org = org().await?;

    events::record(NewEvent {
        kind: "course.completed",
        organization_id: Some(org.organization.id),
        user_id: Some(org.admin.id),
        course_id: Some(org.course.id),
        payload: json!({}),
        idempotency_key: None,
    })
    .await?;

    queue.assert_pushed::<DispatchLearningEvents>();
    Ok(())
}

#[laravel::test]
async fn enrolment_fans_out_to_rules_and_endpoints_exactly_once(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    let org = org().await?;
    let welcome = rule(
        &org,
        "enrollment.created",
        "send_email",
        json!({ "template": "welcome" }),
    )
    .await?;
    rule(
        &org,
        "course.completed",
        "send_email",
        json!({ "template": "course_completed" }),
    )
    .await?;
    let (subscribed, _) = endpoint(&org, &["enrollment.created"]).await?;
    endpoint(&org, &["certificate.issued"]).await?;

    learner_enrolled(&org).await?;

    let first = fanout::dispatch_pending(100).await?;
    assert_eq!(first.events, 1);
    assert_eq!(first.runs.len(), 1);
    assert_eq!(first.deliveries.len(), 1);

    let again = fanout::dispatch_pending(100).await?;
    assert_eq!(again.events, 0);

    let run = AutomationRun::find_or_fail(first.runs[0]).await?;
    assert_eq!(run.automation_rule_id, Some(welcome.id));
    let delivery = WebhookDelivery::find_or_fail(first.deliveries[0]).await?;
    assert_eq!(delivery.webhook_endpoint_id, subscribed.id);
    assert_eq!(delivery.event_type, "enrollment.created");

    app.assert_database_count("automation_runs", 1).await;
    app.assert_database_count("webhook_deliveries", 1).await;
    app.assert_database_missing("learning_events", json!({ "dispatched_at": null }))
        .await;

    Ok(())
}

#[laravel::test]
async fn course_conditions_filter_rules(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    let org = org().await?;
    let mut other = Course::factory().published().create().await?;
    update!(other {
        organization_id: org.organization.id
    })
    .await?;
    rule(
        &org,
        "enrollment.created",
        "in_app",
        json!({ "conditions": { "course_id": other.id } }),
    )
    .await?;

    learner_enrolled(&org).await?;
    let result = fanout::dispatch_pending(100).await?;

    assert!(result.runs.is_empty());
    app.assert_database_count("automation_runs", 0).await;
    Ok(())
}

#[laravel::test]
async fn welcome_emails_are_sent_and_logged_once(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let org = org().await?;
    rule(
        &org,
        "enrollment.created",
        "send_email",
        json!({ "template": "welcome", "intro": "Glad you're here." }),
    )
    .await?;

    let learner = learner_enrolled(&org).await?;

    let run = AutomationRun::query().first().await?.expect("a run was created");
    assert_eq!(run.status, "succeeded");
    mail.assert_sent_times::<LifecycleEmail>(1);
    mail.assert_sent_where::<LifecycleEmail>(|sent| {
        sent.has_to(&learner.email)
            && sent.subject() == format!("You're enrolled in {}", org.course.title)
            && sent.html().is_some_and(|html| html.contains("Glad you"))
    });
    app.assert_database_has(
        "notification_deliveries",
        json!({ "automation_run_id": run.id, "channel": "email", "status": "sent", "template": "welcome" }),
    )
    .await;

    runs::replay(&org.admin, &mut AutomationRun::find_or_fail(run.id).await?, false).await?;
    mail.assert_sent_times::<LifecycleEmail>(1);

    let mut forced = AutomationRun::find_or_fail(run.id).await?;
    assert!(runs::replay(&org.admin, &mut forced, true).await?);
    runs::execute(run.id).await?;
    mail.assert_sent_times::<LifecycleEmail>(2);
    app.assert_database_has(
        "audit_logs",
        json!({ "action": "automation_run.replayed", "entity_id": run.id.to_string() }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn every_lifecycle_template_renders(_app: Application) -> laravel::Result<()> {
    for (template, _, _) in app::mail::automations::TEMPLATES {
        let email = mail::render(LifecycleEmail {
            template: (*template).to_owned(),
            subject: LifecycleEmail::subject_for(template, "Rust 101", Some("2026-12-24"), None),
            learner_name: "Ada".into(),
            course_title: "Rust 101".into(),
            action_url: "https://athenemy.test/learn/rust-101".into(),
            certificate_number: Some("ATH-1".into()),
            days_inactive: Some(9),
            due_at: Some("2026-12-24".into()),
            score: Some("92%".into()),
            intro: None,
            days_overdue: Some(2),
            subject_name: Some("Sam".into()),
            unsubscribe_url: Some("https://athenemy.test/notifications/unsubscribe/1/enrollment?signature=x".into()),
            preferences_url: Some("https://athenemy.test/dashboard/notifications/preferences".into()),
        })?;
        assert!(email.subject().contains("Rust 101"), "{template} subject");
        assert!(
            email.html().is_some_and(|html| html.contains("Rust 101")),
            "{template} body"
        );
        assert!(
            email
                .html()
                .is_some_and(|html| html.contains("/notifications/unsubscribe/1/enrollment")),
            "{template} unsubscribe link"
        );
    }

    Ok(())
}

#[laravel::test]
async fn in_app_notifications_feed_the_inbox(app: Application) -> laravel::Result<()> {
    let org = org().await?;
    rule(
        &org,
        "enrollment.created",
        "in_app",
        json!({ "title": "Welcome to {course}" }),
    )
    .await?;
    let learner = learner_enrolled(&org).await?;

    let notification = NotificationDelivery::query()
        .filter(NotificationDelivery::user_id.eq(learner.id))
        .first()
        .await?
        .expect("an in-app notification");
    assert_eq!(
        notification.subject.as_deref(),
        Some(format!("Welcome to {}", org.course.title).as_str())
    );

    app.get("/dashboard/notifications")
        .acting_as(&learner)
        .await
        .assert_ok()
        .assert_inertia()
        .component("notifications/Index")
        .equals("unread_notifications", 1)
        .has_count("notifications.data", 1);

    app.patch(format!("/dashboard/notifications/{}", notification.id))
        .acting_as(&learner)
        .await
        .assert_redirect();
    assert!(
        NotificationDelivery::find_or_fail(notification.id)
            .await?
            .read_at
            .is_some()
    );

    let stranger = User::factory().create().await?;
    app.patch(format!("/dashboard/notifications/{}", notification.id))
        .acting_as(&stranger)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn mark_all_read_clears_the_unread_count(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    for index in 0..3 {
        create!(NotificationDelivery {
            user_id: user.id,
            channel: "in_app",
            recipient: format!("user:{}", user.id),
            template: "in_app",
            subject: format!("Notice {index}"),
            status: "sent",
        })
        .await?;
    }

    app.delete("/dashboard/notifications")
        .acting_as(&user)
        .await
        .assert_redirect();

    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("unread_notifications", 0);
    Ok(())
}

#[laravel::test]
async fn enrol_and_cohort_actions_run_for_the_learner(app: Application) -> laravel::Result<()> {
    let org = org().await?;
    let mut follow_up = Course::factory().published().create().await?;
    update!(follow_up {
        organization_id: org.organization.id
    })
    .await?;
    let cohort = create!(Cohort {
        organization_id: org.organization.id,
        course_id: org.course.id,
        name: "Spring",
    })
    .await?;
    rule(
        &org,
        "enrollment.created",
        "add_to_cohort",
        json!({ "cohort_id": cohort.id, "conditions": { "course_id": org.course.id } }),
    )
    .await?;
    rule(
        &org,
        "enrollment.created",
        "enroll_in_course",
        json!({ "course_id": follow_up.id, "conditions": { "course_id": org.course.id } }),
    )
    .await?;

    let learner = learner_enrolled(&org).await?;

    app.assert_database_has(
        "cohort_memberships",
        json!({ "cohort_id": cohort.id, "user_id": learner.id }),
    )
    .await;
    assert!(Enrollment::find_for(learner.id, follow_up.id).await?.is_some());
    app.assert_database_missing("automation_runs", json!({ "status": "failed" }))
        .await;
    Ok(())
}

#[laravel::test]
async fn webhooks_are_signed_and_recorded(_app: Application) -> laravel::Result<()> {
    let http = client::fake().with("hooks.example.com/*", 200);
    let org = org().await?;
    let (endpoint, secret) = endpoint(&org, &["enrollment.created"]).await?;

    learner_enrolled(&org).await?;

    let delivery = WebhookDelivery::query().first().await?.expect("a delivery");
    assert_eq!(delivery.status, "delivered");
    assert_eq!(delivery.status_code, Some(200));

    http.assert_sent(|request| {
        let body = std::str::from_utf8(request.body()).unwrap_or_default();
        let header = request.header("athenemy-signature").unwrap_or_default();
        let now = laravel::now().timestamp().as_second();
        request.url() == "https://hooks.example.com/athenemy"
            && request.header("athenemy-event") == Some("enrollment.created")
            && request.header("athenemy-delivery") == Some(delivery.id.to_string().as_str())
            && signing::verify(&secret, header, body, now, 300)
            && !signing::verify("whsec_wrong", header, body, now, 300)
    });

    let attempt = WebhookDeliveryAttempt::query().first().await?.expect("an attempt");
    assert_eq!(attempt.attempt, 1);
    assert!(attempt.signed_at.is_some());
    assert!(
        WebhookEndpoint::find_or_fail(endpoint.id)
            .await?
            .last_delivery_at
            .is_some()
    );
    assert_ne!(
        WebhookEndpoint::find_or_fail(endpoint.id)
            .await?
            .signing_secret
            .as_str(),
        ""
    );

    Ok(())
}

#[laravel::test]
async fn failed_webhooks_retry_with_exponential_backoff_then_fail(app: Application) -> laravel::Result<()> {
    let http = client::fake().with("hooks.example.com/*", 503);
    let org = org().await?;
    endpoint(&org, &["enrollment.created"]).await?;
    learner_enrolled(&org).await?;

    let id = WebhookDelivery::query().first().await?.expect("a delivery").id;
    let delivery = WebhookDelivery::find_or_fail(id).await?;
    assert_eq!(delivery.status, "retrying");
    assert_eq!(delivery.attempts, 1);
    let next = delivery.next_retry_at.expect("a retry time");
    assert_eq!(next.as_second() - laravel::now().timestamp().as_second(), 60);

    app.job(RetryDueWork).await.assert_succeeded();
    assert_eq!(WebhookDelivery::find_or_fail(id).await?.attempts, 1, "not due yet");

    for attempt in 2..=webhooks::MAX_ATTEMPTS {
        app.travel(webhooks::retry_delay(attempt - 1).seconds());
        app.job(RetryDueWork).await.assert_succeeded();
        assert_eq!(WebhookDelivery::find_or_fail(id).await?.attempts, attempt);
    }

    let delivery = WebhookDelivery::find_or_fail(id).await?;
    assert_eq!(delivery.status, "failed");
    assert!(delivery.next_retry_at.is_none());
    assert_eq!(delivery.status_code, Some(503));
    http.assert_sent_count(webhooks::MAX_ATTEMPTS as usize);
    app.assert_database_count("webhook_delivery_attempts", i64::from(webhooks::MAX_ATTEMPTS) as u64)
        .await;

    Ok(())
}

#[laravel::test]
async fn replay_resends_a_failed_delivery(app: Application) -> laravel::Result<()> {
    let http = client::fake().with("hooks.example.com/*", client::sequence().push(400).push(204));
    let org = org().await?;
    endpoint(&org, &["enrollment.created"]).await?;
    learner_enrolled(&org).await?;

    let id = WebhookDelivery::query().first().await?.expect("a delivery").id;
    assert_eq!(
        WebhookDelivery::find_or_fail(id).await?.status,
        "failed",
        "4xx is not retried"
    );

    app.post(format!("/dashboard/developer/deliveries/{id}/replay"))
        .acting_as(&org.admin)
        .await
        .assert_redirect();

    let delivery = WebhookDelivery::find_or_fail(id).await?;
    assert_eq!(delivery.status, "delivered");
    assert_eq!(delivery.status_code, Some(204));
    http.assert_sent_count(2);
    app.assert_database_count("webhook_delivery_attempts", 2).await;

    let stranger = org_admin_elsewhere().await?;
    app.post(format!("/dashboard/developer/deliveries/{id}/replay"))
        .acting_as(&stranger)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_test_button_reports_the_endpoint_response(app: Application) -> laravel::Result<()> {
    let http = client::fake().with("hooks.example.com/*", 202);
    let org = org().await?;
    let (endpoint, _) = endpoint(&org, &[]).await?;

    app.post(format!("/dashboard/developer/webhooks/{}/test", endpoint.id))
        .acting_as(&org.admin)
        .await
        .assert_redirect();

    http.assert_sent(|request| request.header("athenemy-event") == Some("endpoint.test"));
    app.assert_database_has(
        "webhook_deliveries",
        json!({ "event_type": "endpoint.test", "status": "delivered", "status_code": 202 }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn private_webhook_destinations_are_refused(app: Application) -> laravel::Result<()> {
    let org = org().await?;

    for url in [
        "http://hooks.example.com/x",
        "https://127.0.0.1/x",
        "https://10.0.0.5/x",
        "https://localhost/x",
        "https://hooks.example.com:8443/x",
    ] {
        app.post("/dashboard/developer/webhooks")
            .acting_as(&org.admin)
            .form([
                ("organization_id", org.organization.id.to_string().as_str()),
                ("url", url),
            ])
            .await
            .assert_invalid(&["url"]);
    }
    app.assert_database_count("webhook_endpoints", 0).await;
    Ok(())
}

#[laravel::test]
async fn automation_failures_retry_then_fail(_app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    let org = org().await?;
    rule(
        &org,
        "enrollment.created",
        "webhook",
        json!({ "webhook_endpoint_id": 999_999 }),
    )
    .await?;
    learner_enrolled(&org).await?;

    let result = fanout::dispatch_pending(100).await?;
    runs::execute(result.runs[0]).await?;

    let run = AutomationRun::find_or_fail(result.runs[0]).await?;
    assert_eq!(run.status, "failed", "a misconfigured rule fails without retrying");
    assert!(run.error.unwrap_or_default().contains("webhook endpoint"));

    Ok(())
}

#[laravel::test]
async fn disabled_rules_skip_queued_runs(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    let org = org().await?;
    let mut rule = rule(&org, "enrollment.created", "in_app", json!({})).await?;
    learner_enrolled(&org).await?;
    let result = fanout::dispatch_pending(100).await?;

    update!(rule { enabled: false }).await?;
    runs::execute(result.runs[0]).await?;

    assert_eq!(AutomationRun::find_or_fail(result.runs[0]).await?.status, "skipped");
    app.assert_database_count("notification_deliveries", 0).await;
    Ok(())
}

#[laravel::test]
async fn inactivity_scans_nudge_once_per_episode(app: Application) -> laravel::Result<()> {
    let org = org().await?;
    rule(&org, "learner.inactive", "in_app", json!({ "inactive_days": 5 })).await?;
    let learner = learner_enrolled(&org).await?;

    assert_eq!(scans::inactivity().await?, 0, "a fresh enrolment is active");

    app.travel(6.days());
    assert_eq!(scans::inactivity().await?, 1);
    DispatchLearningEvents.dispatch().await?;
    assert_eq!(scans::inactivity().await?, 1, "the same episode is found again");
    DispatchLearningEvents.dispatch().await?;

    app.assert_database_count("learning_events", 2).await;
    let nudges = NotificationDelivery::query()
        .filter(NotificationDelivery::user_id.eq(learner.id))
        .count()
        .await?;
    assert_eq!(nudges, 1, "one nudge per inactivity episode");

    app.travel(1.days());
    scans::inactivity().await?;
    DispatchLearningEvents.dispatch().await?;
    let nudges = NotificationDelivery::query()
        .filter(NotificationDelivery::user_id.eq(learner.id))
        .count()
        .await?;
    assert_eq!(nudges, 1, "still the same episode a day later");

    Ok(())
}

#[laravel::test]
async fn due_date_reminders_are_deduplicated(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let org = org().await?;
    rule(
        &org,
        "enrollment.due_soon",
        "send_email",
        json!({ "template": "due_date_reminder", "within_days": 3 }),
    )
    .await?;
    let learner = learner_enrolled(&org).await?;
    let mut enrollment = Enrollment::find_for(learner.id, org.course.id)
        .await?
        .expect("enrolled");
    update!(enrollment {
        due_at: (laravel::now() + 10.days()).timestamp()
    })
    .await?;

    assert_eq!(scans::due_dates().await?, 0, "not within the window yet");

    app.travel(8.days());
    scans::due_dates().await?;
    DispatchLearningEvents.dispatch().await?;
    scans::due_dates().await?;
    DispatchLearningEvents.dispatch().await?;

    mail.assert_sent_times::<LifecycleEmail>(1);
    mail.assert_sent_where::<LifecycleEmail>(|sent| sent.mailable().template == "due_date_reminder");
    Ok(())
}

#[laravel::test]
async fn admins_manage_rules_and_others_cannot(app: Application) -> laravel::Result<()> {
    let org = org().await?;

    app.get("/dashboard/automations")
        .acting_as(&org.admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("automations/Index")
        .equals("organization.id", org.organization.id);

    app.post(format!(
        "/dashboard/automations/organizations/{}/rules",
        org.organization.id
    ))
    .acting_as(&org.admin)
    .form([
        ("name", "Welcome"),
        ("event_type", "enrollment.created"),
        ("action_type", "send_email"),
        ("template", "welcome"),
        ("enabled", "1"),
    ])
    .await
    .assert_redirect();
    let rule = AutomationRule::query().first().await?.expect("rule created");
    assert!(rule.enabled);
    assert_eq!(rule.config["template"], "welcome");

    app.post(format!("/dashboard/automations/rules/{}/toggle", rule.id))
        .acting_as(&org.admin)
        .await
        .assert_redirect();
    assert!(!AutomationRule::find_or_fail(rule.id).await?.enabled);
    app.assert_database_has("audit_logs", json!({ "action": "automation_rule.disabled" }))
        .await;

    let member = User::factory().create().await?;
    create!(OrganizationMembership {
        organization_id: org.organization.id,
        user_id: member.id
    })
    .await?;
    app.get("/dashboard/automations")
        .acting_as(&member)
        .await
        .assert_forbidden();
    app.post(format!("/dashboard/automations/rules/{}/toggle", rule.id))
        .acting_as(&member)
        .await
        .assert_not_found();

    Ok(())
}

async fn org_admin_elsewhere() -> laravel::Result<User> {
    let other = Organization::factory().create().await?;
    let admin = User::factory().create().await?;
    create!(OrganizationMembership {
        organization_id: other.id,
        user_id: admin.id,
        role: OrganizationRole::Owner,
    })
    .await?;
    Ok(admin)
}

#[laravel::test]
async fn deliveries_left_sending_are_reclaimed(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("hooks.example.com/*", 200);
    let _queue = queue::fake();
    let org = org().await?;
    endpoint(&org, &["enrollment.created"]).await?;
    learner_enrolled(&org).await?;
    let result = fanout::dispatch_pending(100).await?;
    let id = result.deliveries[0];

    laravel::db::query!("UPDATE webhook_deliveries SET status = 'sending', attempts = 1 WHERE id = {id}")
        .update()
        .await?;
    app.job(DeliverWebhook { delivery_id: id }).await.assert_succeeded();
    assert_eq!(
        WebhookDelivery::find_or_fail(id).await?.status,
        "sending",
        "fresh lease is respected"
    );

    app.travel(10.minutes());
    app.job(DeliverWebhook { delivery_id: id }).await.assert_succeeded();
    assert_eq!(WebhookDelivery::find_or_fail(id).await?.status, "delivered");
    Ok(())
}
