use app::actions::{badges, learning};
use app::models::{
    Assessment, AssessmentSubmission, BadgeAward, BadgeClass, Cohort, Course, CourseSection, Enrollment, LearningEvent,
    Lesson, NotificationDelivery, Organization, OrganizationMembership, OrganizationRole, SubmissionStatus, User,
};
use laravel::http::client::Attachment;
use laravel::model::{create, update};
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::{Value, json};

struct Fixture {
    organization: Organization,
    owner: User,
    teacher: User,
    learner: User,
    course: Course,
    lessons: Vec<Lesson>,
}

async fn fixture() -> laravel::Result<Fixture> {
    let organization = Organization::factory().create().await?;
    let owner = User::factory().create().await?;
    let teacher = User::factory().instructor().create().await?;
    let learner = create!(User::factory() { name: "Lena Learner" }).await?;
    for (user, role) in [
        (&owner, OrganizationRole::Owner),
        (&teacher, OrganizationRole::Instructor),
        (&learner, OrganizationRole::Member),
    ] {
        create!(OrganizationMembership {
            organization_id: organization.id,
            user_id: user.id,
            role,
        })
        .await?;
    }
    let course = course_in(&organization, &teacher, "Badge basics").await?;
    let section = create!(CourseSection {
        course: &course,
        title: "Only section"
    })
    .await?;
    let mut lessons = Vec::new();
    for position in 0..2 {
        lessons.push(
            create!(Lesson {
                section: &section,
                title: format!("Lesson {position}"),
                slug: format!("lesson-{position}"),
                position,
            })
            .await?,
        );
    }
    enrol(&learner, &course).await?;

    Ok(Fixture {
        organization,
        owner,
        teacher,
        learner,
        course,
        lessons,
    })
}

async fn course_in(organization: &Organization, teacher: &User, title: &str) -> laravel::Result<Course> {
    let mut course = create!(Course::factory().published() { instructor: teacher, title }).await?;
    update!(course {
        organization_id: organization.id
    })
    .await?;
    Ok(course)
}

async fn enrol(user: &User, course: &Course) -> laravel::Result<Enrollment> {
    create!(Enrollment {
        user_id: user.id,
        course_id: course.id
    })
    .await
}

async fn complete_course(fixture: &Fixture) -> laravel::Result<()> {
    for lesson in &fixture.lessons {
        learning::complete_lesson(&fixture.learner, &fixture.course, lesson).await?;
    }
    Ok(())
}

fn criteria(value: Value) -> String {
    value.to_string()
}

async fn create_badge(
    app: &Application,
    fixture: &Fixture,
    name: &str,
    criteria_json: Value,
    extra: &[(&str, &str)],
) -> BadgeClass {
    let criteria_text = criteria(criteria_json);
    let mut fields = vec![
        ("name", name),
        ("description", "Shows real progress."),
        ("criteria", criteria_text.as_str()),
        ("aggregation", "all"),
        ("status", "active"),
    ];
    for (key, value) in extra {
        fields.retain(|(existing, _)| existing != key);
        fields.push((key, value));
    }
    app.post(format!("/dashboard/badges?organization={}", fixture.organization.id))
        .acting_as(&fixture.owner)
        .form(fields)
        .await
        .assert_redirect();

    BadgeClass::query()
        .filter(BadgeClass::name.eq(name))
        .first_or_fail()
        .await
        .expect("badge was created")
}

async fn live_awards(badge: &BadgeClass) -> laravel::Result<Vec<BadgeAward>> {
    BadgeAward::query()
        .filter(BadgeAward::badge_class_id.eq(badge.id) & BadgeAward::revoked_at.is_null())
        .get()
        .await
}

