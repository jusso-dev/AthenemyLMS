use laravel::http::client;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::actions::assessments;
use crate::actions::events::{self, NewEvent};
use crate::models::{
    Assessment, AssessmentSubmission, AssessmentType, Course, CoursePolicy, Enrollment, LtiAccessToken, LtiLaunch,
    LtiLineItem, LtiLink, LtiPlatformKey, LtiScore, LtiTool, SubmissionStatus, User,
};
use crate::support::jwt;

pub const LTI_VERSION: &str = "1.3.0";
pub const RESOURCE_LINK: &str = "LtiResourceLinkRequest";
pub const DEEP_LINKING: &str = "LtiDeepLinkingRequest";

pub const SCOPE_LINEITEM: &str = "https://purl.imsglobal.org/spec/lti-ags/scope/lineitem";
pub const SCOPE_LINEITEM_READONLY: &str = "https://purl.imsglobal.org/spec/lti-ags/scope/lineitem.readonly";
pub const SCOPE_RESULT_READONLY: &str = "https://purl.imsglobal.org/spec/lti-ags/scope/result.readonly";
pub const SCOPE_SCORE: &str = "https://purl.imsglobal.org/spec/lti-ags/scope/score";
pub const SCOPE_NRPS: &str = "https://purl.imsglobal.org/spec/lti-nrps/scope/contextmembership.readonly";

/// Services a tool may be granted; the launch only advertises the ones its registration enables.
pub const SERVICES: &[(&str, &str)] = &[
    ("ags", "Assignment and Grade Services (grades back to the gradebook)"),
    ("nrps", "Names and Role Provisioning (course roster)"),
    ("deep_linking", "Deep linking (pick content from the tool)"),
];

const ROLE_LEARNER: &str = "http://purl.imsglobal.org/vocab/lis/v2/membership#Learner";
const ROLE_INSTRUCTOR: &str = "http://purl.imsglobal.org/vocab/lis/v2/membership#Instructor";
const ROLE_ADMIN: &str = "http://purl.imsglobal.org/vocab/lis/v2/institution/person#Administrator";

pub fn issuer() -> String {
    laravel::config().app.url.trim_end_matches('/').to_owned()
}

fn url(path: &str) -> String {
    format!("{}{path}", issuer())
}

/// The platform's active signing key, generating the first one on demand.
pub async fn active_key() -> laravel::Result<LtiPlatformKey> {
    if let Some(key) = LtiPlatformKey::query()
        .filter(LtiPlatformKey::active.eq(true))
        .order_by(LtiPlatformKey::id.desc())
        .first()
        .await?
    {
        return Ok(key);
    }

    rotate().await
}

/// Generates a new signing key and retires the old ones. Retired keys stay in the JWKS for a
/// day so tools that cached them can still verify launches in flight.
pub async fn rotate() -> laravel::Result<LtiPlatformKey> {
    let kid = laravel::str::random(16).to_lowercase();
    let generated = {
        let kid = kid.clone();
        laravel::task::spawn_blocking(move || jwt::generate(&kid)).await?
    }
    .map_err(|error| laravel::Error::msg(format!("couldn't generate an LTI key: {error}")))?;

    let now = laravel::now().timestamp();
    update!(LtiPlatformKey::query().filter(LtiPlatformKey::active.eq(true)) {
        active: false,
        retired_at: Some(now),
    })
    .await?;

    create!(LtiPlatformKey {
        kid,
        private_key: generated.private_pem,
        public_jwk: generated.public_jwk,
        active: true,
    })
    .await
}

pub async fn jwks() -> laravel::Result<Value> {
    active_key().await?;
    let since: Timestamp = (laravel::now() - 1.days()).timestamp();
    let keys = LtiPlatformKey::query()
        .filter(LtiPlatformKey::active.eq(true) | LtiPlatformKey::retired_at.gt(since))
        .order_by(LtiPlatformKey::id.desc())
        .get()
        .await?;

    Ok(json!({ "keys": keys.iter().map(|key| key.public_jwk.clone()).collect::<Vec<_>>() }))
}

