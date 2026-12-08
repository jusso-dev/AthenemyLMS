//! `/api/v1` endpoints for organisation members, invitations, assessments, analytics, cohorts,
//! live sessions, and categories.

use laravel::db;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};

use crate::actions::{analytics, organizations};
use crate::models::{
    ApiKey, Assessment, AssessmentSubmission, Course, InvitationStatus, Organization, OrganizationInvitation,
    OrganizationMembership, OrganizationRole, User,
};
use crate::support::developer::api::{ApiClient, ApiError, ApiResult, Page, PageQuery, page};

#[laravel::query]
pub struct MemberFilters {
    role: Option<OrganizationRole>,
}

pub async fn members_index(
    client: ApiClient,
    Query(paging): Query<PageQuery>,
    Query(filters): Query<MemberFilters>,
) -> ApiResult<Json<Page<Value>>> {
    client.require("members:read")?;

    let mut query =
        OrganizationMembership::query().filter(OrganizationMembership::organization_id.eq(client.organization_id));
    if let Some(role) = filters.role {
        query = query.filter(OrganizationMembership::role.eq(role));
    }
    if let Some(cursor) = paging.cursor {
        query = query.filter(OrganizationMembership::id.lt(cursor));
    }
    let rows = query
        .with(OrganizationMembership::user)
        .order_by(OrganizationMembership::id.desc())
        .limit(paging.take() + 1)
        .get()
        .await?;

    Ok(Json(page(rows, paging.take(), |member| member.id, member_resource)))
}

#[laravel::input]
#[validate(anyone)]
pub struct MemberRole {
    #[validate(required)]
    role: OrganizationRole,
}

/// Changes a member's role. Owners cannot be granted or demoted through the API.
pub async fn members_update(client: ApiClient, Params(id): Params<i64>, request: Request) -> ApiResult<Json<Value>> {
    client.require("members:write")?;
    let mut membership = org_member(&client, id).await?;
    let input: MemberRole = request.validate().await.map_err(laravel::Error::from)?;

    if membership.role == OrganizationRole::Owner || input.role == OrganizationRole::Owner {
        return Err(ApiError::forbidden("Owner roles can only be changed in the dashboard."));
    }

    let before = membership.role;
    update!(membership { role: input.role }).await?;
    crate::actions::audit::log(
        Some(client.organization_id),
        None,
        "member.role_changed",
        "organization_membership",
        membership.id,
        json!({ "user_id": membership.user_id, "before": { "role": before }, "after": { "role": membership.role }, "api_key_id": client.key_id }),
    )
    .await?;

    let membership = OrganizationMembership::query()
        .with(OrganizationMembership::user)
        .find_or_fail(membership.id)
        .await?;
    Ok(Json(json!({ "data": member_resource(membership) })))
}

