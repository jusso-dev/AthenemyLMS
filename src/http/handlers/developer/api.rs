use laravel::db;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::{Value, json};

use crate::actions::developer::webhooks::{self, EndpointInput};
use crate::actions::enrollments;
use crate::models::{
    Certificate, Course, CourseStatus, CourseVisibility, Enrollment, EnrollmentStatus, Organization,
    OrganizationMembership, User, WebhookEndpoint,
};
use crate::support::developer::api::{ApiClient, ApiError, ApiResult, Page, PageQuery, page};
use crate::support::developer::{is_event_type, openapi};
use crate::support::progress;

pub async fn openapi_document() -> Json<Value> {
    Json(openapi::document())
}

pub async fn me(client: ApiClient) -> ApiResult<Json<Value>> {
    let organization = Organization::find(client.organization_id)
        .await?
        .ok_or_else(|| ApiError::not_found("Organisation"))?;

    Ok(Json(json!({
        "data": {
            "api_key": { "id": client.key_id, "scopes": client.scopes },
            "organization": {
                "id": organization.id,
                "name": organization.name,
                "slug": organization.slug,
                "support_email": organization.support_email,
            },
        }
    })))
}

#[derive(Serialize)]
pub struct CourseResource {
    id: i64,
    title: String,
    slug: String,
    subtitle: Option<String>,
    status: CourseStatus,
    visibility: CourseVisibility,
    price_cents: i32,
    currency: String,
    level: String,
    duration_minutes: i32,
    required_for_members: bool,
    published_at: Option<Timestamp>,
    updated_at: Timestamp,
}

impl From<Course> for CourseResource {
    fn from(course: Course) -> Self {
        Self {
            id: course.id,
            title: course.title,
            slug: course.slug,
            subtitle: course.subtitle,
            status: course.status,
            visibility: course.visibility,
            price_cents: course.price_cents,
            currency: course.currency,
            level: course.level,
            duration_minutes: course.duration_minutes,
            required_for_members: course.required_for_members,
            published_at: course.published_at,
            updated_at: course.updated_at,
        }
    }
}

#[laravel::query]
pub struct CourseFilters {
    status: Option<CourseStatus>,
}

pub async fn courses_index(
    client: ApiClient,
    Query(paging): Query<PageQuery>,
    Query(filters): Query<CourseFilters>,
) -> ApiResult<Json<Page<CourseResource>>> {
    client.require("courses:read")?;

    let mut query = Course::query().filter(Course::organization_id.eq(client.organization_id));
    if let Some(status) = filters.status {
        query = query.filter(Course::status.eq(status));
    }
    if let Some(cursor) = paging.cursor {
        query = query.filter(Course::id.lt(cursor));
    }
    let rows = query.order_by(Course::id.desc()).limit(paging.take() + 1).get().await?;

    Ok(Json(page(
        rows,
        paging.take(),
        |course| course.id,
        CourseResource::from,
    )))
}

pub async fn courses_show(client: ApiClient, Params(id): Params<i64>) -> ApiResult<Json<Value>> {
    client.require("courses:read")?;
    let course = org_course(&client, id).await?;

    let sections = db::query!(
        "SELECT s.id, s.title, s.position,
                COALESCE(json_agg(json_build_object('id', l.id, 'title', l.title, 'slug', l.slug, 'position', l.position)
                         ORDER BY l.position) FILTER (WHERE l.id IS NOT NULL), '[]') AS lessons
         FROM course_sections s
         LEFT JOIN lessons l ON l.section_id = s.id AND l.visible
         WHERE s.course_id = {id} AND s.visible
         GROUP BY s.id
         ORDER BY s.position"
    )
    .select()
    .await?
    .into_iter()
    .map(|row| -> laravel::Result<Value> {
        Ok(json!({
            "id": row.try_get::<i64>("id")?,
            "title": row.try_get::<String>("title")?,
            "position": row.try_get::<i32>("position")?,
            "lessons": row.try_get::<Value>("lessons")?,
        }))
    })
    .collect::<laravel::Result<Vec<_>>>()?;

    let mut data = serde_json::to_value(CourseResource::from(course)).map_err(laravel::Error::from)?;
    data["sections"] = json!(sections);

    Ok(Json(json!({ "data": data })))
}