async fn sign(claims: &Value) -> laravel::Result<String> {
    let key = active_key().await?;
    jwt::sign(key.private_key.as_str(), &key.kid, claims).map_err(laravel::Error::msg)
}

/// Starts OIDC third-party login: records a one-time launch and returns the tool's login URL.
pub async fn begin_launch(
    tool: &LtiTool,
    link: Option<&LtiLink>,
    user: &User,
    course: &Course,
    message_type: &str,
) -> laravel::Result<String> {
    let hint = laravel::str::random(40);
    create!(LtiLaunch {
        lti_tool_id: tool.id,
        lti_link_id: link.map(|link| link.id),
        user_id: user.id,
        course_id: course.id,
        message_type,
        message_hint: &hint,
        expires_at: (laravel::now() + 10.minutes()).timestamp(),
    })
    .await?;

    let target = match (message_type, &tool.deep_link_url) {
        (DEEP_LINKING, Some(url)) => url.clone(),
        _ => link
            .and_then(|link| link.url.clone())
            .unwrap_or_else(|| tool.launch_url.clone()),
    };
    let mut login = url::Url::parse(&tool.login_url).map_err(|_| laravel::abort(422))?;
    login
        .query_pairs_mut()
        .append_pair("iss", &issuer())
        .append_pair("login_hint", &user.id.to_string())
        .append_pair("target_link_uri", &target)
        .append_pair("lti_message_hint", &hint)
        .append_pair("client_id", &tool.client_id)
        .append_pair("lti_deployment_id", &tool.deployment_id);

    Ok(login.to_string())
}

/// The auto-submitting form a tool receives after OIDC: where to POST and the signed id_token.
pub struct LaunchForm {
    pub action: String,
    pub id_token: String,
    pub state: Option<String>,
}

pub struct AuthRequest<'a> {
    pub client_id: &'a str,
    pub login_hint: &'a str,
    pub lti_message_hint: &'a str,
    pub nonce: &'a str,
    pub redirect_uri: &'a str,
    pub state: Option<&'a str>,
    pub response_type: &'a str,
    pub scope: &'a str,
    pub response_mode: &'a str,
    pub prompt: Option<&'a str>,
}

/// Completes the OIDC authentication request for the signed-in user and builds the id_token.
pub async fn authorize(user: &User, request: AuthRequest<'_>) -> Result<LaunchForm, String> {
    if request.response_type != "id_token" || request.scope != "openid" || request.response_mode != "form_post" {
        return Err("unsupported_response_type".into());
    }
    if request.prompt.is_some_and(|prompt| prompt != "none") {
        return Err("invalid_request".into());
    }
    if request.nonce.is_empty() {
        return Err("invalid_request".into());
    }

    let launch = LtiLaunch::query()
        .filter(LtiLaunch::message_hint.eq(request.lti_message_hint))
        .first()
        .await
        .map_err(|error| error.to_string())?
        .ok_or("invalid_request")?;
    if launch.user_id != user.id || request.login_hint != user.id.to_string() {
        return Err("login_required".into());
    }
    if launch.consumed_at.is_some() || launch.expires_at < laravel::now().timestamp() {
        return Err("invalid_request".into());
    }

    let tool = LtiTool::find(launch.lti_tool_id)
        .await
        .map_err(|error| error.to_string())?
        .ok_or("unauthorized_client")?;
    if tool.client_id != request.client_id {
        return Err("unauthorized_client".into());
    }
    if !redirect_allowed(&tool, request.redirect_uri) {
        return Err("invalid_request_object".into());
    }

    let mut claimed = launch.clone();
    let claimed_rows =
        update!(LtiLaunch::query().filter(LtiLaunch::id.eq(launch.id) & LtiLaunch::consumed_at.is_null()) {
            consumed_at: Some(laravel::now().timestamp()),
            nonce: Some(request.nonce),
        })
        .await
        .map_err(|error| error.to_string())?;
    if claimed_rows == 0 {
        return Err("invalid_request".into());
    }
    claimed.nonce = Some(request.nonce.to_owned());

    let claims = id_token_claims(&tool, &claimed, user, request.nonce)
        .await
        .map_err(|error| error.to_string())?;
    let id_token = sign(&claims).await.map_err(|error| error.to_string())?;

    Ok(LaunchForm {
        action: request.redirect_uri.to_owned(),
        id_token,
        state: request.state.map(str::to_owned),
    })
}

