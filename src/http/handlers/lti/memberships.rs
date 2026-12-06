use laravel::prelude::*;
use serde_json::json;

use super::service_client;
use crate::actions::lti::{self, SCOPE_NRPS};
use crate::models::Course;
use crate::support::developer::api::{ApiError, ApiResult};

/// Names and Role Provisioning Services 2.0: the course roster.
pub async fn index(Params(course_id): Params<i64>, request: Request) -> ApiResult<Response> {
    let course = Course::find(course_id)
        .await?
        .ok_or_else(|| ApiError::not_found("Context"))?;
    service_client(&request, &course, &[SCOPE_NRPS]).await?;
    let members = lti::memberships(&course).await?;

    Ok(Json(json!({
        "id": format!("{}/lti/nrps/{}/memberships", lti::issuer(), course.id),
        "context": lti::context_json(&course),
        "members": members,
    }))
    .with_header(
        "content-type",
        "application/vnd.ims.lti-nrps.v2.membershipcontainer+json",
    )
    .into_response())
}