#[derive(Serialize)]
pub struct EnrollmentResource {
    id: i64,
    user: Value,
    course: Value,
    status: EnrollmentStatus,
    method: String,
    due_at: Option<Timestamp>,
    completed_at: Option<Timestamp>,
    created_at: Timestamp,
}

impl From<Enrollment> for EnrollmentResource {
    fn from(enrollment: Enrollment) -> Self {
        let user: &User = &enrollment.user;
        let course: &Course = &enrollment.course;
        Self {
            id: enrollment.id,
            user: json!({ "id": user.id, "name": user.name, "email": user.email }),
            course: json!({ "id": course.id, "title": course.title, "slug": course.slug }),
            status: enrollment.status,
            method: enrollment.method.clone(),
            due_at: enrollment.due_at,
            completed_at: enrollment.completed_at,
            created_at: enrollment.created_at,
        }
    }
}

#[laravel::query]
pub struct EnrollmentFilters {
    user_id: Option<i64>,
    course_id: Option<i64>,
    status: Option<EnrollmentStatus>,
}

pub async fn enrollments_index(
    client: ApiClient,
    Query(paging): Query<PageQuery>,
    Query(filters): Query<EnrollmentFilters>,
) -> ApiResult<Json<Page<EnrollmentResource>>> {
    client.require("enrollments:read")?;

    let courses = org_course_ids(&client);
    let mut query = Enrollment::query().filter(Enrollment::course_id.is_in(courses));
    if let Some(user_id) = filters.user_id {
        query = query.filter(Enrollment::user_id.eq(user_id));
    }
    if let Some(course_id) = filters.course_id {
        query = query.filter(Enrollment::course_id.eq(course_id));
    }
    if let Some(status) = filters.status {
        query = query.filter(Enrollment::status.eq(status));
    }
    if let Some(cursor) = paging.cursor {
        query = query.filter(Enrollment::id.lt(cursor));
    }
    let rows = query
        .with(Enrollment::user)
        .with(Enrollment::course)
        .order_by(Enrollment::id.desc())
        .limit(paging.take() + 1)
        .get()
        .await?;

    Ok(Json(page(
        rows,
        paging.take(),
        |enrollment| enrollment.id,
        EnrollmentResource::from,
    )))
}

#[laravel::input]
#[validate(anyone)]
pub struct NewEnrollment {
    #[validate(required, min_value(1))]
    course_id: i64,
    #[validate(min_value(1))]
    user_id: Option<i64>,
    #[validate(email, max_length(320))]
    email: Option<String>,
}

pub async fn enrollments_store(client: ApiClient, request: Request) -> ApiResult<(StatusCode, Json<Value>)> {
    client.require("enrollments:write")?;
    let input: NewEnrollment = request.validate().await.map_err(laravel::Error::from)?;

    let course = org_course(&client, input.course_id).await?;
    let user = match (input.user_id, input.email.as_deref()) {
        (Some(id), _) => User::find(id).await?,
        (None, Some(email)) => {
            User::query()
                .filter(User::email.eq(email.to_lowercase()))
                .first()
                .await?
        }
        (None, None) => return Err(ApiError::invalid("Provide either user_id or email.")),
    }
    .ok_or_else(|| ApiError::not_found("Organisation member"))?;

    if OrganizationMembership::find_for(client.organization_id, user.id)
        .await?
        .is_none()
    {
        return Err(ApiError::not_found("Organisation member"));
    }

    let existing = Enrollment::find_for(user.id, course.id).await?;
    let created = existing
        .as_ref()
        .is_none_or(|enrollment| !enrollment.status.grants_access());
    let enrollment = enrollments::enroll(&user, &course, "api").await?;
    let enrollment = Enrollment::query()
        .with(Enrollment::user)
        .with(Enrollment::course)
        .find_or_fail(enrollment.id)
        .await?;

    let status = if created { StatusCode::CREATED } else { StatusCode::OK };
    Ok((status, Json(json!({ "data": EnrollmentResource::from(enrollment) }))))
}