/// The redirect URI must be one of the tool's registered endpoints (same origin and path).
fn redirect_allowed(tool: &LtiTool, redirect_uri: &str) -> bool {
    let Ok(requested) = url::Url::parse(redirect_uri) else {
        return false;
    };
    let strip = |url: &str| {
        url::Url::parse(url)
            .ok()
            .map(|url| format!("{}{}", url.origin().ascii_serialization(), url.path()))
    };
    let requested = format!("{}{}", requested.origin().ascii_serialization(), requested.path());

    [Some(tool.launch_url.as_str()), tool.deep_link_url.as_deref()]
        .into_iter()
        .flatten()
        .filter_map(strip)
        .any(|registered| registered == requested)
}

async fn id_token_claims(tool: &LtiTool, launch: &LtiLaunch, user: &User, nonce: &str) -> laravel::Result<Value> {
    let course = Course::find_or_fail(launch.course_id).await?;
    let now = laravel::now().timestamp().as_second();
    let roles = roles_for(user, &course).await?;

    let mut claims = json!({
        "iss": issuer(),
        "aud": tool.client_id,
        "azp": tool.client_id,
        "sub": user.id.to_string(),
        "exp": now + 300,
        "iat": now,
        "nonce": nonce,
        "name": user.name,
        "email": user.email,
        "locale": user.locale.clone().unwrap_or_else(|| "en".into()),
        "https://purl.imsglobal.org/spec/lti/claim/version": LTI_VERSION,
        "https://purl.imsglobal.org/spec/lti/claim/message_type": launch.message_type,
        "https://purl.imsglobal.org/spec/lti/claim/deployment_id": tool.deployment_id,
        "https://purl.imsglobal.org/spec/lti/claim/roles": roles,
        "https://purl.imsglobal.org/spec/lti/claim/context": {
            "id": course.id.to_string(),
            "label": course.short_name.clone().unwrap_or_else(|| course.slug.clone()),
            "title": course.title,
            "type": ["http://purl.imsglobal.org/vocab/lis/v2/course#CourseOffering"],
        },
        "https://purl.imsglobal.org/spec/lti/claim/tool_platform": {
            "guid": issuer(),
            "name": laravel::config().app.name,
            "product_family_code": "athenemy",
        },
        "https://purl.imsglobal.org/spec/lti/claim/launch_presentation": {
            "document_target": "window",
            "return_url": url(&format!("/learn/{}", course.slug)),
        },
    });
    let object = claims.as_object_mut().expect("claims are an object");

    match launch.message_type.as_str() {
        DEEP_LINKING => {
            object.insert(
                "https://purl.imsglobal.org/spec/lti/claim/target_link_uri".into(),
                json!(tool.deep_link_url.clone().unwrap_or_else(|| tool.launch_url.clone())),
            );
            object.insert(
                "https://purl.imsglobal.org/spec/lti-dl/claim/deep_linking_settings".into(),
                json!({
                    "deep_link_return_url": url(&format!("/lti/deep-linking/{}", launch.message_hint)),
                    "accept_types": ["ltiResourceLink"],
                    "accept_presentation_document_targets": ["window", "iframe"],
                    "accept_multiple": true,
                    "auto_create": true,
                    "data": launch.message_hint,
                }),
            );
        }
        _ => {
            let link = match launch.lti_link_id {
                Some(id) => LtiLink::find(id).await?,
                None => None,
            };
            if let Some(link) = &link {
                object.insert(
                    "https://purl.imsglobal.org/spec/lti/claim/resource_link".into(),
                    json!({ "id": link.resource_link_id, "title": link.title, "description": link.description }),
                );
                object.insert(
                    "https://purl.imsglobal.org/spec/lti/claim/custom".into(),
                    link.custom.clone(),
                );
            }
            object.insert(
                "https://purl.imsglobal.org/spec/lti/claim/target_link_uri".into(),
                json!(
                    link.as_ref()
                        .and_then(|link| link.url.clone())
                        .unwrap_or_else(|| tool.launch_url.clone())
                ),
            );
        }
    }

    if tool.offers("ags") {
        let mut endpoint = json!({
            "scope": [SCOPE_LINEITEM, SCOPE_LINEITEM_READONLY, SCOPE_RESULT_READONLY, SCOPE_SCORE],
            "lineitems": url(&format!("/lti/ags/{}/lineitems", course.id)),
        });
        if let Some(link_id) = launch.lti_link_id
            && let Some(item) = LtiLineItem::query()
                .filter(LtiLineItem::lti_link_id.eq(link_id) & LtiLineItem::lti_tool_id.eq(tool.id))
                .first()
                .await?
        {
            endpoint["lineitem"] = json!(url(&format!("/lti/ags/{}/lineitems/{}", course.id, item.id)));
        }
        object.insert(
            "https://purl.imsglobal.org/spec/lti-ags/claim/endpoint".into(),
            endpoint,
        );
    }
    if tool.offers("nrps") {
        object.insert(
            "https://purl.imsglobal.org/spec/lti-nrps/claim/namesroleservice".into(),
            json!({
                "context_memberships_url": url(&format!("/lti/nrps/{}/memberships", course.id)),
                "service_versions": ["2.0"],
            }),
        );
    }

    Ok(claims)
}

