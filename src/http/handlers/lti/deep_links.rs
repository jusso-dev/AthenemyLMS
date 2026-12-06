use laravel::inertia;
use laravel::prelude::*;

use crate::actions::lti;
use crate::models::{Course, CoursePolicy, LtiTool, User};

#[laravel::input]
#[validate(authenticated)]
pub struct StartDeepLink {
    #[validate(required, exists(LtiTool::id))]
    lti_tool_id: i64,
}

/// A teacher starts a deep-linking request to pick content from the tool.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Valid(form): Valid<StartDeepLink>,
) -> laravel::Result<Response> {
    laravel::abort_unless(user.can(CoursePolicy::manage, &course).await?, 404)?;
    let tool = LtiTool::find_or_fail(form.lti_tool_id).await?;
    super::tools::ensure_available(&tool, &course)?;
    laravel::abort_unless(tool.offers("deep_linking"), 422)?;

    let login = lti::begin_launch(&tool, None, &user, &course, lti::DEEP_LINKING).await?;

    Ok(inertia::location(login).into_response())
}

#[laravel::input]
#[validate(authenticated)]
pub struct DeepLinkResponse {
    #[validate(required, max_length(65536))]
    #[serde(rename = "JWT")]
    jwt: String,
}

/// The tool posts its signed deep-linking response back here (cross-site form post, so no
/// CSRF token; the signed JWT and its one-time hint authenticate it).
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(hint): Params<String>,
    Valid(form): Valid<DeepLinkResponse>,
) -> laravel::Result<Redirect> {
    let links = lti::complete_deep_linking(&hint, &form.jwt, &user).await?;
    let course_id = links.first().map(|link| link.course_id);
    let course = match course_id {
        Some(id) => Course::find_or_fail(id).await?,
        None => return Ok(Redirect::to("/dashboard/courses").with("status", "The tool didn't return any content.")),
    };

    Ok(Redirect::to(format!("/dashboard/courses/{}/lti", course.slug)).with(
        "status",
        format!("Added {} activity from the external tool.", links.len()),
    ))
}