pub async fn members_destroy(client: ApiClient, Params(id): Params<i64>) -> ApiResult<StatusCode> {
    client.require("members:write")?;
    let membership = org_member(&client, id).await?;
    if membership.role == OrganizationRole::Owner {
        return Err(ApiError::forbidden("Owners can only be removed in the dashboard."));
    }

    organizations::remove_member(membership, None).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn invitations_index(client: ApiClient, Query(paging): Query<PageQuery>) -> ApiResult<Json<Page<Value>>> {
    client.require("members:read")?;

    let mut query =
        OrganizationInvitation::query().filter(OrganizationInvitation::organization_id.eq(client.organization_id));
    if let Some(cursor) = paging.cursor {
        query = query.filter(OrganizationInvitation::id.lt(cursor));
    }
    let rows = query
        .order_by(OrganizationInvitation::id.desc())
        .limit(paging.take() + 1)
        .get()
        .await?;

    Ok(Json(page(
        rows,
        paging.take(),
        |invitation| invitation.id,
        invitation_resource,
    )))
}

#[laravel::input]
#[validate(anyone)]
pub struct NewInvitation {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    email: String,
    role: Option<OrganizationRole>,
}

/// Invites someone by email. The invitation is sent on behalf of the key's creator.
pub async fn invitations_store(client: ApiClient, request: Request) -> ApiResult<(StatusCode, Json<Value>)> {
    client.require("members:write")?;
    let input: NewInvitation = request.validate().await.map_err(laravel::Error::from)?;
    let role = input.role.unwrap_or(OrganizationRole::Member);
    if role == OrganizationRole::Owner {
        return Err(ApiError::forbidden("Owners can only be invited from the dashboard."));
    }

    let organization = Organization::find_or_fail(client.organization_id).await?;
    if let Some(user) = User::query()
        .filter(User::email.eq(input.email.as_str()))
        .first()
        .await?
        && OrganizationMembership::find_for(organization.id, user.id)
            .await?
            .is_some()
    {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "conflict",
            "That person is already a member.",
        ));
    }
    let pending = OrganizationInvitation::query()
        .filter(OrganizationInvitation::organization_id.eq(organization.id))
        .filter(OrganizationInvitation::email.eq(input.email.as_str()))
        .filter(OrganizationInvitation::status.eq(InvitationStatus::Pending))
        .filter(OrganizationInvitation::expires_at.gt(laravel::now()))
        .exists()
        .await?;
    if pending {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "conflict",
            "An invitation is already pending for that email.",
        ));
    }

    let inviter = inviter(&client).await?;
    let invitation = organizations::invite(&organization, &inviter, &input.email, role).await?;
    crate::actions::audit::log(
        Some(organization.id),
        Some(inviter.id),
        "invitation.created",
        "organization_invitation",
        invitation.id,
        json!({ "email": invitation.email, "role": invitation.role, "api_key_id": client.key_id }),
    )
    .await?;

    Ok((
        StatusCode::CREATED,
        Json(json!({ "data": invitation_resource(invitation) })),
    ))
}

#[laravel::query]
pub struct AssessmentFilters {
    course_id: Option<i64>,
}

pub async fn assessments_index(
    client: ApiClient,
    Query(paging): Query<PageQuery>,
    Query(filters): Query<AssessmentFilters>,
) -> ApiResult<Json<Page<Value>>> {
    client.require("assessments:read")?;

    let mut query = Assessment::query().filter(Assessment::course_id.is_in(org_course_ids(&client)));
    if let Some(course_id) = filters.course_id {
        query = query.filter(Assessment::course_id.eq(course_id));
    }
    if let Some(cursor) = paging.cursor {
        query = query.filter(Assessment::id.lt(cursor));
    }
    let rows = query
        .order_by(Assessment::id.desc())
        .limit(paging.take() + 1)
        .get()
        .await?;

    Ok(Json(page(
        rows,
        paging.take(),
        |assessment| assessment.id,
        assessment_resource,
    )))
}

pub async fn assessments_show(client: ApiClient, Params(id): Params<i64>) -> ApiResult<Json<Value>> {
    client.require("assessments:read")?;
    let assessment = org_assessment(&client, id).await?;

    let summary = db::query!(
        "SELECT COUNT(*) AS submissions,
                COUNT(*) FILTER (WHERE passed) AS passed,
                COUNT(*) FILTER (WHERE status = 'submitted') AS awaiting_grading,
                COALESCE(AVG(score) FILTER (WHERE status <> 'submitted'), 0)::float8 AS average_score
         FROM assessment_submissions WHERE assessment_id = {id}"
    )
    .select_one()
    .await?;
    let mut data = assessment_resource(assessment);
    if let Some(row) = summary {
        data["summary"] = json!({
            "submissions": row.try_get::<i64>("submissions")?,
            "passed": row.try_get::<i64>("passed")?,
            "awaiting_grading": row.try_get::<i64>("awaiting_grading")?,
            "average_score": row.try_get::<f64>("average_score")?,
        });
    }

    Ok(Json(json!({ "data": data })))
}

#[laravel::query]
pub struct SubmissionFilters {
    user_id: Option<i64>,
    workflow_state: Option<crate::models::WorkflowState>,
}