async fn roles_for(user: &User, course: &Course) -> laravel::Result<Vec<&'static str>> {
    let mut roles = Vec::new();
    if user.can(CoursePolicy::manage, course).await? {
        roles.push(ROLE_INSTRUCTOR);
    } else {
        roles.push(ROLE_LEARNER);
    }
    if user.is_admin() {
        roles.push(ROLE_ADMIN);
    }
    Ok(roles)
}

/// Validates a deep-linking response JWT from the tool and creates the returned resource links.
pub async fn complete_deep_linking(hint: &str, jwt_token: &str, actor: &User) -> laravel::Result<Vec<LtiLink>> {
    let launch = LtiLaunch::query()
        .filter(LtiLaunch::message_hint.eq(hint) & LtiLaunch::message_type.eq(DEEP_LINKING))
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    laravel::abort_unless(launch.user_id == actor.id, 404)?;
    let tool = LtiTool::find_or_fail(launch.lti_tool_id).await?;
    let course = Course::find_or_fail(launch.course_id).await?;
    laravel::abort_unless(actor.can(CoursePolicy::manage, &course).await?, 404)?;

    let claims = verify_tool_jwt(&tool, jwt_token, &issuer()).await?;
    if claims["https://purl.imsglobal.org/spec/lti/claim/message_type"] != "LtiDeepLinkingResponse"
        || claims["nonce"].as_str() != launch.nonce.as_deref()
    {
        laravel::abort!(400, "The deep linking response doesn't match this request.");
    }

    let items = claims["https://purl.imsglobal.org/spec/lti-dl/claim/content_items"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let mut links = Vec::new();
    for item in items.iter().filter(|item| item["type"] == "ltiResourceLink").take(20) {
        let title = item["title"].as_str().unwrap_or("External activity").trim();
        let link = create_link(
            &tool,
            &course,
            actor,
            NewLink {
                title,
                description: item["text"].as_str(),
                url: item["url"]
                    .as_str()
                    .filter(|url| url.starts_with("https://") || url.starts_with("http://")),
                custom: item.get("custom").cloned().filter(Value::is_object),
                section_id: None,
            },
        )
        .await?;
        if let Some(maximum) = item["lineItem"]["scoreMaximum"].as_f64() {
            line_item(
                &tool,
                &course,
                Some(&link),
                item["lineItem"]["label"].as_str().unwrap_or(&link.title),
                maximum,
                item["lineItem"]["resourceId"].as_str(),
                item["lineItem"]["tag"].as_str(),
            )
            .await?;
        }
        links.push(link);
    }

    Ok(links)
}

pub struct NewLink<'a> {
    pub title: &'a str,
    pub description: Option<&'a str>,
    pub url: Option<&'a str>,
    pub custom: Option<Value>,
    pub section_id: Option<i64>,
}