pub async fn enrollments_destroy(client: ApiClient, Params(id): Params<i64>) -> ApiResult<Json<Value>> {
    client.require("enrollments:write")?;

    let mut enrollment = Enrollment::query()
        .filter(Enrollment::id.eq(id))
        .filter(Enrollment::course_id.is_in(org_course_ids(&client)))
        .first()
        .await?
        .ok_or_else(|| ApiError::not_found("Enrolment"))?;

    if enrollment.status != EnrollmentStatus::Cancelled {
        update!(enrollment {
            status: EnrollmentStatus::Cancelled
        })
        .await?;
        let course = Course::find_or_fail(enrollment.course_id).await?;
        enrollments::record_cancelled(&enrollment, &course, None).await?;
    }

    Ok(Json(
        json!({ "data": { "id": enrollment.id, "status": enrollment.status } }),
    ))
}

#[laravel::query]
pub struct ProgressQuery {
    user_id: i64,
    course_id: i64,
}

pub async fn progress_show(client: ApiClient, Query(query): Query<ProgressQuery>) -> ApiResult<Json<Value>> {
    client.require("progress:read")?;
    let course = org_course(&client, query.course_id).await?;
    let enrollment = Enrollment::find_for(query.user_id, course.id)
        .await?
        .ok_or_else(|| ApiError::not_found("Enrolment"))?;

    let (total, completed) = progress::lesson_counts(query.user_id, course.id).await?;
    let (user_id, course_id) = (query.user_id, course.id);
    let lessons = db::query!(
        "SELECT l.id AS lesson_id, l.title, lp.completed_at, lp.last_seen_at
         FROM lessons l
         JOIN course_sections s ON s.id = l.section_id
         LEFT JOIN lesson_progress lp ON lp.lesson_id = l.id AND lp.user_id = {user_id}
         WHERE s.course_id = {course_id} AND l.visible AND s.visible
         ORDER BY s.position, l.position"
    )
    .select()
    .await?
    .into_iter()
    .map(|row| -> laravel::Result<Value> {
        Ok(json!({
            "lesson_id": row.try_get::<i64>("lesson_id")?,
            "title": row.try_get::<String>("title")?,
            "completed_at": row.try_get::<Option<Timestamp>>("completed_at")?,
            "last_seen_at": row.try_get::<Option<Timestamp>>("last_seen_at")?,
        }))
    })
    .collect::<laravel::Result<Vec<_>>>()?;

    Ok(Json(json!({
        "data": {
            "user_id": user_id,
            "course_id": course_id,
            "enrollment_status": enrollment.status,
            "lessons_total": total,
            "lessons_completed": completed,
            "percent_complete": progress::percent_complete(user_id, course_id).await?,
            "completed_at": enrollment.completed_at,
            "lessons": lessons,
        }
    })))
}

#[derive(Serialize)]
pub struct CertificateResource {
    id: i64,
    certificate_number: String,
    user: Value,
    course: Value,
    issued_at: Timestamp,
    revoked_at: Option<Timestamp>,
    valid: bool,
}

impl From<Certificate> for CertificateResource {
    fn from(certificate: Certificate) -> Self {
        let user: &User = &certificate.user;
        let course: &Course = &certificate.course;
        Self {
            id: certificate.id,
            certificate_number: certificate.certificate_number.clone(),
            user: json!({ "id": user.id, "name": user.name, "email": user.email }),
            course: json!({ "id": course.id, "title": course.title, "slug": course.slug }),
            issued_at: certificate.issued_at,
            revoked_at: certificate.revoked_at,
            valid: certificate.revoked_at.is_none(),
        }
    }
}

#[laravel::query]
pub struct CertificateFilters {
    user_id: Option<i64>,
    course_id: Option<i64>,
}

