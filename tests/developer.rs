use app::actions::developer::{NewApiKey, create_api_key};
use app::models::{
    ApiKey, Course, Enrollment, EnrollmentStatus, Organization, OrganizationMembership, OrganizationRole, User,
};
use laravel::model::{create, update};
use laravel::testing::prelude::*;

struct Fixture {
    organization: Organization,
    admin: User,
}

async fn organization() -> laravel::Result<Fixture> {
    let organization = Organization::factory().create().await?;
    let admin = User::factory().create().await?;
    create!(OrganizationMembership {
        organization_id: organization.id,
        user_id: admin.id,
        role: OrganizationRole::Owner,
    })
    .await?;

    Ok(Fixture { organization, admin })
}

async fn key(fixture: &Fixture, scopes: &[&str]) -> laravel::Result<(ApiKey, String)> {
    let scopes: Vec<String> = scopes.iter().map(|scope| (*scope).to_owned()).collect();
    create_api_key(
        &fixture.admin,
        NewApiKey {
            organization_id: fixture.organization.id,
            name: "Test key",
            scopes: &scopes,
            expires_at: None,
            rate_limit_per_minute: 120,
        },
    )
    .await
}

async fn course_in(organization: &Organization) -> laravel::Result<Course> {
    let course = Course::factory().published().create().await?;
    let mut course = course;
    update!(course {
        organization_id: organization.id
    })
    .await?;
    Ok(course)
}

#[laravel::test]
async fn requests_without_a_key_get_the_error_envelope(app: Application) {
    app.get("/api/v1/me")
        .await
        .assert_status(401)
        .assert_header_present("x-request-id")
        .assert_json_path("error.code", "authentication_required")
        .assert_json_path_where("error.request_id", |id: String| !id.is_empty());
}

#[laravel::test]
async fn invalid_revoked_and_expired_keys_are_rejected(app: Application) -> laravel::Result<()> {
    let fixture = organization().await?;

    app.get("/api/v1/me")
        .token("ath_live_not-a-real-key")
        .await
        .assert_status(401)
        .assert_json_path("error.message", "The API key is invalid.");

    let (mut revoked, raw) = key(&fixture, &["courses:read"]).await?;
    update!(revoked {
        revoked_at: laravel::now()
    })
    .await?;
    app.get("/api/v1/me")
        .token(&raw)
        .await
        .assert_status(401)
        .assert_json_path("error.message", "The API key has been revoked.");

    let (mut expired, raw) = key(&fixture, &["courses:read"]).await?;
    update!(expired {
        expires_at: (laravel::now() - 1.hours()).timestamp()
    })
    .await?;
    app.get("/api/v1/me")
        .token(&raw)
        .await
        .assert_status(401)
        .assert_json_path("error.message", "The API key has expired.");

    Ok(())
}

#[laravel::test]
async fn a_valid_key_identifies_its_organization_and_records_use(app: Application) -> laravel::Result<()> {
    let fixture = organization().await?;
    let (api_key, raw) = key(&fixture, &["courses:read"]).await?;
    assert!(api_key.key_prefix.starts_with("ath_live_"));
    assert_ne!(api_key.key_hash, raw);

    app.get("/api/v1/me")
        .token(&raw)
        .await
        .assert_ok()
        .assert_header_present("x-ratelimit-remaining")
        .assert_json_path("data.organization.id", fixture.organization.id)
        .assert_json_path("data.api_key.scopes.0", "courses:read");

    assert!(ApiKey::find_or_fail(api_key.id).await?.last_used_at.is_some());

    Ok(())
}

#[laravel::test]
async fn missing_scopes_are_denied(app: Application) -> laravel::Result<()> {
    let fixture = organization().await?;
    let (_, raw) = key(&fixture, &["courses:read"]).await?;

    app.get("/api/v1/enrollments")
        .token(&raw)
        .await
        .assert_status(403)
        .assert_json_path("error.code", "permission_denied");

    Ok(())
}

#[laravel::test]
async fn courses_are_cursor_paginated_within_the_organization(app: Application) -> laravel::Result<()> {
    let fixture = organization().await?;
    let other = organization().await?;
    let (_, raw) = key(&fixture, &["courses:read"]).await?;

    let mut ids = Vec::new();
    for _ in 0..3 {
        ids.push(course_in(&fixture.organization).await?.id);
    }
    let foreign = course_in(&other.organization).await?;

    let first = app.get("/api/v1/courses?limit=2").token(&raw).await;
    first
        .assert_ok()
        .assert_json_count_at("data", 2)
        .assert_json_path("page_info.has_more", true)
        .assert_json_path("data.0.id", ids[2]);
    let cursor = first.json()["page_info"]["next_cursor"].as_str().unwrap().to_owned();

    app.get(format!("/api/v1/courses?limit=2&cursor={cursor}"))
        .token(&raw)
        .await
        .assert_ok()
        .assert_json_count_at("data", 1)
        .assert_json_path("data.0.id", ids[0])
        .assert_json_path("page_info.has_more", false);

    app.get(format!("/api/v1/courses/{}", foreign.id))
        .token(&raw)
        .await
        .assert_status(404)
        .assert_json_path("error.code", "not_found");

    Ok(())
}

