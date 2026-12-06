//! LTI 1.3 Advantage, with Athenemy as the platform and a minimal mock tool built in-test: the
//! tool's JWKS is served through the HTTP client fake, and the tool signs its client assertions
//! and deep-linking responses with its own RSA key.

use app::models::{
    Assessment, AssessmentSubmission, Course, CourseSection, Enrollment, LtiLineItem, LtiLink, LtiTool,
    SubmissionStatus, User,
};
use app::support::jwt;
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

const TOOL_JWKS: &str = "https://tool.test/jwks";
const CLIENT_ID: &str = "mock-tool-client";

struct MockTool {
    key: jwt::GeneratedKey,
}

impl MockTool {
    fn new() -> Self {
        Self {
            key: jwt::generate("tool-key").expect("tool key"),
        }
    }

    fn jwks(&self) -> Value {
        json!({ "keys": [self.key.public_jwk] })
    }

    fn sign(&self, claims: Value) -> String {
        jwt::sign(&self.key.private_pem, "tool-key", &claims).expect("tool signs")
    }

    fn assertion(&self, audience: &str) -> String {
        let now = laravel::now().timestamp().as_second();
        self.sign(json!({
            "iss": CLIENT_ID, "sub": CLIENT_ID, "aud": audience,
            "iat": now, "exp": now + 300, "jti": laravel::str::random(12),
        }))
    }
}

struct Fixture {
    teacher: User,
    learner: User,
    course: Course,
    tool: LtiTool,
}

async fn fixture() -> laravel::Result<Fixture> {
    let teacher = User::factory().instructor().create().await?;
    let learner = User::factory().create().await?;
    let course = create!(Course::factory().published() { instructor: &teacher }).await?;
    create!(Enrollment {
        user_id: learner.id,
        course_id: course.id
    })
    .await?;
    let tool = create!(LtiTool {
        name: "Mock Tool",
        client_id: CLIENT_ID,
        issuer: "https://tool.test",
        jwks_url: TOOL_JWKS,
        login_url: "https://tool.test/login",
        launch_url: "https://tool.test/launch",
        deep_link_url: "https://tool.test/deep-link",
        deployment_id: "dep-1",
        services: json!(["ags", "nrps", "deep_linking"]),
    })
    .await?;

    Ok(Fixture {
        teacher,
        learner,
        course,
        tool,
    })
}

fn query_param(url: &str, name: &str) -> String {
    url::Url::parse(url)
        .expect("url")
        .query_pairs()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.into_owned())
        .unwrap_or_default()
}

fn hidden_field(html: &str, name: &str) -> String {
    let marker = format!("name=\"{name}\" value=\"");
    let start = html.find(&marker).expect("field present") + marker.len();
    let end = html[start..].find('"').expect("field closes") + start;
    html[start..end].replace("&#x2f;", "/").replace("&#x3d;", "=")
}