pub async fn certificates_index(
    client: ApiClient,
    Query(paging): Query<PageQuery>,
    Query(filters): Query<CertificateFilters>,
) -> ApiResult<Json<Page<CertificateResource>>> {
    client.require("certificates:read")?;

    let mut query = Certificate::query().filter(Certificate::course_id.is_in(org_course_ids(&client)));
    if let Some(user_id) = filters.user_id {
        query = query.filter(Certificate::user_id.eq(user_id));
    }
    if let Some(course_id) = filters.course_id {
        query = query.filter(Certificate::course_id.eq(course_id));
    }
    if let Some(cursor) = paging.cursor {
        query = query.filter(Certificate::id.lt(cursor));
    }
    let rows = query
        .with(Certificate::user)
        .with(Certificate::course)
        .order_by(Certificate::id.desc())
        .limit(paging.take() + 1)
        .get()
        .await?;

    Ok(Json(page(
        rows,
        paging.take(),
        |certificate| certificate.id,
        CertificateResource::from,
    )))
}

pub async fn certificates_verify(client: ApiClient, Params(number): Params<String>) -> ApiResult<Json<Value>> {
    client.require("certificates:read")?;

    let certificate = Certificate::query()
        .filter(Certificate::certificate_number.eq(number))
        .filter(Certificate::course_id.is_in(org_course_ids(&client)))
        .with(Certificate::user)
        .with(Certificate::course)
        .first()
        .await?
        .ok_or_else(|| ApiError::not_found("Certificate"))?;

    Ok(Json(json!({ "data": CertificateResource::from(certificate) })))
}

pub async fn portal_show(client: ApiClient) -> ApiResult<Json<Value>> {
    client.require("portal:read")?;
    let organization_id = client.organization_id;

    let portal = db::query!(
        "SELECT id, status, logo_url, primary_color, accent_color, custom_domain, nav_links, footer_links, published_at
         FROM organization_portals WHERE organization_id = {organization_id} AND status = 'published'"
    )
    .select_one()
    .await?
    .ok_or_else(|| ApiError::not_found("Published portal"))?;
    let portal_id: i64 = portal.try_get("id")?;

    let pages = db::query!(
        "SELECT slug, type, COALESCE(published_title, title) AS title, published_at
         FROM portal_pages WHERE portal_id = {portal_id} AND status = 'published' ORDER BY slug"
    )
    .select()
    .await?
    .into_iter()
    .map(|row| -> laravel::Result<Value> {
        Ok(json!({
            "slug": row.try_get::<String>("slug")?,
            "type": row.try_get::<String>("type")?,
            "title": row.try_get::<String>("title")?,
            "published_at": row.try_get::<Option<Timestamp>>("published_at")?,
        }))
    })
    .collect::<laravel::Result<Vec<_>>>()?;

    let courses: Vec<CourseResource> = Course::query()
        .filter(Course::organization_id.eq(organization_id))
        .filter(Course::status.eq(CourseStatus::Published))
        .filter(Course::visibility.ne(CourseVisibility::Hidden))
        .order_by(Course::published_at.desc())
        .limit(100)
        .get()
        .await?
        .into_iter()
        .map(CourseResource::from)
        .collect();

    Ok(Json(json!({
        "data": {
            "status": portal.try_get::<String>("status")?,
            "logo_url": portal.try_get::<Option<String>>("logo_url")?,
            "primary_color": portal.try_get::<String>("primary_color")?,
            "accent_color": portal.try_get::<String>("accent_color")?,
            "custom_domain": portal.try_get::<Option<String>>("custom_domain")?,
            "nav_links": portal.try_get::<Value>("nav_links")?,
            "footer_links": portal.try_get::<Value>("footer_links")?,
            "published_at": portal.try_get::<Option<Timestamp>>("published_at")?,
            "pages": pages,
            "courses": courses,
        }
    })))
}

#[derive(Serialize)]
pub struct EndpointResource {
    id: i64,
    url: String,
    description: Option<String>,
    event_types: Value,
    active: bool,
    secret_hint: Option<String>,
    last_delivery_at: Option<Timestamp>,
    created_at: Timestamp,
}

impl From<WebhookEndpoint> for EndpointResource {
    fn from(endpoint: WebhookEndpoint) -> Self {
        Self {
            id: endpoint.id,
            url: endpoint.url,
            description: endpoint.description,
            event_types: endpoint.event_types,
            active: endpoint.active,
            secret_hint: endpoint.secret_hint,
            last_delivery_at: endpoint.last_delivery_at,
            created_at: endpoint.created_at,
        }
    }
}