/// Submissions with their grades. Answers are omitted; use the dashboard to review them.
pub async fn submissions_index(
    client: ApiClient,
    Params(id): Params<i64>,
    Query(paging): Query<PageQuery>,
    Query(filters): Query<SubmissionFilters>,
) -> ApiResult<Json<Page<Value>>> {
    client.require("assessments:read")?;
    let assessment = org_assessment(&client, id).await?;

    let mut query = AssessmentSubmission::query().filter(AssessmentSubmission::assessment_id.eq(assessment.id));
    if let Some(user_id) = filters.user_id {
        query = query.filter(AssessmentSubmission::user_id.eq(user_id));
    }
    if let Some(state) = filters.workflow_state {
        query = query.filter(AssessmentSubmission::workflow_state.eq(state));
    }
    if let Some(cursor) = paging.cursor {
        query = query.filter(AssessmentSubmission::id.lt(cursor));
    }
    let rows = query
        .with(AssessmentSubmission::user)
        .order_by(AssessmentSubmission::id.desc())
        .limit(paging.take() + 1)
        .get()
        .await?;

    let blind = assessment.is_blind();
    let mut numbers = std::collections::HashMap::new();
    if blind {
        for submission in &rows {
            numbers.insert(
                submission.user_id,
                crate::actions::assessments::workflow::participant_number(assessment.id, submission.user_id).await?,
            );
        }
    }

    Ok(Json(page(
        rows,
        paging.take(),
        |submission| submission.id,
        |submission| {
            let number = numbers.get(&submission.user_id).copied();
            let mut resource = submission_resource(submission);
            if let Some(number) = number {
                resource["user"] = json!({ "id": null, "name": format!("Participant {number}"), "email": null });
            }
            resource
        },
    )))
}