pub async fn create_link(tool: &LtiTool, course: &Course, actor: &User, link: NewLink<'_>) -> laravel::Result<LtiLink> {
    let position = LtiLink::query()
        .filter(LtiLink::course_id.eq(course.id))
        .count()
        .await? as i32;

    create!(LtiLink {
        lti_tool_id: tool.id,
        course_id: course.id,
        section_id: link.section_id,
        position,
        title: link.title.chars().take(255).collect::<String>(),
        description: link.description,
        url: link.url,
        custom: link.custom.unwrap_or_else(|| json!({})),
        resource_link_id: format!("rl-{}", laravel::str::random(24).to_lowercase()),
        created_by_id: actor.id,
    })
    .await
}

/// A line item is backed by an assessment so tool grades land in the regular gradebook.
pub async fn line_item(
    tool: &LtiTool,
    course: &Course,
    link: Option<&LtiLink>,
    label: &str,
    score_maximum: f64,
    resource_id: Option<&str>,
    tag: Option<&str>,
) -> laravel::Result<LtiLineItem> {
    let label: String = label.trim().chars().take(255).collect();
    let assessment = create!(Assessment {
        course_id: course.id,
        section_id: link.and_then(|link| link.section_id),
        title: if label.is_empty() {
            "External activity".to_owned()
        } else {
            label.clone()
        },
        description: format!("Graded by the external tool {}.", tool.name),
        kind: AssessmentType::Assignment,
        passing_score: 0,
    })
    .await?;

    create!(LtiLineItem {
        lti_tool_id: tool.id,
        course_id: course.id,
        lti_link_id: link.map(|link| link.id),
        assessment_id: assessment.id,
        label,
        score_maximum: score_maximum.max(0.0),
        resource_id,
        tag,
    })
    .await
}

/// Verifies a JWT a tool signed with the keys at its registered JWKS URL.
pub async fn verify_tool_jwt(tool: &LtiTool, token: &str, audience: &str) -> laravel::Result<Value> {
    let jwks: Value = client::get(&tool.jwks_url)
        .timeout(10.seconds())
        .await?
        .json()
        .map_err(|_| laravel::abort(400))?;
    let Ok(claims) = jwt::verify(token, &jwks) else {
        laravel::abort!(400, "The tool's token signature doesn't verify.");
    };

    let now = laravel::now().timestamp().as_second();
    let audience_ok = match &claims["aud"] {
        Value::String(aud) => aud == audience,
        Value::Array(auds) => auds.iter().any(|aud| aud == audience),
        _ => false,
    };
    if claims["iss"] != tool.client_id.as_str() || !audience_ok || claims["exp"].as_i64().is_none_or(|exp| exp < now) {
        laravel::abort!(400, "The tool's token is invalid or expired.");
    }

    Ok(claims)
}