#[laravel::test]
async fn completing_a_course_awards_its_badge_once(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let badge = create_badge(
        &app,
        &fixture,
        "Finisher",
        json!([{ "type": "course_completion", "course_id": fixture.course.id }]),
        &[],
    )
    .await;
    assert!(live_awards(&badge).await?.is_empty());

    complete_course(&fixture).await?;
    let awards = live_awards(&badge).await?;
    assert_eq!(awards.len(), 1);
    assert_eq!(awards[0].user_id, fixture.learner.id);
    assert_eq!(awards[0].method, "auto");

    // Replaying the event and re-evaluating never double-awards...
    let event = LearningEvent::query()
        .filter(LearningEvent::kind.eq("course.completed"))
        .first_or_fail()
        .await?;
    app::listeners::achievements::recognize(&event).await?;
    badges::evaluate_user(fixture.learner.id, Some(fixture.organization.id)).await?;
    badges::award_existing_earners(&badge).await?;
    assert_eq!(live_awards(&badge).await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn awarding_records_an_event_and_an_in_app_notification(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    create_badge(
        &app,
        &fixture,
        "Finisher",
        json!([{ "type": "course_completion", "course_id": fixture.course.id }]),
        &[],
    )
    .await;

    complete_course(&fixture).await?;

    let event = LearningEvent::query()
        .filter(LearningEvent::kind.eq("badge.awarded"))
        .first_or_fail()
        .await?;
    assert_eq!(event.user_id, Some(fixture.learner.id));
    assert_eq!(event.organization_id, Some(fixture.organization.id));
    assert_eq!(event.payload["badge"]["name"], "Finisher");
    let notice = NotificationDelivery::query()
        .filter(NotificationDelivery::user_id.eq(fixture.learner.id) & NotificationDelivery::channel.eq("in_app"))
        .filter(NotificationDelivery::template.eq("badge_awarded"))
        .first_or_fail()
        .await?;
    assert_eq!(notice.subject.as_deref(), Some("You earned the Finisher badge"));
    assert!(app::support::developer::is_event_type("badge.awarded"));

    Ok(())
}

#[laravel::test]
async fn criteria_combine_with_all_and_any(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let second = course_in(&fixture.organization, &fixture.teacher, "Second course").await?;
    let assessment = create!(Assessment::factory() { course: &fixture.course, passing_score: 60 }).await?;
    let combined = json!([
        { "type": "courses_completed", "course_ids": [fixture.course.id, second.id], "count": 1 },
        { "type": "assessment_passed", "assessment_id": assessment.id, "min_score": 80 },
    ]);
    let all = create_badge(&app, &fixture, "Both", combined.clone(), &[]).await;
    let any = create_badge(&app, &fixture, "Either", combined, &[("aggregation", "any")]).await;

    create!(AssessmentSubmission {
        assessment_id: assessment.id,
        user_id: fixture.learner.id,
        score: 70,
        passed: true,
        status: SubmissionStatus::Graded,
    })
    .await?;
    badges::evaluate_user(fixture.learner.id, Some(fixture.organization.id)).await?;
    assert!(
        live_awards(&all).await?.is_empty(),
        "70 is below the badge's 80 minimum"
    );
    assert!(live_awards(&any).await?.is_empty());

    complete_course(&fixture).await?;
    assert_eq!(
        live_awards(&any).await?.len(),
        1,
        "one of two courses meets the N-of-set criterion"
    );
    assert!(live_awards(&all).await?.is_empty());

    create!(AssessmentSubmission {
        assessment_id: assessment.id,
        user_id: fixture.learner.id,
        attempt_number: 2,
        score: 85,
        passed: true,
        status: SubmissionStatus::Graded,
    })
    .await?;
    badges::evaluate_user(fixture.learner.id, Some(fixture.organization.id)).await?;
    assert_eq!(live_awards(&all).await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn joining_a_cohort_earns_a_cohort_badge(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let cohort = create!(Cohort {
        course_id: fixture.course.id,
        name: "Spring"
    })
    .await?;
    let badge = create_badge(
        &app,
        &fixture,
        "Spring cohort",
        json!([{ "type": "cohort_member", "cohort_id": cohort.id }]),
        &[],
    )
    .await;

    app.post(format!(
        "/dashboard/courses/{}/cohorts/{}/members",
        fixture.course.slug, cohort.id
    ))
    .acting_as(&fixture.teacher)
    .form([("user_id", fixture.learner.id.to_string())])
    .await
    .assert_redirect();

    assert_eq!(live_awards(&badge).await?.len(), 1);
    Ok(())
}

#[laravel::test]
async fn manual_badges_are_awarded_with_a_reason_and_revoked(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let badge = create_badge(
        &app,
        &fixture,
        "Helper",
        json!([{ "type": "manual", "roles": ["instructor"] }]),
        &[],
    )
    .await;
    badges::evaluate_user(fixture.learner.id, Some(fixture.organization.id)).await?;
    assert!(
        live_awards(&badge).await?.is_empty(),
        "manual criteria never award themselves"
    );

    let award_url = format!("/dashboard/badges/{}/awards", badge.id);
    app.post(&award_url)
        .acting_as(&fixture.learner)
        .form([("user_id", fixture.learner.id.to_string()), ("reason", "Me!".into())])
        .await
        .assert_not_found();
    app.post(&award_url)
        .acting_as(&fixture.teacher)
        .form([("user_id", fixture.learner.id.to_string())])
        .await
        .assert_invalid(&["reason"]);
    app.post(&award_url)
        .acting_as(&fixture.teacher)
        .form([
            ("user_id", fixture.learner.id.to_string()),
            ("reason", "Ran the study group".into()),
        ])
        .await
        .assert_redirect();
    app.post(&award_url)
        .acting_as(&fixture.teacher)
        .form([("user_id", fixture.learner.id.to_string()), ("reason", "Again".into())])
        .await
        .assert_invalid(&["user_id"]);

    let award = live_awards(&badge).await?.remove(0);
    assert_eq!(award.reason.as_deref(), Some("Ran the study group"));
    assert_eq!(award.awarded_by_id, Some(fixture.teacher.id));

    let revoke = format!("/dashboard/badge-awards/{}/revocation", award.uuid);
    app.post(&revoke)
        .acting_as(&fixture.teacher)
        .form([("reason", "x")])
        .await
        .assert_not_found();
    app.post(&revoke)
        .acting_as(&fixture.owner)
        .form([("reason", "Awarded in error")])
        .await
        .assert_redirect();

    let award = BadgeAward::find_or_fail(award.id).await?;
    assert!(award.is_revoked());
    app.get(format!("/badges/assertions/{}", award.uuid))
        .await
        .assert_status(410)
        .assert_json_path("revoked", true)
        .assert_json_path("revocationReason", "Awarded in error");
    app.assert_database_has(
        "audit_logs",
        json!({ "action": "badge.revoked", "actor_id": fixture.owner.id }),
    )
    .await;

    // A revoked badge can be earned again...
    app.post(&award_url)
        .acting_as(&fixture.owner)
        .form([
            ("user_id", fixture.learner.id.to_string()),
            ("reason", "Earned properly".into()),
        ])
        .await
        .assert_redirect();
    assert_eq!(live_awards(&badge).await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn badges_with_an_expiry_show_as_expired_after_it_passes(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let badge = create_badge(
        &app,
        &fixture,
        "Annual refresher",
        json!([{ "type": "course_completion", "course_id": fixture.course.id }]),
        &[("expiry_days", "30")],
    )
    .await;
    complete_course(&fixture).await?;
    let award = live_awards(&badge).await?.remove(0);
    let expires = award.expires_at.expect("expiry set");
    assert!(expires > (laravel::now() + 29.days()).timestamp());
    assert_eq!(award.state(), "valid");

    app.travel(31.days());
    let award = BadgeAward::find_or_fail(award.id).await?;
    assert_eq!(award.state(), "expired");
    app.get(format!("/badges/assertions/{}", award.uuid))
        .await
        .assert_ok()
        .assert_json_path("expires", expires.to_string());
    app.get(format!("/dashboard/my-badges/{}", award.uuid))
        .acting_as(&fixture.learner)
        .await
        .assert_inertia()
        .component("badges/MyBadge")
        .equals("award.state", "expired");

    Ok(())
}

#[laravel::test]
async fn hosted_open_badges_documents_have_the_required_fields(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let badge = create_badge(
        &app,
        &fixture,
        "Finisher",
        json!([{ "type": "course_completion", "course_id": fixture.course.id }]),
        &[("criteria_narrative", "Complete every lesson.")],
    )
    .await;
    complete_course(&fixture).await?;
    let award = live_awards(&badge).await?.remove(0);
    let base = laravel::config().app.url.trim_end_matches('/').to_owned();
    let assertion_id = format!("{base}/badges/assertions/{}", award.uuid);

    let response = app.get(format!("/badges/assertions/{}", award.uuid)).await;
    response
        .assert_ok()
        .assert_header("content-type", "application/ld+json; charset=utf-8")
        .assert_header("access-control-allow-origin", "*");
    let assertion = response.json();
    assert_eq!(assertion["@context"], "https://w3id.org/openbadges/v2");
    assert_eq!(assertion["type"], "Assertion");
    assert_eq!(assertion["id"], assertion_id);
    assert_eq!(assertion["badge"], format!("{base}/badges/{}", badge.uuid));
    assert_eq!(assertion["verification"]["type"], "hosted");
    assert_eq!(assertion["recipient"]["type"], "email");
    assert_eq!(assertion["recipient"]["hashed"], true);
    let salt = assertion["recipient"]["salt"].as_str().unwrap();
    assert_eq!(
        assertion["recipient"]["identity"],
        app::support::badges::recipient_hash(&fixture.learner.email, salt)
    );
    assert!(
        assertion["issuedOn"]
            .as_str()
            .is_some_and(|issued| issued.ends_with('Z'))
    );

    app.get(format!("/badges/assertions/{}.json", award.uuid))
        .header("accept", "text/html")
        .await
        .assert_ok()
        .assert_header("content-type", "application/ld+json; charset=utf-8")
        .assert_json_path("id", assertion_id.clone());

    let class = app.get(format!("/badges/{}", badge.uuid)).await;
    class
        .assert_ok()
        .assert_header("content-type", "application/ld+json; charset=utf-8");
    let class = class.json();
    assert_eq!(class["type"], "BadgeClass");
    assert_eq!(class["name"], "Finisher");
    assert_eq!(class["criteria"]["narrative"], "Complete every lesson.");
    assert_eq!(class["image"], format!("{base}/badges/{}/image", badge.uuid));
    let issuer_url = class["issuer"].as_str().unwrap().to_owned();
    assert_eq!(
        issuer_url,
        format!("{base}/badges/issuers/{}", fixture.organization.slug)
    );

    let issuer = app.get(issuer_url.trim_start_matches(&base)).await;
    issuer
        .assert_ok()
        .assert_header("content-type", "application/ld+json; charset=utf-8");
    let issuer = issuer.json();
    assert_eq!(issuer["type"], "Issuer");
    assert_eq!(issuer["name"], fixture.organization.name);
    assert!(issuer["url"].is_string() && issuer["email"].is_string());

    app.get(format!("/badges/assertions/{}/credential", award.uuid))
        .await
        .assert_ok()
        .assert_json_path("type.1", "OpenBadgeCredential")
        .assert_json_path("credentialSubject.achievement.name", "Finisher");

    app.get(format!("/badges/assertions/{}/image", award.uuid))
        .await
        .assert_ok()
        .assert_header("content-type", "image/svg+xml")
        .assert_header_contains("content-disposition", "attachment")
        .assert_see("openbadges:assertion")
        .assert_see(&assertion_id);

    app.get(format!("/badges/assertions/{}", award.uuid))
        .header("accept", "text/html")
        .await
        .assert_inertia()
        .component("badges/Assertion")
        .equals("assertion.state", "valid")
        .equals("assertion.recipient", "Lena L.");

    app.get("/badges/assertions/00000000-0000-0000-0000-000000000000")
        .await
        .assert_not_found();
    Ok(())
}

#[laravel::test]
async fn uploaded_png_artwork_is_baked_and_scripted_svgs_are_rejected(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let _disk = storage::fake(&app::support::storage::private())?;
    let criteria_text = json!([{ "type": "course_completion", "course_id": fixture.course.id }]).to_string();
    let url = format!("/dashboard/badges?organization={}", fixture.organization.id);
    let fields = [
        ("name", "Painted"),
        ("description", "Has art."),
        ("criteria", criteria_text.as_str()),
        ("aggregation", "all"),
        ("status", "active"),
    ];

    app.post(&url)
        .acting_as(&fixture.owner)
        .form(fields)
        .attach(
            "image",
            Attachment::from_data(
                b"<svg xmlns=\"http://www.w3.org/2000/svg\"><script>alert(1)</script></svg>".to_vec(),
                "x.svg",
            ),
        )
        .await
        .assert_invalid(&["image"]);

    app.post(&url)
        .acting_as(&fixture.owner)
        .form(fields)
        .attach("image", Attachment::fake_image("badge.png", 32, 32))
        .await
        .assert_redirect();
    let badge = BadgeClass::query()
        .filter(BadgeClass::name.eq("Painted"))
        .first_or_fail()
        .await?;
    assert_eq!(badge.image_type.as_deref(), Some("image/png"));

    complete_course(&fixture).await?;
    let award = live_awards(&badge).await?.remove(0);
    let (baked, kind) = badges::baked_image(&award, &badge).await?;
    assert_eq!(kind, "image/png");
    let text = app::support::badges::unbake_png(&baked).expect("openbadges iTXt chunk");
    let embedded: Value = serde_json::from_str(&text)?;
    assert_eq!(embedded["id"], app::support::badges::assertion_url(&award));

    app.get(format!("/badges/assertions/{}/image", award.uuid))
        .await
        .assert_ok()
        .assert_header("content-type", "image/png");
    app.get(format!("/badges/{}/image", badge.uuid))
        .await
        .assert_ok()
        .assert_header("content-type", "image/png");

    Ok(())
}

#[laravel::test]
async fn learners_see_their_badges_on_the_dashboard_and_badge_page(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    create_badge(
        &app,
        &fixture,
        "Finisher",
        json!([{ "type": "course_completion", "course_id": fixture.course.id }]),
        &[],
    )
    .await;
    complete_course(&fixture).await?;

    app.get("/dashboard")
        .acting_as(&fixture.learner)
        .await
        .assert_inertia()
        .component("Dashboard")
        .has("learning")
        .equals("badges.0.badge_name", "Finisher")
        .equals("badge_count", 1);
    app.get("/dashboard/my-badges")
        .acting_as(&fixture.learner)
        .await
        .assert_inertia()
        .component("badges/MyBadges")
        .equals("awards.0.badge_name", "Finisher");

    let award = BadgeAward::query().first_or_fail().await?;
    app.get(format!("/dashboard/my-badges/{}", award.uuid))
        .acting_as(&fixture.owner)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn badge_management_is_isolated_between_organizations(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let other = Organization::factory().create().await?;
    let foreign_course = Course::factory().published().create().await?;
    let mut foreign_course = foreign_course;
    update!(foreign_course {
        organization_id: other.id
    })
    .await?;
    let badge = create_badge(
        &app,
        &fixture,
        "Finisher",
        json!([{ "type": "course_completion", "course_id": fixture.course.id }]),
        &[],
    )
    .await;

    app.post(format!("/dashboard/badges?organization={}", fixture.organization.id))
        .acting_as(&fixture.owner)
        .form([
            ("name", "Sneaky"),
            ("description", "Points elsewhere."),
            (
                "criteria",
                &json!([{ "type": "course_completion", "course_id": foreign_course.id }]).to_string(),
            ),
            ("aggregation", "all"),
            ("status", "active"),
        ])
        .await
        .assert_invalid(&["criteria"]);
    app.get(format!("/dashboard/badges?organization={}", other.id))
        .acting_as(&fixture.owner)
        .await
        .assert_not_found();

    let outsider = User::factory().create().await?;
    create!(OrganizationMembership {
        organization_id: other.id,
        user_id: outsider.id,
        role: OrganizationRole::Owner
    })
    .await?;
    app.get(format!("/dashboard/badges/{}", badge.id))
        .acting_as(&outsider)
        .await
        .assert_not_found();
    app.get(format!("/dashboard/badges/{}", badge.id))
        .acting_as(&fixture.learner)
        .await
        .assert_not_found();
    app.get("/dashboard/badges?site=1")
        .acting_as(&fixture.owner)
        .await
        .assert_not_found();

    let admin = User::factory().admin().create().await?;
    app.get("/dashboard/badges?site=1")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("badges/Index")
        .equals("site", true);

    Ok(())
}

#[laravel::test]
async fn instructors_manage_badges_for_their_own_courses(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let criteria_text = json!([{ "type": "course_completion", "course_id": fixture.course.id }]).to_string();
    let url = format!("/dashboard/courses/{}/badges", fixture.course.slug);

    app.get(&url).acting_as(&fixture.learner).await.assert_forbidden();
    app.get(&url)
        .acting_as(&fixture.teacher)
        .await
        .assert_inertia()
        .component("badges/CourseBadges");
    app.post(&url)
        .acting_as(&fixture.teacher)
        .form([
            ("name", "Course star"),
            ("description", "Finished this course."),
            ("criteria", criteria_text.as_str()),
            ("aggregation", "all"),
            ("status", "active"),
        ])
        .await
        .assert_redirect();
    let badge = BadgeClass::query()
        .filter(BadgeClass::name.eq("Course star"))
        .first_or_fail()
        .await?;
    assert_eq!(badge.course_id, Some(fixture.course.id));
    assert_eq!(badge.organization_id, Some(fixture.organization.id));

    app.get(format!("/dashboard/badges/{}", badge.id))
        .acting_as(&fixture.teacher)
        .await
        .assert_inertia()
        .component("badges/Show")
        .equals("can_award", true);
    app.get(format!("/dashboard/badges?organization={}", fixture.organization.id))
        .acting_as(&fixture.teacher)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn existing_earners_are_awarded_when_a_badge_is_activated(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    complete_course(&fixture).await?;
    let badge = create_badge(
        &app,
        &fixture,
        "Late badge",
        json!([{ "type": "course_completion", "course_id": fixture.course.id }]),
        &[("status", "draft")],
    )
    .await;
    assert!(live_awards(&badge).await?.is_empty(), "drafts never award");

    let criteria_text = json!([{ "type": "course_completion", "course_id": fixture.course.id }]).to_string();
    app.put(format!("/dashboard/badges/{}", badge.id))
        .acting_as(&fixture.owner)
        .form([
            ("name", "Late badge"),
            ("description", "Shows real progress."),
            ("criteria", criteria_text.as_str()),
            ("aggregation", "all"),
            ("status", "active"),
        ])
        .await
        .assert_redirect();
    assert_eq!(live_awards(&badge).await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn the_badges_api_lists_a_members_awards(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    create_badge(
        &app,
        &fixture,
        "Finisher",
        json!([{ "type": "course_completion", "course_id": fixture.course.id }]),
        &[],
    )
    .await;
    complete_course(&fixture).await?;
    let (_, raw) = app::actions::developer::create_api_key(
        &fixture.owner,
        app::actions::developer::NewApiKey {
            organization_id: fixture.organization.id,
            name: "Badges",
            scopes: &["badges:read".to_owned()],
            expires_at: None,
            rate_limit_per_minute: 120,
        },
    )
    .await?;

    app.get(format!("/api/v1/users/{}/badges", fixture.learner.id))
        .token(&raw)
        .await
        .assert_ok()
        .assert_json_path("data.0.badge.name", "Finisher")
        .assert_json_path("data.0.state", "valid");

    let stranger = User::factory().create().await?;
    app.get(format!("/api/v1/users/{}/badges", stranger.id))
        .token(&raw)
        .await
        .assert_not_found();
    app.get("/api/v1/competency-frameworks")
        .token(&raw)
        .await
        .assert_forbidden();

    Ok(())
}
