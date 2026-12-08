use laravel::db;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;

use super::course_assessments;
use super::{authorize_manage, ensure, invalid};
use crate::models::{Assessment, AssessmentQuestion, Course, User};

#[laravel::input]
#[validate(authenticated)]
pub struct QuestionOrder {
    #[validate(required, max_items(500), distinct)]
    pub question_ids: Vec<i64>,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment: Assessment,
    Valid(form): Valid<QuestionOrder>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    ensure(assessment.course_id == course.id)?;

    let mut current = AssessmentQuestion::query()
        .filter(AssessmentQuestion::assessment_id.eq(assessment.id))
        .pluck(AssessmentQuestion::id)
        .await?;
    let mut submitted = form.question_ids.clone();
    current.sort_unstable();
    submitted.sort_unstable();
    if current != submitted {
        return Err(invalid(
            "question_ids",
            "List every question in this assessment exactly once.",
        ));
    }

    db::transaction(async |_| {
        for (position, id) in form.question_ids.iter().enumerate() {
            update!(AssessmentQuestion::query().filter(AssessmentQuestion::id.eq(*id)) {
                position: position as i32,
            })
            .await?;
        }
        Ok(())
    })
    .await?;

    inertia::flash("toast", "Question order saved.")?;
    Ok(redirect!(course_assessments::show, &course, &assessment))
}