#[laravel::test]
async fn members_can_be_enrolled_and_unenrolled_through_the_api(app: Application) -> laravel::Result<()> {
    let fixture = organization().await?;
    let (_, raw) = key(&fixture, &["enrollments:read", "enrollments:write"]).await?;
    let course = course_in(&fixture.organization).await?;
    let learner = User::factory().create().await?;
    create!(OrganizationMembership {
        organization_id: fixture.organization.id,
        user_id: learner.id,
    })
    .await?;

    let created = app
        .post("/api/v1/enrollments")
        .token(&raw)
        .json(json!({ "course_id": course.id, "email": learner.email }))
        .await;
    created
        .assert_created()
        .assert_json_path("data.user.id", learner.id)
        .assert_json_path("data.status", "active")
        .assert_json_path("data.method", "api");
    let enrollment_id = created.json()["data"]["id"].as_i64().unwrap();

    app.assert_database_has(
        "learning_events",
        json!({ "type": "enrollment.created", "user_id": learner.id }),
    )
    .await;

    app.post("/api/v1/enrollments")
        .token(&raw)
        .json(json!({ "course_id": course.id, "user_id": learner.id }))
        .await
        .assert_ok();

    app.get(format!("/api/v1/enrollments?course_id={}", course.id))
        .token(&raw)
        .await
        .assert_ok()
        .assert_json_count_at("data", 1);

    app.delete(format!("/api/v1/enrollments/{enrollment_id}"))
        .token(&raw)
        .await
        .assert_ok();
    assert_eq!(
        Enrollment::find_or_fail(enrollment_id).await?.status,
        EnrollmentStatus::Cancelled
    );

    Ok(())
}

#[laravel::test]
async fn enrolment_requires_an_organization_member(app: Application) -> laravel::Result<()> {
    let fixture = organization().await?;
    let (_, raw) = key(&fixture, &["enrollments:write"]).await?;
    let course = course_in(&fixture.organization).await?;
    let stranger = User::factory().create().await?;

    app.post("/api/v1/enrollments")
        .token(&raw)
        .json(json!({ "course_id": course.id, "user_id": stranger.id }))
        .await
        .assert_status(404);

    app.post("/api/v1/enrollments")
        .token(&raw)
        .json(json!({ "user_id": stranger.id }))
        .await
        .assert_status(422)
        .assert_json_path("error.code", "invalid_request")
        .assert_json_path_where("error.fields.course_id", |errors: Vec<String>| !errors.is_empty());

    Ok(())
}

#[laravel::test]
async fn keys_are_rate_limited(app: Application) -> laravel::Result<()> {
    let fixture = organization().await?;
    let (mut api_key, raw) = key(&fixture, &["courses:read"]).await?;
    update!(api_key {
        rate_limit_per_minute: 2
    })
    .await?;

    app.get("/api/v1/me").token(&raw).await.assert_ok();
    app.get("/api/v1/me").token(&raw).await.assert_ok();
    app.get("/api/v1/me")
        .token(&raw)
        .await
        .assert_status(429)
        .assert_header_present("retry-after")
        .assert_json_path("error.code", "rate_limited");

    Ok(())
}

#[laravel::test]
async fn the_openapi_document_is_public(app: Application) {
    app.get("/api/v1/openapi.json")
        .await
        .assert_ok()
        .assert_json_path("openapi", "3.1.0")
        .assert_json_path_where("paths", |paths: serde_json::Value| paths.get("/enrollments").is_some());
}

#[test]
fn webhook_signatures_match_the_published_test_vector() {
    use app::support::developer::signing;

    let body = r#"{"id":"evt_1","type":"enrollment.created"}"#;
    let expected = "c87cad216793bcd2980c4376244c159970831d9a87e087ec4c78f8c54cbe9c1f";

    assert_eq!(signing::sign("whsec_test", 1_765_065_600, body), expected);
    assert_eq!(
        signing::signature_header("whsec_test", 1_765_065_600, body),
        format!("t=1765065600,v1={expected}")
    );
    assert!(signing::verify(
        "whsec_test",
        &format!("t=1765065600,v1={expected}"),
        body,
        1_765_065_700,
        300
    ));
    assert!(!signing::verify(
        "whsec_test",
        &format!("t=1765065600,v1={expected}"),
        body,
        1_765_066_000,
        300
    ));
}

#[test]
fn webhook_urls_must_be_public_https() {
    use app::support::developer::webhook_url::validate;

    assert!(validate("https://hooks.example.com/athenemy").is_ok());
    for url in [
        "http://hooks.example.com",
        "https://user:pass@hooks.example.com",
        "https://localhost/x",
        "https://192.168.1.10/x",
        "https://169.254.169.254/latest",
        "https://[::1]/x",
        "https://[::ffff:10.0.0.1]/x",
        "https://hooks.example.com:8443/x",
        "https://printer.local/x",
    ] {
        assert!(validate(url).is_err(), "{url} should be rejected");
    }
}
