use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::json;

use super::{authorize_manage, bank_is_available, ensure, invalid};
use crate::actions::assessments::questions::AuthoredQuestion;
use crate::models::{
    Assessment, AssessmentQuestion, AssessmentSubmission, AssessmentType, Course, CourseSection, FeedbackMode,
    GradeCategory, GradingMethod, QuestionBank, RubricCriterion, SubmissionStatus, User,
};

#[laravel::input(fills = Assessment)]
#[validate(authenticated)]
pub struct AssessmentForm {
    #[validate(required, max_length(255))]
    pub title: String,
    #[validate(max_length(10000))]
    pub description: Option<String>,
    #[serde(rename = "type")]
    pub kind: AssessmentType,
    #[validate(min_value(0), max_value(100))]
    pub passing_score: i32,
    #[serde(default)]
    pub required_for_completion: bool,
    #[validate(min_value(1), max_value(100))]
    pub max_attempts: Option<i32>,
    #[validate(min_value(1), max_value(1440))]
    pub time_limit_minutes: Option<i32>,
    pub feedback_mode: FeedbackMode,
    pub grading_method: GradingMethod,
    #[serde(default)]
    pub shuffle_questions: bool,
    #[validate(min_value(1), max_value(500))]
    pub random_question_count: Option<i32>,
    #[validate(label = "opening time")]
    pub opens_at: Option<Timestamp>,
    #[validate(label = "closing time")]
    pub closes_at: Option<Timestamp>,
    pub section_id: Option<i64>,
    pub question_bank_id: Option<i64>,
    pub grade_category_id: Option<i64>,
    #[validate(min_value(0))]
    #[serde(default)]
    pub position: i32,
}

#[derive(Serialize)]
struct AssessmentRow {
    #[serde(flatten)]
    assessment: Assessment,
    questions: u64,
    submissions: u64,
    awaiting_grading: u64,
}

pub async fn index(Authenticated(user): Authenticated<User>, course: Course) -> laravel::Result<Page> {
    authorize_manage(&user, &course).await?;

    let assessments = Assessment::query()
        .filter(Assessment::course_id.eq(course.id))
        .order_by(Assessment::position.asc())
        .order_by(Assessment::id.asc())
        .get()
        .await?;

    let mut rows = Vec::with_capacity(assessments.len());
    for assessment in assessments {
        let submissions = AssessmentSubmission::query().filter(AssessmentSubmission::assessment_id.eq(assessment.id));
        rows.push(AssessmentRow {
            questions: AssessmentQuestion::query()
                .filter(AssessmentQuestion::assessment_id.eq(assessment.id))
                .count()
                .await?,
            submissions: submissions.clone().count().await?,
            awaiting_grading: submissions
                .filter(AssessmentSubmission::status.eq(SubmissionStatus::Submitted))
                .count()
                .await?,
            assessment,
        });
    }

    Ok(inertia::render(
        "assessments/Index",
        props! { course => course_summary(&course), assessments => rows },
    ))
}