#[laravel::test]
async fn the_platform_publishes_a_jwks_and_rotates_keys(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    let first = app.get("/.well-known/jwks.json").await;
    first.assert_ok();
    let kid = first.json()["keys"][0]["kid"].as_str().unwrap().to_owned();
    assert_eq!(first.json()["keys"][0]["alg"], "RS256");

    app.post("/dashboard/admin/lti-keys")
        .acting_as(&admin)
        .await
        .assert_redirect();

    let rotated = app.get("/.well-known/jwks.json").await.json();
    let kids: Vec<&str> = rotated["keys"]
        .as_array()
        .unwrap()
        .iter()
        .map(|key| key["kid"].as_str().unwrap())
        .collect();
    assert_eq!(kids.len(), 2, "the retired key stays published for in-flight launches");
    assert!(kids.contains(&kid.as_str()));
    assert_ne!(kids[0], kid);

    let student = User::factory().create().await?;
    app.post("/dashboard/admin/lti-keys")
        .acting_as(&student)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn admins_register_tools_with_validation(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let student = User::factory().create().await?;

    app.get("/dashboard/admin/lti-tools")
        .acting_as(&student)
        .await
        .assert_forbidden();
    app.post("/dashboard/admin/lti-tools")
        .acting_as(&admin)
        .form([("name", "Bad"), ("client_id", "x"), ("issuer", "not a url")])
        .await
        .assert_invalid(&["issuer", "jwks_url", "login_url", "launch_url", "deployment_id"]);

    app.post("/dashboard/admin/lti-tools")
        .acting_as(&admin)
        .form([
            ("name", "Quiz Engine"),
            ("client_id", "quiz-engine"),
            ("issuer", "https://quiz.test"),
            ("jwks_url", "https://quiz.test/jwks"),
            ("login_url", "https://quiz.test/login"),
            ("launch_url", "https://quiz.test/launch"),
            ("deployment_id", "1"),
            ("services[]", "ags"),
            ("services[]", "nrps"),
        ])
        .await
        .assert_redirect();

    let tool = LtiTool::query()
        .filter(LtiTool::client_id.eq("quiz-engine"))
        .first()
        .await?
        .unwrap();
    assert!(tool.offers("ags") && tool.offers("nrps") && !tool.offers("deep_linking"));

    Ok(())
}

#[laravel::test]
async fn a_learner_launch_completes_oidc_with_a_signed_id_token(app: Application) -> laravel::Result<()> {
    let f = fixture().await?;
    let section = create!(CourseSection::factory() { course: &f.course }).await?;
    app.post(format!("/dashboard/courses/{}/lti", f.course.slug))
        .acting_as(&f.teacher)
        .form([
            ("lti_tool_id", f.tool.id.to_string()),
            ("title", "Virtual lab".into()),
            ("section_id", section.id.to_string()),
            ("score_maximum", "50".into()),
        ])
        .await
        .assert_redirect();
    let link = LtiLink::query()
        .filter(LtiLink::course_id.eq(f.course.id))
        .first()
        .await?
        .unwrap();
    assert_eq!(link.section_id, Some(section.id));

    let outsider = User::factory().create().await?;
    app.post(format!("/learn/{}/tools/{}/launch", f.course.slug, link.id))
        .acting_as(&outsider)
        .await
        .assert_not_found();

    let launch = app
        .post(format!("/learn/{}/tools/{}/launch", f.course.slug, link.id))
        .acting_as(&f.learner)
        .await;
    launch.assert_redirect();
    let login = launch.header("location").unwrap().to_owned();
    assert!(login.starts_with("https://tool.test/login?"));
    assert_eq!(query_param(&login, "client_id"), CLIENT_ID);
    assert_eq!(query_param(&login, "login_hint"), f.learner.id.to_string());

    let hint = query_param(&login, "lti_message_hint");
    let authorize = |nonce: &str, redirect: &str| {
        format!(
            "/lti/authorize?scope=openid&response_type=id_token&response_mode=form_post&prompt=none&client_id={CLIENT_ID}&redirect_uri={redirect}&login_hint={}&lti_message_hint={hint}&state=s1&nonce={nonce}",
            f.learner.id
        )
    };

    app.get(authorize("n1", "https://evil.test/launch"))
        .acting_as(&f.learner)
        .await
        .assert_status(400);

    let response = app
        .get(authorize("n1", "https://tool.test/launch"))
        .acting_as(&f.learner)
        .await;
    response.assert_ok();
    let html = response.text().to_string();
    assert!(
        html.contains("action=\"https://tool.test/launch\"")
            || html.contains("action=\"https:&#x2f;&#x2f;tool.test&#x2f;launch\"")
    );
    assert_eq!(hidden_field(&html, "state"), "s1");

    let platform_jwks = app.get("/.well-known/jwks.json").await.json();
    let claims = jwt::verify(&hidden_field(&html, "id_token"), &platform_jwks).expect("id_token verifies");
    assert_eq!(claims["aud"], CLIENT_ID);
    assert_eq!(claims["nonce"], "n1");
    assert_eq!(claims["sub"], f.learner.id.to_string());
    assert_eq!(
        claims["https://purl.imsglobal.org/spec/lti/claim/message_type"],
        "LtiResourceLinkRequest"
    );
    assert_eq!(
        claims["https://purl.imsglobal.org/spec/lti/claim/resource_link"]["id"],
        link.resource_link_id
    );
    assert!(
        claims["https://purl.imsglobal.org/spec/lti/claim/roles"][0]
            .as_str()
            .unwrap()
            .ends_with("#Learner")
    );
    assert!(claims["https://purl.imsglobal.org/spec/lti-ags/claim/endpoint"]["lineitem"].is_string());
    assert!(
        claims["https://purl.imsglobal.org/spec/lti-nrps/claim/namesroleservice"]["context_memberships_url"]
            .is_string()
    );

    app.get(authorize("n2", "https://tool.test/launch"))
        .acting_as(&f.learner)
        .await
        .assert_status(400);

    Ok(())
}

#[laravel::test]
async fn tools_post_scores_into_the_gradebook_and_read_the_roster(app: Application) -> laravel::Result<()> {
    let f = fixture().await?;
    let mock = MockTool::new();
    let http = client::fake().with(TOOL_JWKS, mock.jwks());

    let link = create!(LtiLink {
        lti_tool_id: f.tool.id,
        course_id: f.course.id,
        title: "Simulation",
        resource_link_id: "rl-sim",
    })
    .await?;

    app.post("/lti/token")
        .form([
            ("grant_type", "client_credentials"),
            (
                "client_assertion_type",
                "urn:ietf:params:oauth:client-assertion-type:jwt-bearer",
            ),
            ("client_assertion", &mock.assertion("https://wrong.test/token")),
            ("scope", app::actions::lti::SCOPE_SCORE),
        ])
        .await
        .assert_status(400);

    let token_url = format!("{}/lti/token", app::actions::lti::issuer());
    let token = app
        .post("/lti/token")
        .form([
            ("grant_type", "client_credentials"),
            (
                "client_assertion_type",
                "urn:ietf:params:oauth:client-assertion-type:jwt-bearer",
            ),
            ("client_assertion", &mock.assertion(&token_url)),
            (
                "scope",
                &format!(
                    "{} {} {} {}",
                    app::actions::lti::SCOPE_LINEITEM,
                    app::actions::lti::SCOPE_SCORE,
                    app::actions::lti::SCOPE_RESULT_READONLY,
                    app::actions::lti::SCOPE_NRPS
                ),
            ),
        ])
        .await;
    token.assert_ok();
    let access = token.json()["access_token"].as_str().unwrap().to_owned();
    http.assert_sent(|request| request.url() == TOOL_JWKS);

    app.get(format!("/lti/ags/{}/lineitems", f.course.id))
        .await
        .assert_unauthorized();

    let other_course = Course::factory().create().await?;
    app.get(format!("/lti/nrps/{}/memberships", other_course.id))
        .token(&access)
        .await
        .assert_not_found();

    let roster = app
        .get(format!("/lti/nrps/{}/memberships", f.course.id))
        .token(&access)
        .await;
    roster.assert_ok();
    let members = roster.json()["members"].as_array().unwrap().clone();
    assert!(
        members
            .iter()
            .any(|member| member["user_id"].as_str() == Some(f.learner.id.to_string().as_str()))
    );
    assert!(
        members
            .iter()
            .any(|member| member["roles"][0].as_str().unwrap().ends_with("#Instructor"))
    );

    let created = app
        .post(format!("/lti/ags/{}/lineitems", f.course.id))
        .token(&access)
        .json(json!({ "label": "Lab report", "scoreMaximum": 20, "resourceLinkId": link.id.to_string() }))
        .await;
    created.assert_created();
    let item_url = created.json()["id"].as_str().unwrap().to_owned();
    let item = LtiLineItem::query()
        .filter(LtiLineItem::course_id.eq(f.course.id))
        .first()
        .await?
        .unwrap();
    assert!(item_url.ends_with(&format!("/lineitems/{}", item.id)));

    app.post(format!("/lti/ags/{}/lineitems/{}/scores", f.course.id, item.id))
        .token(&access)
        .json(json!({
            "userId": f.learner.id.to_string(),
            "scoreGiven": 15,
            "scoreMaximum": 20,
            "activityProgress": "Completed",
            "gradingProgress": "FullyGraded",
            "timestamp": "2026-12-06T10:00:00Z",
            "comment": "Nice work",
        }))
        .await
        .assert_no_content();

    let submission = AssessmentSubmission::query()
        .filter(AssessmentSubmission::assessment_id.eq(item.assessment_id))
        .filter(AssessmentSubmission::user_id.eq(f.learner.id))
        .first()
        .await?
        .expect("score lands in the gradebook");
    assert_eq!(submission.score, 75);
    assert_eq!(submission.status, SubmissionStatus::Graded);
    assert_eq!(
        Assessment::find_or_fail(item.assessment_id).await?.course_id,
        f.course.id
    );

    let results = app
        .get(format!("/lti/ags/{}/lineitems/{}/results", f.course.id, item.id))
        .token(&access)
        .await;
    results.assert_ok();
    assert_eq!(results.json()[0]["resultScore"], 15.0);

    app.get(format!("/dashboard/courses/{}/gradebook", f.course.slug))
        .acting_as(&f.teacher)
        .await
        .assert_inertia()
        .has("columns.0")
        .equals("columns.0.title", "Lab report");

    Ok(())
}

#[laravel::test]
async fn deep_linking_creates_activities_from_the_tools_signed_response(app: Application) -> laravel::Result<()> {
    let f = fixture().await?;
    let mock = MockTool::new();
    let _http = client::fake().with(TOOL_JWKS, mock.jwks());

    let started = app
        .post(format!("/dashboard/courses/{}/lti/deep-links", f.course.slug))
        .acting_as(&f.teacher)
        .form([("lti_tool_id", f.tool.id.to_string())])
        .await;
    started.assert_redirect();
    let login = started.header("location").unwrap().to_owned();
    assert_eq!(query_param(&login, "target_link_uri"), "https://tool.test/deep-link");
    let hint = query_param(&login, "lti_message_hint");

    let form = app
        .get(format!(
            "/lti/authorize?scope=openid&response_type=id_token&response_mode=form_post&client_id={CLIENT_ID}&redirect_uri=https://tool.test/deep-link&login_hint={}&lti_message_hint={hint}&nonce=dl-nonce",
            f.teacher.id
        ))
        .acting_as(&f.teacher)
        .await;
    form.assert_ok();
    let platform_jwks = app.get("/.well-known/jwks.json").await.json();
    let request = jwt::verify(&hidden_field(&form.text(), "id_token"), &platform_jwks).unwrap();
    let settings = &request["https://purl.imsglobal.org/spec/lti-dl/claim/deep_linking_settings"];
    let return_url = settings["deep_link_return_url"].as_str().unwrap().to_owned();
    assert_eq!(
        request["https://purl.imsglobal.org/spec/lti/claim/message_type"],
        "LtiDeepLinkingRequest"
    );

    let now = laravel::now().timestamp().as_second();
    let response_jwt = mock.sign(json!({
        "iss": CLIENT_ID,
        "aud": app::actions::lti::issuer(),
        "iat": now,
        "exp": now + 300,
        "nonce": "dl-nonce",
        "https://purl.imsglobal.org/spec/lti/claim/message_type": "LtiDeepLinkingResponse",
        "https://purl.imsglobal.org/spec/lti/claim/version": "1.3.0",
        "https://purl.imsglobal.org/spec/lti/claim/deployment_id": "dep-1",
        "https://purl.imsglobal.org/spec/lti-dl/claim/content_items": [
            { "type": "ltiResourceLink", "title": "Chapter 1 quiz", "url": "https://tool.test/launch/quiz-1",
              "lineItem": { "scoreMaximum": 10, "label": "Chapter 1 quiz" } },
            { "type": "html", "html": "<p>ignored</p>" }
        ],
    }));
    let path = return_url.trim_start_matches(&app::actions::lti::issuer()).to_owned();

    app.post(&path)
        .acting_as(&f.teacher)
        .form([("JWT", mock.sign(json!({ "iss": "someone-else" })))])
        .await
        .assert_status(400);

    app.post(&path)
        .acting_as(&f.teacher)
        .form([("JWT", response_jwt)])
        .await
        .assert_redirect_to(format!("/dashboard/courses/{}/lti", f.course.slug));

    let link = LtiLink::query()
        .filter(LtiLink::course_id.eq(f.course.id))
        .first()
        .await?
        .unwrap();
    assert_eq!(link.title, "Chapter 1 quiz");
    assert_eq!(link.url.as_deref(), Some("https://tool.test/launch/quiz-1"));
    assert!(
        LtiLineItem::query()
            .filter(LtiLineItem::lti_link_id.eq(link.id))
            .exists()
            .await?
    );

    Ok(())
}
