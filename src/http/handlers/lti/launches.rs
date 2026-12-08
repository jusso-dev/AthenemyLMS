use laravel::inertia;
use laravel::prelude::*;

use crate::actions::activities::outline;
use crate::actions::lti;
use crate::models::{Course, CoursePolicy, Enrollment, LtiLink, LtiTool, User};

/// A learner (or teacher) opens an LTI activity: starts OIDC third-party login at the tool.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    lti_link: LtiLink,
) -> laravel::Result<Response> {
    laravel::abort_unless(lti_link.course_id == course.id, 404)?;
    let manages = user.can(CoursePolicy::manage, &course).await?;
    laravel::abort_unless(manages || Enrollment::has_access(user.id, course.id).await?, 404)?;
    let gate = outline::authorize(&user, &course, "lti", Some(lti_link.id)).await?;
    outline::visited(&user, &course, &gate).await?;

    let tool = LtiTool::find_or_fail(lti_link.lti_tool_id).await?;
    let login_url = lti::begin_launch(&tool, Some(&lti_link), &user, &course, lti::RESOURCE_LINK).await?;

    Ok(inertia::location(login_url).into_response())
}
