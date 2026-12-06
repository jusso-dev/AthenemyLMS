use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use super::questions::QuestionForm;
use super::{authorize_manage, bank_is_available, ensure, question_banks};
use crate::models::{Course, QuestionBank, QuestionBankQuestion, User};

pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    question_bank: QuestionBank,
    Valid(form): Valid<QuestionForm>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    ensure(bank_is_available(&question_bank, &course))?;
    let normalized = form.normalized()?;

    create!(QuestionBankQuestion {
        question_bank_id: question_bank.id,
        kind: form.kind,
        prompt: form.prompt,
        options: normalized.options,
        correct_answers: normalized.correct_answers,
        explanation: form.explanation,
        points: form.points,
        tags: json!([]),
    })
    .await?;

    inertia::flash("toast", "Question added to the bank.")?;
    Ok(redirect!(question_banks::show, &course, &question_bank))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    course: Course,
    question_bank: QuestionBank,
    mut question_bank_question: QuestionBankQuestion,
    Valid(form): Valid<QuestionForm>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    ensure(bank_is_available(&question_bank, &course))?;
    ensure(question_bank_question.question_bank_id == question_bank.id)?;
    let normalized = form.normalized()?;

    update!(question_bank_question {
        kind: form.kind,
        prompt: form.prompt,
        options: normalized.options,
        correct_answers: normalized.correct_answers,
        explanation: form.explanation,
        points: form.points,
    })
    .await?;

    inertia::flash("toast", "Bank question saved.")?;
    Ok(redirect!(question_banks::show, &course, &question_bank))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    course: Course,
    question_bank: QuestionBank,
    question_bank_question: QuestionBankQuestion,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    ensure(bank_is_available(&question_bank, &course))?;
    ensure(question_bank_question.question_bank_id == question_bank.id)?;

    question_bank_question.delete().await?;

    inertia::flash("toast", "Bank question removed.")?;
    Ok(redirect!(question_banks::show, &course, &question_bank))
}