pub async fn create(Authenticated(user): Authenticated<User>, course: Course) -> laravel::Result<Page> {
    authorize_manage(&user, &course).await?;

    Ok(inertia::render(
        "assessments/Form",
        props! {
            course => course_summary(&course),
            assessment => None::<Assessment>,
            sections => sections(&course).await?,
            banks => banks(&course).await?,
            grade_categories => grade_categories(&course).await?,
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Valid(form): Valid<AssessmentForm>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    check_references(&course, &form).await?;

    let assessment = create!(Assessment {
        course_id: course.id,
        ..form
    })
    .await?;

    inertia::flash("toast", "Assessment created. Add some questions next.")?;
    Ok(redirect!(show, &course, &assessment))
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment: Assessment,
) -> laravel::Result<Page> {
    authorize_manage(&user, &course).await?;
    ensure(assessment.course_id == course.id)?;

    let questions: Vec<AuthoredQuestion> = AssessmentQuestion::query()
        .filter(AssessmentQuestion::assessment_id.eq(assessment.id))
        .order_by(AssessmentQuestion::position.asc())
        .order_by(AssessmentQuestion::id.asc())
        .get()
        .await?
        .iter()
        .map(AuthoredQuestion::from)
        .collect();
    let rubric = RubricCriterion::query()
        .filter(RubricCriterion::assessment_id.eq(assessment.id))
        .order_by(RubricCriterion::position.asc())
        .order_by(RubricCriterion::id.asc())
        .get()
        .await?;
    let awaiting_grading = AssessmentSubmission::query()
        .filter(AssessmentSubmission::assessment_id.eq(assessment.id))
        .filter(AssessmentSubmission::status.eq(SubmissionStatus::Submitted))
        .count()
        .await?;

    Ok(inertia::render(
        "assessments/Show",
        props! {
            course => course_summary(&course),
            assessment,
            questions,
            rubric,
            awaiting_grading,
            banks => banks(&course).await?,
        },
    ))
}

pub async fn edit(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment: Assessment,
) -> laravel::Result<Page> {
    authorize_manage(&user, &course).await?;
    ensure(assessment.course_id == course.id)?;

    Ok(inertia::render(
        "assessments/Form",
        props! {
            course => course_summary(&course),
            assessment,
            sections => sections(&course).await?,
            banks => banks(&course).await?,
            grade_categories => grade_categories(&course).await?,
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    course: Course,
    mut assessment: Assessment,
    Valid(form): Valid<AssessmentForm>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    ensure(assessment.course_id == course.id)?;
    check_references(&course, &form).await?;

    update!(assessment { ..form }).await?;

    inertia::flash("toast", "Assessment saved.")?;
    Ok(redirect!(show, &course, &assessment))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment: Assessment,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    ensure(assessment.course_id == course.id)?;

    assessment.delete().await?;

    inertia::flash("toast", "Assessment deleted.")?;
    Ok(redirect!(index, &course))
}

pub(crate) fn course_summary(course: &Course) -> serde_json::Value {
    json!({ "id": course.id, "title": course.title, "slug": course.slug })
}

async fn check_references(course: &Course, form: &AssessmentForm) -> laravel::Result<()> {
    if let (Some(opens_at), Some(closes_at)) = (form.opens_at, form.closes_at)
        && closes_at <= opens_at
    {
        return Err(invalid("closes_at", "The closing time must be after the opening time."));
    }
    if form.feedback_mode == FeedbackMode::AfterClose && form.closes_at.is_none() {
        return Err(invalid(
            "closes_at",
            "Choose a closing time to release feedback after close.",
        ));
    }
    if let Some(section_id) = form.section_id {
        let section = CourseSection::find(section_id).await?;
        if section.is_none_or(|section| section.course_id != course.id) {
            return Err(invalid("section_id", "Choose a section from this course."));
        }
    }
    if let Some(category_id) = form.grade_category_id {
        let category = GradeCategory::find(category_id).await?;
        if category.is_none_or(|category| category.course_id != course.id) {
            return Err(invalid(
                "grade_category_id",
                "Choose a grade category from this course.",
            ));
        }
    }
    if let Some(bank_id) = form.question_bank_id {
        let bank = QuestionBank::find(bank_id).await?;
        if bank.is_none_or(|bank| !bank_is_available(&bank, course)) {
            return Err(invalid(
                "question_bank_id",
                "Choose a question bank available to this course.",
            ));
        }
    }

    Ok(())
}

async fn sections(course: &Course) -> laravel::Result<Vec<serde_json::Value>> {
    Ok(CourseSection::query()
        .filter(CourseSection::course_id.eq(course.id))
        .order_by(CourseSection::position.asc())
        .get()
        .await?
        .into_iter()
        .map(|section| json!({ "id": section.id, "title": section.title }))
        .collect())
}

async fn grade_categories(course: &Course) -> laravel::Result<Vec<serde_json::Value>> {
    Ok(GradeCategory::query()
        .filter(GradeCategory::course_id.eq(course.id))
        .order_by(GradeCategory::position.asc())
        .order_by(GradeCategory::id.asc())
        .get()
        .await?
        .into_iter()
        .map(|category| json!({ "id": category.id, "name": category.name, "weight": category.weight }))
        .collect())
}

pub(crate) async fn banks(course: &Course) -> laravel::Result<Vec<serde_json::Value>> {
    let mut available = QuestionBank::course_id.eq(course.id);
    if let Some(organization_id) = course.organization_id {
        available |= QuestionBank::organization_id.eq(organization_id);
    }

    Ok(QuestionBank::query()
        .filter(available)
        .order_by(QuestionBank::title.asc())
        .get()
        .await?
        .into_iter()
        .map(|bank| json!({ "id": bank.id, "title": bank.title, "shared": bank.course_id.is_none() }))
        .collect())
}
