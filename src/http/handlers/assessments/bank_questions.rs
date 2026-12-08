use laravel::db;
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

/// Editing a bank question saves a new version and retires the old one, so attempts and
/// assessments that drew the old version keep exactly what learners saw.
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
    ensure(question_bank_question.superseded_at.is_none())?;
    let normalized = form.normalized()?;

    let family = question_bank_question.family();
    let next_version = question_bank_question.version + 1;
    let tags = question_bank_question.tags.clone();
    db::transaction(async |_| {
        update!(question_bank_question {
            superseded_at: laravel::now()
        })
        .await?;
        create!(QuestionBankQuestion {
            question_bank_id: question_bank.id,
            kind: form.kind,
            prompt: form.prompt,
            options: normalized.options,
            correct_answers: normalized.correct_answers,
            explanation: form.explanation,
            points: form.points,
            tags,
            version: next_version,
            family_id: family,
        })
        .await?;
        Ok(())
    })
    .await?;

    inertia::flash("toast", format!("Saved as version {next_version}."))?;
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
