use laravel::db;
use laravel::inertia;
use laravel::model::create;
use laravel::prelude::*;

use super::course_assessments;
use super::{authorize_manage, bank_is_available, ensure, invalid};
use crate::models::{Assessment, AssessmentQuestion, Course, QuestionBank, QuestionBankQuestion, User};

#[laravel::input]
#[validate(authenticated)]
pub struct BankImport {
    #[validate(required)]
    pub question_bank_id: i64,
    #[serde(default)]
    #[validate(max_items(500))]
    pub question_ids: Vec<i64>,
}

/// Copies bank questions into the assessment, so later bank edits never change graded attempts.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment: Assessment,
    Valid(form): Valid<BankImport>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    ensure(assessment.course_id == course.id)?;

    let bank = QuestionBank::find(form.question_bank_id).await?;
    let Some(bank) = bank.filter(|bank| bank_is_available(bank, &course)) else {
        return Err(invalid(
            "question_bank_id",
            "Choose a question bank available to this course.",
        ));
    };

    let mut query = QuestionBankQuestion::query()
        .filter(QuestionBankQuestion::question_bank_id.eq(bank.id))
        .filter(QuestionBankQuestion::superseded_at.is_null());
    if !form.question_ids.is_empty() {
        query = query.filter(QuestionBankQuestion::id.is_in(form.question_ids.clone()));
    }
    let sources = query.order_by(QuestionBankQuestion::id.asc()).get().await?;
    if sources.is_empty() {
        return Err(invalid("question_bank_id", "That bank has no questions to import."));
    }

    let start = AssessmentQuestion::query()
        .filter(AssessmentQuestion::assessment_id.eq(assessment.id))
        .max(AssessmentQuestion::position)
        .await?
        .map_or(0, |max: i32| max + 1);
    let imported = sources.len();

    db::transaction(async |_| {
        for (offset, source) in sources.into_iter().enumerate() {
            create!(AssessmentQuestion {
                assessment_id: assessment.id,
                kind: source.kind,
                prompt: source.prompt,
                options: source.options,
                correct_answers: source.correct_answers,
                explanation: source.explanation,
                points: source.points,
                position: start + offset as i32,
            })
            .await?;
        }
        Ok(())
    })
    .await?;

    inertia::flash("toast", format!("Imported {imported} question(s) from {}.", bank.title))?;
    Ok(redirect!(course_assessments::show, &course, &assessment))
}
