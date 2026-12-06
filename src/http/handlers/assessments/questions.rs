use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;

use super::course_assessments;
use super::{authorize_manage, ensure, invalid};
use crate::actions::assessments::questions::{Draft, Normalized, normalize};
use crate::models::{Assessment, AssessmentQuestion, Course, QuestionType, User};

#[laravel::input]
#[validate(authenticated)]
pub struct QuestionForm {
    #[serde(rename = "type")]
    pub kind: QuestionType,
    #[validate(required, max_length(5000))]
    pub prompt: String,
    #[serde(default)]
    #[validate(max_items(20), each(max_length(1000)))]
    pub options: Vec<Option<String>>,
    #[serde(default)]
    #[validate(max_items(20))]
    pub correct: Vec<i64>,
    #[serde(default)]
    #[validate(max_items(50), each(max_length(500)))]
    pub accepted_answers: Vec<Option<String>>,
    #[validate(max_length(5000))]
    pub explanation: Option<String>,
    #[validate(required, min_value(0), max_value(1000))]
    pub points: i32,
    #[serde(default)]
    #[validate(max_items(20), each(max_length(1000)))]
    pub stems: Vec<Option<String>>,
    pub numeric_answer: Option<f64>,
    pub tolerance: Option<f64>,
    #[serde(default)]
    #[validate(max_items(10))]
    pub units: Vec<UnitInput>,
    #[validate(min_value(0), max_value(100000))]
    pub min_words: Option<i32>,
    #[validate(min_value(0), max_value(100000))]
    pub max_words: Option<i32>,
}

#[laravel::input]
pub struct UnitInput {
    #[validate(max_length(20))]
    pub unit: Option<String>,
    pub multiplier: Option<f64>,
}

impl QuestionForm {
    pub(crate) fn normalized(&self) -> laravel::Result<Normalized> {
        normalize(self.kind, &self.draft()).map_err(|(field, message)| invalid(field, message))
    }

    pub(crate) fn draft(&self) -> Draft {
        Draft {
            kind: Some(self.kind),
            prompt: self.prompt.clone(),
            options: self.options.iter().flatten().cloned().collect(),
            correct: self.correct.clone(),
            accepted: self.accepted_answers.iter().flatten().cloned().collect(),
            stems: self.stems.iter().flatten().cloned().collect(),
            numeric_answer: self.numeric_answer,
            tolerance: self.tolerance,
            units: self
                .units
                .iter()
                .filter_map(|unit| Some((unit.unit.clone()?, unit.multiplier.unwrap_or(1.0))))
                .collect(),
            min_words: self.min_words,
            max_words: self.max_words,
        }
    }
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment: Assessment,
    Valid(form): Valid<QuestionForm>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    ensure(assessment.course_id == course.id)?;
    let normalized = form.normalized()?;

    let position = AssessmentQuestion::query()
        .filter(AssessmentQuestion::assessment_id.eq(assessment.id))
        .max(AssessmentQuestion::position)
        .await?
        .map_or(0, |max: i32| max + 1);

    create!(AssessmentQuestion {
        assessment_id: assessment.id,
        kind: form.kind,
        prompt: form.prompt,
        options: normalized.options,
        correct_answers: normalized.correct_answers,
        explanation: form.explanation,
        points: form.points,
        position,
    })
    .await?;

    inertia::flash("toast", "Question added.")?;
    Ok(redirect!(course_assessments::show, &course, &assessment))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment: Assessment,
    mut question: AssessmentQuestion,
    Valid(form): Valid<QuestionForm>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    ensure(assessment.course_id == course.id && question.assessment_id == assessment.id)?;
    let normalized = form.normalized()?;

    update!(question {
        kind: form.kind,
        prompt: form.prompt,
        options: normalized.options,
        correct_answers: normalized.correct_answers,
        explanation: form.explanation,
        points: form.points,
    })
    .await?;

    inertia::flash("toast", "Question saved.")?;
    Ok(redirect!(course_assessments::show, &course, &assessment))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment: Assessment,
    question: AssessmentQuestion,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    ensure(assessment.course_id == course.id && question.assessment_id == assessment.id)?;

    question.delete().await?;

    inertia::flash("toast", "Question removed.")?;
    Ok(redirect!(course_assessments::show, &course, &assessment))
}