pub async fn analytics_organization(client: ApiClient) -> ApiResult<Json<Value>> {
    client.require("analytics:read")?;
    let course_ids: Vec<i64> = Course::query()
        .filter(Course::organization_id.eq(client.organization_id))
        .pluck(Course::id)
        .await?;
    let organization_id = client.organization_id;
    let members = db::query!("SELECT COUNT(*) FROM organization_memberships WHERE organization_id = {organization_id}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);

    Ok(Json(json!({
        "data": {
            "organization_id": client.organization_id,
            "members": members,
            "courses": course_ids.len(),
            "totals": analytics::totals(&course_ids).await?,
            "revenue": analytics::revenue(&course_ids).await?,
        }
    })))
}

pub async fn analytics_course(client: ApiClient, Params(id): Params<i64>) -> ApiResult<Json<Value>> {
    client.require("analytics:read")?;
    let course = org_course(&client, id).await?;
    let ids = [course.id];
    let metric = analytics::course_metrics(&ids, "learners", true, 1, 0)
        .await?
        .into_iter()
        .next();

    Ok(Json(json!({
        "data": {
            "course_id": course.id,
            "title": course.title,
            "totals": analytics::totals(&ids).await?,
            "metrics": metric,
            "revenue": analytics::revenue(&ids).await?,
        }
    })))
}

#[laravel::query]
pub struct CourseFilter {
    course_id: Option<i64>,
}

pub async fn cohorts_index(client: ApiClient, Query(filter): Query<CourseFilter>) -> ApiResult<Json<Value>> {
    client.require("cohorts:read")?;
    let (organization_id, course_id) = (client.organization_id, filter.course_id);

    let cohorts = db::query!(
        "SELECT ch.id, ch.course_id, ch.name, ch.status, ch.capacity, ch.starts_at, ch.ends_at,
                (SELECT COUNT(*) FROM cohort_memberships cm WHERE cm.cohort_id = ch.id) AS members
         FROM cohorts ch JOIN courses c ON c.id = ch.course_id
         WHERE COALESCE(ch.organization_id, c.organization_id) = {organization_id}
           AND ({course_id} IS NULL OR ch.course_id = {course_id})
         ORDER BY ch.id DESC
         LIMIT 500"
    )
    .select()
    .await?
    .into_iter()
    .map(|row| -> laravel::Result<Value> {
        Ok(json!({
            "id": row.try_get::<i64>("id")?,
            "course_id": row.try_get::<i64>("course_id")?,
            "name": row.try_get::<String>("name")?,
            "status": row.try_get::<String>("status")?,
            "capacity": row.try_get::<Option<i32>>("capacity")?,
            "starts_at": row.try_get::<Option<Timestamp>>("starts_at")?,
            "ends_at": row.try_get::<Option<Timestamp>>("ends_at")?,
            "members": row.try_get::<i64>("members")?,
        }))
    })
    .collect::<laravel::Result<Vec<_>>>()?;

    Ok(Json(json!({ "data": cohorts })))
}

#[laravel::query]
pub struct LiveSessionFilters {
    course_id: Option<i64>,
    #[default]
    upcoming: bool,
}

pub async fn live_sessions_index(
    client: ApiClient,
    Query(filters): Query<LiveSessionFilters>,
) -> ApiResult<Json<Value>> {
    client.require("live_sessions:read")?;
    let (organization_id, course_id, upcoming) = (client.organization_id, filters.course_id, filters.upcoming);
    let now = laravel::now().timestamp();

    let sessions = db::query!(
        "SELECT ls.id, ls.course_id, ls.cohort_id, ls.title, ls.starts_at, ls.duration_minutes, ls.status
         FROM live_sessions ls JOIN courses c ON c.id = ls.course_id
         WHERE c.organization_id = {organization_id}
           AND ({course_id} IS NULL OR ls.course_id = {course_id})
           AND (NOT {upcoming} OR ls.starts_at >= {now})
         ORDER BY ls.starts_at DESC, ls.id DESC
         LIMIT 500"
    )
    .select()
    .await?
    .into_iter()
    .map(|row| -> laravel::Result<Value> {
        Ok(json!({
            "id": row.try_get::<i64>("id")?,
            "course_id": row.try_get::<i64>("course_id")?,
            "cohort_id": row.try_get::<Option<i64>>("cohort_id")?,
            "title": row.try_get::<String>("title")?,
            "starts_at": row.try_get::<Timestamp>("starts_at")?,
            "duration_minutes": row.try_get::<i32>("duration_minutes")?,
            "status": row.try_get::<String>("status")?,
        }))
    })
    .collect::<laravel::Result<Vec<_>>>()?;

    Ok(Json(json!({ "data": sessions })))
}

/// The organisation's categories plus platform-wide ones.
pub async fn categories_index(client: ApiClient) -> ApiResult<Json<Value>> {
    client.require("courses:read")?;
    let organization_id = client.organization_id;

    let categories = db::query!(
        "SELECT id, parent_id, name, slug, description, position, organization_id
         FROM course_categories
         WHERE organization_id = {organization_id} OR organization_id IS NULL
         ORDER BY position, name"
    )
    .select()
    .await?
    .into_iter()
    .map(|row| -> laravel::Result<Value> {
        Ok(json!({
            "id": row.try_get::<i64>("id")?,
            "parent_id": row.try_get::<Option<i64>>("parent_id")?,
            "name": row.try_get::<String>("name")?,
            "slug": row.try_get::<String>("slug")?,
            "description": row.try_get::<Option<String>>("description")?,
            "position": row.try_get::<i32>("position")?,
            "global": row.try_get::<Option<i64>>("organization_id")?.is_none(),
        }))
    })
    .collect::<laravel::Result<Vec<_>>>()?;

    Ok(Json(json!({ "data": categories })))
}

fn member_resource(membership: OrganizationMembership) -> Value {
    let user: &User = &membership.user;
    json!({
        "id": membership.id,
        "role": membership.role,
        "custom_role_id": membership.custom_role_id,
        "joined_at": membership.created_at,
        "user": { "id": user.id, "name": user.name, "email": user.email },
    })
}

fn invitation_resource(invitation: OrganizationInvitation) -> Value {
    json!({
        "id": invitation.id,
        "email": invitation.email,
        "role": invitation.role,
        "status": invitation.status,
        "expires_at": invitation.expires_at,
        "accepted_at": invitation.accepted_at,
        "created_at": invitation.created_at,
    })
}

fn assessment_resource(assessment: Assessment) -> Value {
    json!({
        "id": assessment.id,
        "course_id": assessment.course_id,
        "title": assessment.title,
        "type": assessment.kind,
        "passing_score": assessment.passing_score,
        "required_for_completion": assessment.required_for_completion,
        "max_attempts": assessment.max_attempts,
        "time_limit_minutes": assessment.time_limit_minutes,
        "opens_at": assessment.opens_at,
        "closes_at": assessment.closes_at,
    })
}

fn submission_resource(submission: AssessmentSubmission) -> Value {
    let user: &User = &submission.user;
    json!({
        "id": submission.id,
        "assessment_id": submission.assessment_id,
        "user": { "id": user.id, "name": user.name, "email": user.email },
        "attempt_number": submission.attempt_number,
        "status": submission.status,
        "workflow_state": submission.workflow_state,
        "released_at": submission.released_at,
        "score": submission.score,
        "raw_score": submission.raw_score,
        "late_penalty": submission.late_penalty,
        "scale_value": submission.scale_value,
        "team_id": submission.team_id,
        "passed": submission.passed,
        "feedback": submission.feedback,
        "graded_at": submission.graded_at,
        "submitted_at": submission.created_at,
    })
}

async fn inviter(client: &ApiClient) -> ApiResult<User> {
    let creator = ApiKey::find_or_fail(client.key_id).await?.created_by_id;
    if let Some(id) = creator
        && let Some(user) = User::find(id).await?
    {
        return Ok(user);
    }

    let owner = OrganizationMembership::query()
        .filter(OrganizationMembership::organization_id.eq(client.organization_id))
        .filter(OrganizationMembership::role.eq(OrganizationRole::Owner))
        .order_by(OrganizationMembership::id)
        .first()
        .await?
        .ok_or_else(|| ApiError::invalid("The organisation has no owner to send invitations from."))?;
    Ok(User::find_or_fail(owner.user_id).await?)
}

fn org_course_ids(client: &ApiClient) -> db::Builder {
    Course::query()
        .filter(Course::organization_id.eq(client.organization_id))
        .select_column(Course::id)
}

async fn org_course(client: &ApiClient, id: i64) -> ApiResult<Course> {
    Course::query()
        .filter(Course::id.eq(id) & Course::organization_id.eq(client.organization_id))
        .first()
        .await?
        .ok_or_else(|| ApiError::not_found("Course"))
}

async fn org_assessment(client: &ApiClient, id: i64) -> ApiResult<Assessment> {
    Assessment::query()
        .filter(Assessment::id.eq(id))
        .filter(Assessment::course_id.is_in(org_course_ids(client)))
        .first()
        .await?
        .ok_or_else(|| ApiError::not_found("Assessment"))
}

async fn org_member(client: &ApiClient, id: i64) -> ApiResult<OrganizationMembership> {
    OrganizationMembership::query()
        .filter(OrganizationMembership::id.eq(id))
        .filter(OrganizationMembership::organization_id.eq(client.organization_id))
        .first()
        .await?
        .ok_or_else(|| ApiError::not_found("Member"))
}

/// LTI tools the organisation can place in courses: its own registrations and site-wide ones.
pub async fn lti_tools_index(client: ApiClient) -> ApiResult<Json<Value>> {
    client.require("lti:read")?;
    let tools = crate::models::LtiTool::query()
        .filter(
            crate::models::LtiTool::organization_id.is_null()
                | crate::models::LtiTool::organization_id.eq(client.organization_id),
        )
        .order_by(crate::models::LtiTool::name)
        .get()
        .await?;

    Ok(Json(json!({
        "data": tools.iter().map(|tool| json!({
            "id": tool.id,
            "name": tool.name,
            "client_id": tool.client_id,
            "issuer": tool.issuer,
            "launch_url": tool.launch_url,
            "deployment_id": tool.deployment_id,
            "services": tool.services,
            "site_wide": tool.organization_id.is_none(),
        })).collect::<Vec<_>>(),
    })))
}
