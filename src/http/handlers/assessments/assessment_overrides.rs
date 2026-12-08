//! Per-learner and per-team date, time-limit and attempt overrides, and group-submission teams.

use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde_json::json;

use super::course_assessments::course_summary;
use super::{authorize_manage, ensure, invalid};
use crate::actions::assessments::teams;
use crate::models::{Assessment, AssessmentOverride, AssessmentTeam, Course, Enrollment, User};

#[laravel::input]
#[validate(authenticated)]
pub struct OverrideForm {
    pub user_id: Option<i64>,
    pub team_id: Option<i64>,
    pub due_at: Option<Timestamp>,
    pub closes_at: Option<Timestamp>,
    #[validate(min_value(1), max_value(1440))]
    pub time_limit_minutes: Option<i32>,
    #[validate(min_value(1), max_value(100))]
    pub max_attempts: Option<i32>,
}

/// The overrides and teams page for one assessment.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment: Assessment,
) -> laravel::Result<Page> {
    authorize_manage(&user, &course).await?;
    ensure(assessment.course_id == course.id)?;

    let learners: Vec<serde_json::Value> = Enrollment::query()
        .filter(Enrollment::course_id.eq(course.id) & Enrollment::role.eq("student"))
        .with(Enrollment::user)
        .get()
        .await?
        .iter()
        .map(|enrollment| json!({ "id": enrollment.user.id, "name": enrollment.user.name, "email": enrollment.user.email }))
        .collect();
    let overrides = AssessmentOverride::query()
        .filter(AssessmentOverride::assessment_id.eq(assessment.id))
        .order_by(AssessmentOverride::id.asc())
        .get()
        .await?;

    Ok(inertia::render(
        "assessments/Overrides",
        props! {
            course => course_summary(&course),
            assessment => json!({
                "id": assessment.id,
                "title": assessment.title,
                "type": assessment.kind,
                "due_at": assessment.due_at,
                "closes_at": assessment.closes_at,
                "time_limit_minutes": assessment.time_limit_minutes,
                "max_attempts": assessment.max_attempts,
                "team_submission": assessment.team_submission,
            }),
            overrides,
            learners,
            teams => teams::teams(assessment.id).await?,
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment: Assessment,
    Valid(form): Valid<OverrideForm>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    ensure(assessment.course_id == course.id)?;
    check_target(&course, &assessment, &form).await?;

    let existing = AssessmentOverride::query()
        .filter(AssessmentOverride::assessment_id.eq(assessment.id))
        .filter(match (form.user_id, form.team_id) {
            (Some(user_id), _) => AssessmentOverride::user_id.eq(user_id),
            (None, Some(team_id)) => AssessmentOverride::team_id.eq(team_id),
            (None, None) => unreachable!("checked above"),
        })
        .first()
        .await?;
    match existing {
        Some(mut row) => {
            update!(row {
                due_at: form.due_at,
                closes_at: form.closes_at,
                time_limit_minutes: form.time_limit_minutes,
                max_attempts: form.max_attempts,
            })
            .await?;
        }
        None => {
            create!(AssessmentOverride {
                assessment_id: assessment.id,
                user_id: form.user_id,
                team_id: if form.user_id.is_some() { None } else { form.team_id },
                due_at: form.due_at,
                closes_at: form.closes_at,
                time_limit_minutes: form.time_limit_minutes,
                max_attempts: form.max_attempts,
            })
            .await?;
        }
    }

    inertia::flash("toast", "Override saved.")?;
    Ok(redirect!(index, &course, &assessment))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment: Assessment,
    assessment_override: AssessmentOverride,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    ensure(assessment.course_id == course.id && assessment_override.assessment_id == assessment.id)?;

    assessment_override.delete().await?;

    inertia::flash("toast", "Override removed.")?;
    Ok(redirect!(index, &course, &assessment))
}

async fn check_target(course: &Course, assessment: &Assessment, form: &OverrideForm) -> laravel::Result<()> {
    match (form.user_id, form.team_id) {
        (None, None) => return Err(invalid("user_id", "Choose a learner or a team.")),
        (Some(user_id), _) => {
            if !Enrollment::has_access(user_id, course.id).await? {
                return Err(invalid("user_id", "Choose a learner enrolled in this course."));
            }
        }
        (None, Some(team_id)) => {
            let team = AssessmentTeam::find(team_id).await?;
            if team.is_none_or(|team| team.assessment_id != assessment.id) {
                return Err(invalid("team_id", "Choose a team on this assessment."));
            }
        }
    }
    if let (Some(due), Some(closes)) = (form.due_at, form.closes_at)
        && closes < due
    {
        return Err(invalid("closes_at", "The cut-off can't be before the due date."));
    }
    if form.due_at.is_none()
        && form.closes_at.is_none()
        && form.time_limit_minutes.is_none()
        && form.max_attempts.is_none()
    {
        return Err(invalid("due_at", "Change at least one setting."));
    }

    Ok(())
}

#[laravel::input]
#[validate(authenticated)]
pub struct TeamForm {
    #[validate(max_length(120))]
    pub name: Option<String>,
    #[serde(default)]
    #[validate(max_items(200))]
    pub user_ids: Vec<i64>,
    #[serde(default)]
    pub from_cohorts: bool,
    #[serde(default)]
    pub from_groups: bool,
}

/// Creates a team (or one per course cohort) for a group assignment.
pub async fn store_team(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment: Assessment,
    Valid(form): Valid<TeamForm>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    ensure(assessment.course_id == course.id)?;

    if form.from_groups {
        let created = teams::create_from_groups(assessment.id, course.id).await?;
        inertia::flash("toast", format!("Created {created} team(s) from course groups."))?;
        return Ok(redirect!(index, &course, &assessment));
    }

    if form.from_cohorts {
        let created = teams::create_from_cohorts(assessment.id, course.id).await?;
        inertia::flash("toast", format!("Created {created} team(s) from cohorts."))?;
        return Ok(redirect!(index, &course, &assessment));
    }

    let Some(name) = form.name.filter(|name| !name.trim().is_empty()) else {
        return Err(invalid("name", "Name the team."));
    };
    if form.user_ids.is_empty() {
        return Err(invalid("user_ids", "Choose at least one learner."));
    }
    teams::create_team(assessment.id, course.id, name.trim(), &form.user_ids, None).await?;

    inertia::flash("toast", "Team created.")?;
    Ok(redirect!(index, &course, &assessment))
}

pub async fn destroy_team(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment: Assessment,
    assessment_team: AssessmentTeam,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    ensure(assessment.course_id == course.id && assessment_team.assessment_id == assessment.id)?;

    assessment_team.delete().await?;

    inertia::flash("toast", "Team removed.")?;
    Ok(redirect!(index, &course, &assessment))
}
