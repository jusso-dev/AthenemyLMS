use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;

use super::course_assessments;
use super::{authorize_manage, ensure};
use crate::models::{Assessment, Course, RubricCriterion, User};

#[laravel::input(fills = RubricCriterion)]
#[validate(authenticated)]
pub struct CriterionForm {
    #[validate(required, max_length(255))]
    pub title: String,
    #[validate(max_length(2000))]
    pub description: Option<String>,
    #[validate(required, min_value(1), max_value(1000))]
    pub points: i32,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment: Assessment,
    Valid(form): Valid<CriterionForm>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    ensure(assessment.course_id == course.id)?;

    let position = RubricCriterion::query()
        .filter(RubricCriterion::assessment_id.eq(assessment.id))
        .max(RubricCriterion::position)
        .await?
        .map_or(0, |max: i32| max + 1);

    create!(RubricCriterion {
        assessment_id: assessment.id,
        position,
        ..form
    })
    .await?;

    inertia::flash("toast", "Rubric criterion added.")?;
    Ok(redirect!(course_assessments::show, &course, &assessment))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment: Assessment,
    mut rubric_criterion: RubricCriterion,
    Valid(form): Valid<CriterionForm>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    ensure(assessment.course_id == course.id && rubric_criterion.assessment_id == assessment.id)?;

    update!(rubric_criterion { ..form }).await?;

    inertia::flash("toast", "Rubric criterion saved.")?;
    Ok(redirect!(course_assessments::show, &course, &assessment))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment: Assessment,
    rubric_criterion: RubricCriterion,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    ensure(assessment.course_id == course.id && rubric_criterion.assessment_id == assessment.id)?;

    rubric_criterion.delete().await?;

    inertia::flash("toast", "Rubric criterion removed.")?;
    Ok(redirect!(course_assessments::show, &course, &assessment))
}