pub async fn webhooks_index(client: ApiClient) -> ApiResult<Json<Value>> {
    client.require("webhooks:write")?;
    let endpoints: Vec<EndpointResource> = WebhookEndpoint::query()
        .filter(WebhookEndpoint::organization_id.eq(client.organization_id))
        .order_by(WebhookEndpoint::id.desc())
        .get()
        .await?
        .into_iter()
        .map(EndpointResource::from)
        .collect();

    Ok(Json(json!({ "data": endpoints })))
}

#[laravel::input]
#[validate(anyone)]
pub struct EndpointBody {
    #[validate(required, url("https", "http"), max_length(2048))]
    url: String,
    #[validate(max_length(255))]
    description: Option<String>,
    #[validate(max_items(20), each(max_length(64)))]
    event_types: Option<Vec<String>>,
    active: Option<bool>,
}

pub async fn webhooks_store(client: ApiClient, request: Request) -> ApiResult<(StatusCode, Json<Value>)> {
    client.require("webhooks:write")?;
    let body: EndpointBody = request.validate().await.map_err(laravel::Error::from)?;
    let event_types = checked_event_types(body.event_types.as_deref())?;

    let (endpoint, secret) = webhooks::create_endpoint(
        None,
        client.organization_id,
        EndpointInput {
            url: &body.url,
            description: body.description.as_deref(),
            event_types: &event_types,
        },
    )
    .await?;

    let mut data = serde_json::to_value(EndpointResource::from(endpoint)).map_err(laravel::Error::from)?;
    data["signing_secret"] = Value::from(secret);
    Ok((StatusCode::CREATED, Json(json!({ "data": data }))))
}

pub async fn webhooks_show(client: ApiClient, Params(id): Params<i64>) -> ApiResult<Json<Value>> {
    client.require("webhooks:write")?;
    let endpoint = org_endpoint(&client, id).await?;
    Ok(Json(json!({ "data": EndpointResource::from(endpoint) })))
}

pub async fn webhooks_update(client: ApiClient, Params(id): Params<i64>, request: Request) -> ApiResult<Json<Value>> {
    client.require("webhooks:write")?;
    let mut endpoint = org_endpoint(&client, id).await?;
    let body: EndpointBody = request.validate().await.map_err(laravel::Error::from)?;
    let event_types = match body.event_types.as_deref() {
        Some(types) => checked_event_types(Some(types))?,
        None => endpoint
            .event_types
            .as_array()
            .map(|types| {
                types
                    .iter()
                    .filter_map(|value| value.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default(),
    };
    let active = body.active.unwrap_or(endpoint.active);
    let description = body.description.clone().or_else(|| endpoint.description.clone());

    webhooks::update_endpoint(
        None,
        &mut endpoint,
        EndpointInput {
            url: &body.url,
            description: description.as_deref(),
            event_types: &event_types,
        },
        active,
    )
    .await?;

    Ok(Json(json!({ "data": EndpointResource::from(endpoint) })))
}

pub async fn webhooks_destroy(client: ApiClient, Params(id): Params<i64>) -> ApiResult<StatusCode> {
    client.require("webhooks:write")?;
    let endpoint = org_endpoint(&client, id).await?;
    webhooks::delete_endpoint(None, endpoint).await?;
    Ok(StatusCode::NO_CONTENT)
}

fn checked_event_types(types: Option<&[String]>) -> ApiResult<Vec<String>> {
    let types = types.unwrap_or_default();
    if let Some(unknown) = types.iter().find(|event_type| !is_event_type(event_type)) {
        return Err(ApiError::invalid(format!("Unknown event type `{unknown}`.")));
    }
    Ok(types.to_vec())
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

async fn org_endpoint(client: &ApiClient, id: i64) -> ApiResult<WebhookEndpoint> {
    WebhookEndpoint::query()
        .filter(WebhookEndpoint::id.eq(id) & WebhookEndpoint::organization_id.eq(client.organization_id))
        .first()
        .await?
        .ok_or_else(|| ApiError::not_found("Webhook endpoint"))
}
