//! Moodle XML and GIFT import/export for question banks, and the quiz statistics report.

use laravel::db;
use laravel::http::{Download, UploadedFile};
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use serde_json::json;

use super::course_assessments::course_summary;
use super::{authorize_manage, bank_is_available, ensure, invalid, question_banks};
use crate::actions::assessments::statistics;
use crate::models::{Assessment, Course, QuestionBank, QuestionBankQuestion, User};
use crate::support::question_formats::{self, Portable};

#[laravel::query]
pub struct ExportFormat {
    #[serde(default)]
    pub format: Option<String>,
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    course: Course,
    question_bank: QuestionBank,
    Query(query): Query<ExportFormat>,
) -> laravel::Result<Download> {
    authorize_manage(&user, &course).await?;
    ensure(bank_is_available(&question_bank, &course))?;

    let questions: Vec<Portable> = QuestionBankQuestion::query()
        .filter(QuestionBankQuestion::question_bank_id.eq(question_bank.id))
        .filter(QuestionBankQuestion::superseded_at.is_null())
        .order_by(QuestionBankQuestion::id.asc())
        .get()
        .await?
        .into_iter()
        .map(|question| Portable {
            kind: question.kind,
            name: None,
            prompt: question.prompt,
            options: question.options,
            correct_answers: question.correct_answers,
            explanation: question.explanation,
            points: question.points,
        })
        .collect();
    let slug = question_bank.title.slug();

    Ok(match query.format.as_deref() {
        Some("gift") => {
            let (gift, _) = question_formats::export_gift(&questions);
            Download::new(format!("{slug}.gift.txt"), gift).content_type("text/plain; charset=utf-8")
        }
        _ => Download::new(format!("{slug}.xml"), question_formats::export_moodle_xml(&questions))
            .content_type("application/xml; charset=utf-8"),
    })
}

#[laravel::input]
#[validate(authenticated)]
pub struct BankUpload {
    #[validate(required, extensions("xml", "txt", "gift"), max_kilobytes(5120))]
    pub file: UploadedFile,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    question_bank: QuestionBank,
    Valid(form): Valid<BankUpload>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    ensure(bank_is_available(&question_bank, &course))?;

    let bytes = form.file.bytes().await?;
    let text = String::from_utf8_lossy(&bytes);
    let text = text.trim_start_matches('\u{feff}');
    let imported = if text.trim_start().starts_with('<') {
        question_formats::import_moodle_xml(text).map_err(|message| invalid("file", &message))?
    } else {
        question_formats::import_gift(text)
    };
    if imported.questions.is_empty() {
        let reason = imported
            .skipped
            .first()
            .cloned()
            .unwrap_or_else(|| "no questions found".into());
        return Err(invalid("file", &format!("Nothing to import: {reason}")));
    }

    let count = imported.questions.len();
    db::transaction(async |_| {
        for question in imported.questions.iter().take(2000) {
            create!(QuestionBankQuestion {
                question_bank_id: question_bank.id,
                kind: question.kind,
                prompt: question.prompt.clone(),
                options: question.options.clone(),
                correct_answers: question.correct_answers.clone(),
                explanation: question.explanation.clone(),
                points: question.points,
                tags: json!([]),
            })
            .await?;
        }
        Ok(())
    })
    .await?;

    let skipped = imported.skipped.len();
    let message = if skipped == 0 {
        format!("Imported {count} question(s).")
    } else {
        format!(
            "Imported {count} question(s); skipped {skipped} ({}).",
            imported.skipped.join("; ")
        )
    };
    inertia::flash("toast", message)?;
    Ok(redirect!(question_banks::show, &course, &question_bank))
}

/// Facility, spread, and discrimination for each question on a quiz.
pub async fn statistics(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment: Assessment,
) -> laravel::Result<Page> {
    authorize_manage(&user, &course).await?;
    ensure(assessment.course_id == course.id)?;

    let report = statistics::for_assessment(&assessment).await?;

    Ok(inertia::render(
        "assessments/Statistics",
        props! {
            course => course_summary(&course),
            assessment => json!({ "id": assessment.id, "title": assessment.title, "type": assessment.kind }),
            report,
        },
    ))
}
