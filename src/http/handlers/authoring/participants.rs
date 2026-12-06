use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::{Timestamp, civil::Date};
use laravel::validation::{ValidatesRequest, invalid};
use serde::Serialize;
use serde_json::json;

use super::sections::authorize_course;
use super::start_of_day;
use crate::actions::{audit, enrollments};
use crate::models::{Course, CourseAuthoringPolicy, Enrollment, EnrollmentStatus, User};
use crate::support::progress;

#[laravel::query]
#[derive(Serialize)]
pub struct ParticipantFilters {
    pub status: Option<EnrollmentStatus>,
    pub group: Option<i64>,
    #[default]
    #[validate(max_length(100))]
    pub q: String,
}

#[derive(Serialize)]
struct Participant {
    id: i64,
    user_id: i64,
    name: String,
    email: String,
    status: EnrollmentStatus,
    method: String,
    progress: u8,
    due_at: Option<Timestamp>,
    completed_at: Option<Timestamp>,
    last_accessed_at: Option<Timestamp>,
    enrolled_at: Timestamp,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Query(filters): Query<ParticipantFilters>,
) -> laravel::Result<Page> {
    user.authorize(CourseAuthoringPolicy::manage, &course).await?;

    let search = Some(filters.q.trim()).filter(|q| !q.is_empty());
    let matching_users = search.map(|q| {
        User::query()
            .filter(User::name.contains(q) | User::email.contains(q))
            .select_column(User::id)
    });

    let mode = crate::actions::groups::GroupMode::parse(&course.group_mode);
    let visible_groups = crate::actions::groups::visible_groups(&user, &course, mode).await?;
    let directory = crate::actions::groups::Directory::load(course.id).await?;
    let group_choices: Vec<serde_json::Value> = directory
        .groups
        .iter()
        .filter(|group| visible_groups.as_ref().is_none_or(|ids| ids.contains(&group.id)))
        .map(|group| json!({ "id": group.id, "name": group.name }))
        .collect();
    let group_members = match (filters.group, &visible_groups) {
        (Some(group), Some(ids)) if !ids.contains(&group) => Some(Vec::new()),
        (Some(group), _) => Some(directory.members_of(group)),
        (None, Some(ids)) => Some(crate::actions::groups::members_in(ids).await?),
        (None, None) => None,
    };

    let page = Enrollment::query()
        .filter(Enrollment::course_id.eq(course.id))
        .filter(filters.status.map(|status| Enrollment::status.eq(status)))
        .filter(group_members.map(|ids| Enrollment::user_id.is_in(ids)))
        .filter(matching_users.map(|ids| Enrollment::user_id.is_in(ids)))
        .with(Enrollment::user)
        .order_by(Enrollment::created_at.desc())
        .order_by(Enrollment::id.desc())
        .paginate(25)
        .await?;

    let mut rows = Vec::with_capacity(page.items().len());
    for enrollment in page.items() {
        let learner: &User = &enrollment.user;
        rows.push(Participant {
            id: enrollment.id,
            user_id: learner.id,
            name: learner.name.clone(),
            email: learner.email.clone(),
            status: enrollment.status,
            method: enrollment.method.clone(),
            progress: progress::percent_complete(learner.id, course.id).await?,
            due_at: enrollment.due_at,
            completed_at: enrollment.completed_at,
            last_accessed_at: enrollment.last_accessed_at,
            enrolled_at: enrollment.created_at,
        });
    }
    let mut rows = rows.into_iter();
    let participants = page.map(|_| rows.next().expect("one row per enrolment"));

    Ok(inertia::render(
        "authoring/Participants/Index",
        props! { course, participants, filters, groups => group_choices },
    ))
}

#[laravel::input]
pub struct ManualEnrollment {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    pub email: String,
    pub due_on: Option<Date>,
}

impl ValidatesRequest for ManualEnrollment {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        authorize_course(request).await
    }
}

/// Moodle-style manual enrolment of an existing account by email.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Valid(input): Valid<ManualEnrollment>,
) -> laravel::Result<Redirect> {
    let Some(learner) = User::first_where(User::email.eq(input.email.as_str())).await? else {
        invalid!(email => "No account uses this email. Invite them to the organisation first.");
    };

    let mut enrollment = enrollments::enroll(&learner, &course, "manual").await?;
    if let Some(due_at) = start_of_day(input.due_on)? {
        update!(enrollment { due_at }).await?;
    }

    audit::log(
        course.organization_id,
        Some(user.id),
        "enrollment.manual_created",
        "enrollment",
        enrollment.id,
        json!({ "course_id": course.id, "user_id": learner.id }),
    )
    .await?;
    inertia::flash("toast", format!("{} enrolled.", learner.name))?;

    Ok(redirect!(index, &course))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ParticipantStatus {
    Active,
    Suspended,
    Cancelled,
}

#[laravel::input]
pub struct ParticipantChange {
    pub status: ParticipantStatus,
    pub due_on: Option<Date>,
}

impl ValidatesRequest for ParticipantChange {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        authorize_course(request).await
    }
}

/// Suspends, reactivates, or unenrols (cancels) a participant and sets their due date.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    course: Course,
    mut enrollment: Enrollment,
    Valid(input): Valid<ParticipantChange>,
) -> laravel::Result<Redirect> {
    if enrollment.course_id != course.id {
        return Err(laravel::abort(404));
    }

    let status = match input.status {
        ParticipantStatus::Active if enrollment.completed_at.is_some() => EnrollmentStatus::Completed,
        ParticipantStatus::Active => EnrollmentStatus::Active,
        ParticipantStatus::Suspended => EnrollmentStatus::Suspended,
        ParticipantStatus::Cancelled => EnrollmentStatus::Cancelled,
    };
    let from = enrollment.status;

    update!(enrollment {
        status,
        due_at: start_of_day(input.due_on)?,
    })
    .await?;
    if status == EnrollmentStatus::Cancelled && from != EnrollmentStatus::Cancelled {
        crate::actions::enrollments::record_cancelled(&enrollment, &course, Some(user.id)).await?;
    }

    audit::log(
        course.organization_id,
        Some(user.id),
        "enrollment.updated",
        "enrollment",
        enrollment.id,
        json!({ "course_id": course.id, "from": from, "to": status }),
    )
    .await?;
    inertia::flash("toast", "Participant updated.")?;

    Ok(redirect!(index, &course))
}
