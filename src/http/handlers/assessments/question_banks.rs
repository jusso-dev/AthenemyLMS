use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use super::course_assessments::course_summary;
use super::{authorize_manage, bank_is_available, ensure, invalid};
use crate::models::{Course, OrganizationMembership, QuestionBank, QuestionBankQuestion, User};

#[laravel::input(fills = QuestionBank)]
#[validate(authenticated)]
pub struct BankForm {
    #[validate(required, max_length(255))]
    pub title: String,
    #[validate(max_length(2000))]
    pub description: Option<String>,
    #[fill(skip)]
    #[serde(default)]
    pub shared: bool,
}

pub async fn index(Authenticated(user): Authenticated<User>, course: Course) -> laravel::Result<Page> {
    authorize_manage(&user, &course).await?;

    let mut available = QuestionBank::course_id.eq(course.id);
    if let Some(organization_id) = course.organization_id {
        available |= QuestionBank::organization_id.eq(organization_id);
    }
    let banks = QuestionBank::query()
        .filter(available)
        .with_count(QuestionBank::questions)
        .order_by(QuestionBank::title.asc())
        .get()
        .await?
        .into_iter()
        .map(|bank| {
            json!({
                "id": bank.id,
                "title": bank.title,
                "description": bank.description,
                "shared": bank.course_id.is_none(),
                "questions": bank.questions.count(),
            })
        })
        .collect::<Vec<_>>();

    Ok(inertia::render(
        "assessments/Banks",
        props! {
            course => course_summary(&course),
            banks,
            can_share => course.organization_id.is_some(),
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Valid(form): Valid<BankForm>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;

    let bank = if form.shared {
        let organization_id = shareable_organization(&user, &course).await?;
        create!(QuestionBank {
            organization_id,
            ..form
        })
        .await?
    } else {
        create!(QuestionBank {
            course_id: course.id,
            ..form
        })
        .await?
    };

    inertia::flash("toast", "Question bank created.")?;
    Ok(redirect!(show, &course, &bank))
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    course: Course,
    question_bank: QuestionBank,
) -> laravel::Result<Page> {
    authorize_manage(&user, &course).await?;
    ensure(bank_is_available(&question_bank, &course))?;

    let questions = QuestionBankQuestion::query()
        .filter(QuestionBankQuestion::question_bank_id.eq(question_bank.id))
        .filter(QuestionBankQuestion::superseded_at.is_null())
        .order_by(QuestionBankQuestion::id.asc())
        .get()
        .await?;

    Ok(inertia::render(
        "assessments/Bank",
        props! { course => course_summary(&course), bank => question_bank, questions },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    course: Course,
    mut question_bank: QuestionBank,
    Valid(form): Valid<BankForm>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    ensure(bank_is_available(&question_bank, &course))?;

    update!(question_bank { ..form }).await?;

    inertia::flash("toast", "Question bank saved.")?;
    Ok(redirect!(show, &course, &question_bank))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    course: Course,
    question_bank: QuestionBank,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    ensure(bank_is_available(&question_bank, &course))?;

    question_bank.delete().await?;

    inertia::flash("toast", "Question bank deleted.")?;
    Ok(redirect!(index, &course))
}

async fn shareable_organization(user: &User, course: &Course) -> laravel::Result<i64> {
    let Some(organization_id) = course.organization_id else {
        return Err(invalid("shared", "Only organization courses can share question banks."));
    };
    if !user.is_admin() && !OrganizationMembership::has_capability(organization_id, user.id, "courses.manage").await? {
        return Err(invalid("shared", "Only organization staff can share question banks."));
    }

    Ok(organization_id)
}