/// OAuth2 client-credentials grant with a JWT client assertion (LTI Advantage security).
pub async fn issue_access_token(assertion: &str, requested_scopes: &str) -> laravel::Result<(String, Vec<String>)> {
    let unverified = jwt::claims_unverified(assertion).unwrap_or_default();
    let client_id = unverified["sub"].as_str().unwrap_or_default();
    let tool = LtiTool::query()
        .filter(LtiTool::client_id.eq(client_id))
        .first()
        .await?
        .ok_or_else(|| laravel::abort(401))?;

    let claims = verify_tool_jwt(&tool, assertion, &url("/lti/token")).await?;
    if claims["sub"] != tool.client_id.as_str() {
        laravel::abort!(401);
    }

    let allowed: Vec<&str> = [
        (SCOPE_LINEITEM, tool.offers("ags")),
        (SCOPE_LINEITEM_READONLY, tool.offers("ags")),
        (SCOPE_RESULT_READONLY, tool.offers("ags")),
        (SCOPE_SCORE, tool.offers("ags")),
        (SCOPE_NRPS, tool.offers("nrps")),
    ]
    .into_iter()
    .filter_map(|(scope, offered)| offered.then_some(scope))
    .collect();
    let granted: Vec<String> = requested_scopes
        .split_whitespace()
        .filter(|scope| allowed.contains(scope))
        .map(str::to_owned)
        .collect();
    if granted.is_empty() {
        laravel::abort!(400, "invalid_scope");
    }

    let token = laravel::str::random(48);
    create!(LtiAccessToken {
        lti_tool_id: tool.id,
        token_hash: hash(&token),
        scopes: json!(granted),
        expires_at: (laravel::now() + 1.hours()).timestamp(),
    })
    .await?;

    Ok((token, granted))
}

/// The tool and scopes for a bearer token, if it's live.
pub async fn access_token(bearer: &str) -> laravel::Result<Option<(LtiTool, LtiAccessToken)>> {
    let Some(token) = LtiAccessToken::query()
        .filter(LtiAccessToken::token_hash.eq(hash(bearer)))
        .filter(LtiAccessToken::expires_at.gt(laravel::now().timestamp()))
        .first()
        .await?
    else {
        return Ok(None);
    };
    let tool = LtiTool::find_or_fail(token.lti_tool_id).await?;

    Ok(Some((tool, token)))
}

