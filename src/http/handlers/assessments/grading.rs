use std::collections::BTreeMap;

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use super::course_assessments::course_summary;
use super::{authorize_manage, ensure};
use crate::actions::assessments::{attempts, grading};
use crate::models::{
    Assessment, AssessmentAttempt, AssessmentSubmission, Course, RubricCriterion, SubmissionStatus, User,
};

const PER_PAGE: u64 = 50;

#[laravel::query]
pub struct QueueFilters {
    #[serde(default)]
    pub all: bool,
}

#[laravel::input]
#[validate(authenticated)]
pub struct GradeForm {
    #[validate(min_value(0), max_value(100))]
    pub score: Option<i32>,
    #[serde(default)]
    pub rubric_scores: BTreeMap<i64, i32>,
    #[serde(default)]
    pub question_scores: BTreeMap<i64, i32>,
    #[validate(max_length(20000))]
    pub feedback: Option<String>,
    #[serde(default)]
    pub returned: bool,
}

/// The grading queue: submissions awaiting a teacher, oldest first so nobody waits longest.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Query(filters): Query<QueueFilters>,
) -> laravel::Result<Page> {
    authorize_manage(&user, &course).await?;

    let assessments = Assessment::query()
        .filter(Assessment::course_id.eq(course.id))
        .get()
        .await?;
    let mut query = AssessmentSubmission::query()
        .filter(AssessmentSubmission::assessment_id.is_in(assessments.keys()))
        .filter(AssessmentSubmission::is_preview.eq(false));
    if !filters.all {
        query = query.filter(AssessmentSubmission::status.eq(SubmissionStatus::Submitted));
    }
    let rows = query
        .with((AssessmentSubmission::user, AssessmentSubmission::assessment))
        .order_by(AssessmentSubmission::created_at.asc())
        .order_by(AssessmentSubmission::id.asc())
        .paginate(PER_PAGE)
        .await?
        .with_query_string()
        .map(|submission| {
            json!({
                "id": submission.id,
                "learner": { "id": submission.user.id, "name": submission.user.name, "email": submission.user.email },
                "assessment": { "id": submission.assessment.id, "title": submission.assessment.title, "type": submission.assessment.kind },
                "attempt_number": submission.attempt_number,
                "status": submission.status,
                "score": submission.score,
                "submitted_at": submission.created_at,
            })
        });

    Ok(inertia::render(
        "assessments/GradingQueue",
        props! { course => course_summary(&course), submissions => rows, showing_all => filters.all },
    ))
}

pub async fn edit(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment_submission: AssessmentSubmission,
) -> laravel::Result<Page> {
    let submission = assessment_submission;
    authorize_manage(&user, &course).await?;
    let assessment = Assessment::find_or_fail(submission.assessment_id).await?;
    ensure(assessment.course_id == course.id)?;

    let learner = User::find_or_fail(submission.user_id).await?;
    let questions = match submission.attempt_id {
        Some(id) => match AssessmentAttempt::find(id).await? {
            Some(attempt) => attempts::questions_for(&attempt).await?,
            None => Vec::new(),
        },
        None => Vec::new(),
    };
    let review: Vec<Value> = questions
        .iter()
        .map(|question| {
            let key = question.id.to_string();
            json!({
                "id": question.id,
                "type": question.kind,
                "prompt": question.prompt,
                "options": question.options,
                "correct_answers": question.correct_answers,
                "points": question.points,
                "answer": submission.answers.get(&key),
                "earned": submission.question_scores.get(&key),
            })
        })
        .collect();
    let rubric = RubricCriterion::query()
        .filter(RubricCriterion::assessment_id.eq(assessment.id))
        .order_by(RubricCriterion::position.asc())
        .get()
        .await?;

    Ok(inertia::render(
        "assessments/Grade",
        props! {
            course => course_summary(&course),
            assessment => json!({
                "id": assessment.id,
                "title": assessment.title,
                "type": assessment.kind,
                "passing_score": assessment.passing_score,
            }),
            learner => json!({ "id": learner.id, "name": learner.name, "email": learner.email }),
            submission => json!({
                "id": submission.id,
                "attempt_number": submission.attempt_number,
                "status": submission.status,
                "score": submission.score,
                "feedback": submission.feedback,
                "response_text": submission.response_text,
                "has_file": submission.file_url.is_some(),
                "rubric_scores": submission.rubric_scores,
                "submitted_at": submission.created_at,
            }),
            review,
            rubric,
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment_submission: AssessmentSubmission,
    Valid(form): Valid<GradeForm>,
) -> laravel::Result<Redirect> {
    let submission = assessment_submission;
    authorize_manage(&user, &course).await?;
    let assessment = Assessment::find_or_fail(submission.assessment_id).await?;
    ensure(assessment.course_id == course.id)?;

    grading::grade(
        &course,
        &assessment,
        submission,
        &user,
        grading::Grade {
            score: form.score,
            rubric_scores: form.rubric_scores,
            question_scores: form.question_scores,
            feedback: form.feedback,
            returned: form.returned,
        },
    )
    .await?;

    inertia::flash("toast", "Grade saved.")?;
    Ok(redirect!(index, &course))
}
