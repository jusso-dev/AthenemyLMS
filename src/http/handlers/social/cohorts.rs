use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use super::{authorize_manage, cohort_in, course_summary};
use crate::models::{Cohort, Course, User};

#[laravel::input(fills = Cohort)]
#[validate(authenticated)]
pub struct CohortForm {
    #[validate(required, max_length(120))]
    name: String,
    starts_at: Option<Timestamp>,
    #[validate(after_or_equal(starts_at))]
    ends_at: Option<Timestamp>,
    #[validate(min_value(1), max_value(100000))]
    capacity: Option<i32>,
    #[validate(required, one_of("draft", "active", "archived"))]
    status: String,
}

#[derive(Serialize, db::FromRow)]
struct CohortRow {
    id: i64,
    name: String,
    status: String,
    capacity: Option<i32>,
    starts_at: Option<Timestamp>,
    ends_at: Option<Timestamp>,
    members: i64,
}

#[derive(Serialize, db::FromRow)]
struct MemberRow {
    cohort_id: i64,
    user_id: i64,
    name: String,
    email: String,
}

#[derive(Serialize, db::FromRow)]
struct LearnerOption {
    id: i64,
    name: String,
    email: String,
}

pub async fn index(Authenticated(user): Authenticated<User>, course: Course) -> laravel::Result<Page> {
    authorize_manage(&user, &course).await?;
    let course_id = course.id;

    let cohorts = db::query!(
        "SELECT c.id, c.name, c.status, c.capacity, c.starts_at, c.ends_at, COUNT(m.id) AS members
         FROM cohorts c LEFT JOIN cohort_memberships m ON m.cohort_id = c.id
         WHERE c.course_id = {course_id}
         GROUP BY c.id
         ORDER BY c.starts_at NULLS LAST, c.id"
    )
    .select_as::<CohortRow>()
    .await?;

    let members = db::query!(
        "SELECT m.cohort_id, u.id AS user_id, u.name, u.email
         FROM cohort_memberships m
         JOIN cohorts c ON c.id = m.cohort_id
         JOIN users u ON u.id = m.user_id
         WHERE c.course_id = {course_id}
         ORDER BY u.name, u.id"
    )
    .select_as::<MemberRow>()
    .await?;

    let learners = db::query!(
        "SELECT u.id, u.name, u.email FROM enrollments e JOIN users u ON u.id = e.user_id
         WHERE e.course_id = {course_id} AND e.status IN ('active', 'completed')
         ORDER BY u.name, u.id"
    )
    .select_as::<LearnerOption>()
    .await?;

    Ok(inertia::render(
        "social/Cohorts",
        props! { course => course_summary(&course), cohorts, members, learners },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Valid(form): Valid<CohortForm>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;

    create!(Cohort {
        course_id: course.id,
        organization_id: course.organization_id,
        ..form
    })
    .await?;

    inertia::flash("toast", "Cohort created.")?;

    Ok(redirect!(index, &course))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    course: Course,
    mut cohort: Cohort,
    Valid(form): Valid<CohortForm>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    cohort_in(&cohort, &course)?;

    update!(cohort { ..form }).await?;
    inertia::flash("toast", "Cohort updated.")?;

    Ok(redirect!(index, &course))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    course: Course,
    cohort: Cohort,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    cohort_in(&cohort, &course)?;

    cohort.delete().await?;
    inertia::flash("toast", "Cohort deleted.")?;

    Ok(redirect!(index, &course))
}