fn hash(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

/// Whether the tool has been placed in the course (it has a link there, or it's org-wide and the
/// course belongs to that org), so service calls are scoped to courses that use the tool.
pub async fn tool_serves(tool: &LtiTool, course: &Course) -> laravel::Result<bool> {
    let linked = LtiLink::query()
        .filter(LtiLink::lti_tool_id.eq(tool.id) & LtiLink::course_id.eq(course.id))
        .exists()
        .await?;
    Ok(linked || (tool.organization_id.is_some() && tool.organization_id == course.organization_id))
}

pub fn line_item_json(course: &Course, item: &LtiLineItem) -> Value {
    let mut value = json!({
        "id": url(&format!("/lti/ags/{}/lineitems/{}", course.id, item.id)),
        "label": item.label,
        "scoreMaximum": item.score_maximum,
    });
    if let Some(resource_id) = &item.resource_id {
        value["resourceId"] = json!(resource_id);
    }
    if let Some(tag) = &item.tag {
        value["tag"] = json!(tag);
    }
    if let Some(link_id) = item.lti_link_id {
        value["resourceLinkId"] = json!(link_id.to_string());
    }
    value
}

/// Applies an AGS score: stores it, and once grading is fully done, records a graded submission
/// on the line item's assessment so it shows in the gradebook.
pub async fn record_score(item: &LtiLineItem, course: &Course, score: &Value) -> laravel::Result<()> {
    let user_id: i64 = score["userId"]
        .as_str()
        .and_then(|id| id.parse().ok())
        .ok_or_else(|| laravel::abort(400))?;
    laravel::abort_unless(Enrollment::find_for(user_id, course.id).await?.is_some(), 400)?;

    let activity = score["activityProgress"].as_str().unwrap_or("Initialized");
    let grading = score["gradingProgress"].as_str().unwrap_or("NotReady");
    let given = score["scoreGiven"].as_f64();
    let maximum = score["scoreMaximum"].as_f64().or(Some(item.score_maximum));
    let comment = score["comment"].as_str();
    let now = laravel::now().timestamp();
    let item_id = item.id;

    laravel::db::query!(
        "INSERT INTO lti_scores (lti_line_item_id, user_id, score_given, score_maximum, activity_progress, grading_progress, comment, created_at, updated_at)
         VALUES ({item_id}, {user_id}, {given}, {maximum}, {activity}, {grading}, {comment}, {now}, {now})
         ON CONFLICT (lti_line_item_id, user_id) DO UPDATE SET score_given = {given}, score_maximum = {maximum},
           activity_progress = {activity}, grading_progress = {grading}, comment = {comment}, updated_at = {now}"
    )
    .insert()
    .await?;

    if grading != "FullyGraded" {
        return Ok(());
    }
    let Some(given) = given else {
        return Ok(());
    };
    let percent = match maximum {
        Some(maximum) if maximum > 0.0 => ((given / maximum) * 100.0).round().clamp(0.0, 100.0) as i32,
        _ => 0,
    };

    let assessment = Assessment::find_or_fail(item.assessment_id).await?;
    let submission = match AssessmentSubmission::query()
        .filter(AssessmentSubmission::assessment_id.eq(assessment.id) & AssessmentSubmission::user_id.eq(user_id))
        .first()
        .await?
    {
        Some(mut submission) => {
            update!(submission {
                score: percent,
                passed: percent >= assessment.passing_score,
                status: SubmissionStatus::Graded,
                feedback: comment,
                graded_at: Some(now),
            })
            .await?;
            submission
        }
        None => {
            create!(AssessmentSubmission {
                assessment_id: assessment.id,
                user_id,
                attempt_number: 1,
                score: percent,
                passed: percent >= assessment.passing_score,
                status: SubmissionStatus::Graded,
                feedback: comment,
                graded_at: Some(now),
            })
            .await?
        }
    };
    assessments::after_graded(&submission, &assessment).await?;

    events::record(NewEvent {
        kind: "lti.score_received",
        organization_id: course.organization_id,
        user_id: Some(user_id),
        course_id: Some(course.id),
        payload: json!({
            "line_item_id": item.id,
            "assessment_id": assessment.id,
            "score": percent,
        }),
        idempotency_key: Some(format!(
            "lti.score_received:{}:{}:{}",
            item.id,
            user_id,
            now.as_second()
        )),
    })
    .await?;

    Ok(())
}

pub async fn scores_for(item: &LtiLineItem) -> laravel::Result<Vec<LtiScore>> {
    LtiScore::query()
        .filter(LtiScore::lti_line_item_id.eq(item.id))
        .order_by(LtiScore::user_id)
        .get()
        .await
}

pub async fn memberships(course: &Course) -> laravel::Result<Vec<Value>> {
    let enrollments = Enrollment::query()
        .filter(Enrollment::course_id.eq(course.id))
        .with(Enrollment::user)
        .order_by(Enrollment::id)
        .get()
        .await?;

    let mut members = vec![];
    let instructor = User::find_or_fail(course.instructor_id).await?;
    members.push(json!({
        "status": "Active",
        "user_id": instructor.id.to_string(),
        "name": instructor.name,
        "email": instructor.email,
        "roles": [ROLE_INSTRUCTOR],
    }));
    for enrollment in enrollments {
        if enrollment.user_id == instructor.id {
            continue;
        }
        let role = if enrollment.role == "student" {
            ROLE_LEARNER
        } else {
            ROLE_INSTRUCTOR
        };
        members.push(json!({
            "status": if enrollment.status.grants_access() { "Active" } else { "Inactive" },
            "user_id": enrollment.user_id.to_string(),
            "name": enrollment.user.name,
            "email": enrollment.user.email,
            "roles": [role],
        }));
    }

    Ok(members)
}

pub fn context_json(course: &Course) -> Value {
    json!({ "id": course.id.to_string(), "label": course.short_name.clone().unwrap_or_else(|| course.slug.clone()), "title": course.title })
}
