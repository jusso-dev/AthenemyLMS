//! Custom grading scales and outcomes for a course (shared with the organisation when asked).

use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use super::course_assessments::course_summary;
use super::{authorize_manage, ensure, invalid};
use crate::models::{
    Assessment, AssessmentOutcome, Course, GradeOutcome, GradeScale, OrganizationMembership, OutcomeRating, User,
};

#[laravel::input]
#[validate(authenticated)]
pub struct ScaleForm {
    #[validate(required, max_length(120))]
    pub name: String,
    #[validate(required, min_items(2), max_items(20), each(required, max_length(60)))]
    pub items: Vec<String>,
    #[serde(default)]
    pub shared: bool,
}

#[laravel::input]
#[validate(authenticated)]
pub struct OutcomeForm {
    #[validate(required, max_length(100))]
    pub short_name: String,
    #[validate(required, max_length(255))]
    pub full_name: String,
    #[validate(required)]
    pub scale_id: i64,
    #[serde(default)]
    pub shared: bool,
}

pub async fn index(Authenticated(user): Authenticated<User>, course: Course) -> laravel::Result<Page> {
    authorize_manage(&user, &course).await?;

    Ok(inertia::render(
        "assessments/Scales",
        props! {
            course => course_summary(&course),
            scales => available_scales(&course).await?.iter().map(|scale| json!({
                "id": scale.id,
                "name": scale.name,
                "items": scale.labels(),
                "shared": scale.course_id.is_none(),
            })).collect::<Vec<_>>(),
            outcomes => available_outcomes(&course).await?,
            can_share => course.organization_id.is_some(),
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Valid(form): Valid<ScaleForm>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    let items: Vec<String> = form.items.iter().map(|item| item.trim().to_owned()).collect();
    let (organization_id, course_id) = owner(&user, &course, form.shared).await?;

    create!(GradeScale {
        organization_id,
        course_id,
        name: form.name.trim(),
        items: json!(items),
    })
    .await?;

    inertia::flash("toast", "Scale created.")?;
    Ok(redirect!(index, &course))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    course: Course,
    mut grade_scale: GradeScale,
    Valid(form): Valid<ScaleForm>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    ensure(scale_available(&grade_scale, &course))?;
    let items: Vec<String> = form.items.iter().map(|item| item.trim().to_owned()).collect();
    if items.len() != grade_scale.labels().len() && in_use(grade_scale.id).await? {
        return Err(invalid(
            "items",
            "This scale is already used for grading. Rename items, but keep the same number of them.",
        ));
    }

    update!(grade_scale {
        name: form.name.trim(),
        items: json!(items),
    })
    .await?;

    inertia::flash("toast", "Scale saved.")?;
    Ok(redirect!(index, &course))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    course: Course,
    grade_scale: GradeScale,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    ensure(scale_available(&grade_scale, &course))?;
    if in_use(grade_scale.id).await? {
        return Err(invalid(
            "scale",
            "This scale is in use. Remove it from assessments and outcomes first.",
        ));
    }

    grade_scale.delete().await?;

    inertia::flash("toast", "Scale deleted.")?;
    Ok(redirect!(index, &course))
}

pub async fn store_outcome(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Valid(form): Valid<OutcomeForm>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    let scale = GradeScale::find(form.scale_id).await?;
    if scale.is_none_or(|scale| !scale_available(&scale, &course)) {
        return Err(invalid("scale_id", "Choose a scale available to this course."));
    }
    let (organization_id, course_id) = owner(&user, &course, form.shared).await?;

    create!(GradeOutcome {
        organization_id,
        course_id,
        short_name: form.short_name.trim(),
        full_name: form.full_name.trim(),
        scale_id: form.scale_id,
    })
    .await?;

    inertia::flash("toast", "Outcome created.")?;
    Ok(redirect!(index, &course))
}

pub async fn destroy_outcome(
    Authenticated(user): Authenticated<User>,
    course: Course,
    grade_outcome: GradeOutcome,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    ensure(outcome_available(&grade_outcome, &course))?;

    grade_outcome.delete().await?;

    inertia::flash("toast", "Outcome deleted.")?;
    Ok(redirect!(index, &course))
}

#[laravel::input]
#[validate(authenticated)]
pub struct OutcomeLinks {
    #[serde(default)]
    #[validate(max_items(50))]
    pub outcome_ids: Vec<i64>,
}

/// Chooses which outcomes an assessment is graded against.
pub async fn update_links(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment: Assessment,
    Valid(form): Valid<OutcomeLinks>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    ensure(assessment.course_id == course.id)?;

    let allowed: Vec<i64> = available_outcome_models(&course).await?.iter().map(|o| o.id).collect();
    AssessmentOutcome::query()
        .filter(AssessmentOutcome::assessment_id.eq(assessment.id))
        .delete()
        .await?;
    for outcome_id in form.outcome_ids.iter().filter(|id| allowed.contains(id)) {
        create!(AssessmentOutcome {
            assessment_id: assessment.id,
            outcome_id: *outcome_id,
        })
        .await?;
    }

    inertia::flash("toast", "Outcomes saved.")?;
    Ok(Redirect::back())
}

#[laravel::input]
#[validate(authenticated)]
pub struct RatingForm {
    #[validate(required)]
    pub user_id: i64,
    #[validate(required)]
    pub outcome_id: i64,
    #[validate(required, min_value(0), max_value(100))]
    pub scale_value: i32,
}

/// Rates one learner against one outcome on an assessment.
pub async fn rate(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment: Assessment,
    Valid(form): Valid<RatingForm>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    ensure(assessment.course_id == course.id)?;
    let linked = AssessmentOutcome::query()
        .filter(AssessmentOutcome::assessment_id.eq(assessment.id) & AssessmentOutcome::outcome_id.eq(form.outcome_id))
        .exists()
        .await?;
    if !linked {
        return Err(invalid("outcome_id", "That outcome isn't used on this assessment."));
    }
    let outcome = GradeOutcome::find_or_fail(form.outcome_id).await?;
    let scale = GradeScale::find_or_fail(outcome.scale_id).await?;
    if form.scale_value as usize >= scale.labels().len() {
        return Err(invalid("scale_value", "Choose a value on the outcome's scale."));
    }

    let existing = OutcomeRating::query()
        .filter(OutcomeRating::assessment_id.eq(assessment.id) & OutcomeRating::outcome_id.eq(outcome.id))
        .filter(OutcomeRating::user_id.eq(form.user_id))
        .first()
        .await?;
    match existing {
        Some(mut rating) => {
            update!(rating {
                scale_value: form.scale_value,
                rated_by_id: user.id,
            })
            .await?;
        }
        None => {
            create!(OutcomeRating {
                assessment_id: assessment.id,
                outcome_id: outcome.id,
                user_id: form.user_id,
                scale_value: form.scale_value,
                rated_by_id: user.id,
            })
            .await?;
        }
    }

    inertia::flash("toast", "Outcome rated.")?;
    Ok(Redirect::back())
}

pub(crate) async fn available_scales(course: &Course) -> laravel::Result<Vec<GradeScale>> {
    let mut available = GradeScale::course_id.eq(course.id);
    if let Some(organization_id) = course.organization_id {
        available |= GradeScale::organization_id.eq(organization_id) & GradeScale::course_id.is_null();
    }
    GradeScale::query()
        .filter(available)
        .order_by(GradeScale::name.asc())
        .get()
        .await
}

async fn available_outcome_models(course: &Course) -> laravel::Result<Vec<GradeOutcome>> {
    let mut available = GradeOutcome::course_id.eq(course.id);
    if let Some(organization_id) = course.organization_id {
        available |= GradeOutcome::organization_id.eq(organization_id) & GradeOutcome::course_id.is_null();
    }
    GradeOutcome::query()
        .filter(available)
        .order_by(GradeOutcome::short_name.asc())
        .get()
        .await
}

pub(crate) async fn available_outcomes(course: &Course) -> laravel::Result<Vec<serde_json::Value>> {
    let outcomes = available_outcome_models(course).await?;
    let scale_ids: Vec<i64> = outcomes.iter().map(|outcome| outcome.scale_id).collect();
    let scales = GradeScale::query()
        .filter(GradeScale::id.is_in(scale_ids))
        .get()
        .await?;

    Ok(outcomes
        .iter()
        .map(|outcome| {
            let scale = scales.iter().find(|scale| scale.id == outcome.scale_id);
            json!({
                "id": outcome.id,
                "short_name": outcome.short_name,
                "full_name": outcome.full_name,
                "scale_id": outcome.scale_id,
                "scale": scale.map(GradeScale::labels),
                "shared": outcome.course_id.is_none(),
            })
        })
        .collect())
}

pub(crate) fn scale_available(scale: &GradeScale, course: &Course) -> bool {
    scale.course_id == Some(course.id)
        || (scale.course_id.is_none()
            && scale.organization_id.is_some()
            && scale.organization_id == course.organization_id)
}

fn outcome_available(outcome: &GradeOutcome, course: &Course) -> bool {
    outcome.course_id == Some(course.id)
        || (outcome.course_id.is_none()
            && outcome.organization_id.is_some()
            && outcome.organization_id == course.organization_id)
}

async fn in_use(scale_id: i64) -> laravel::Result<bool> {
    Ok(Assessment::query()
        .filter(Assessment::scale_id.eq(scale_id))
        .exists()
        .await?
        || GradeOutcome::query()
            .filter(GradeOutcome::scale_id.eq(scale_id))
            .exists()
            .await?)
}

/// Course-only by default; organisation-wide when sharing and the user may manage courses there.
async fn owner(user: &User, course: &Course, shared: bool) -> laravel::Result<(Option<i64>, Option<i64>)> {
    if !shared {
        return Ok((course.organization_id, Some(course.id)));
    }
    let Some(organization_id) = course.organization_id else {
        return Err(invalid(
            "shared",
            "Only organisation courses can share scales and outcomes.",
        ));
    };
    if !user.is_admin() && !OrganizationMembership::has_capability(organization_id, user.id, "courses.manage").await? {
        return Err(invalid(
            "shared",
            "Only organisation staff can share scales and outcomes.",
        ));
    }
    Ok((Some(organization_id), None))
}
