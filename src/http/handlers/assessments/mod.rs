//! Handlers for the `assessments` slice: authoring, attempts, grading, and gradebooks.

pub mod assessment_files;
pub mod assessment_overrides;
pub mod attempt_drafts;
pub mod attempt_submissions;
pub mod attempts;
pub mod bank_imports;
pub mod bank_questions;
pub mod bank_transfers;
pub mod course_assessments;
pub mod grade_categories;
pub mod grade_letters;
pub mod grade_overrides;
pub mod grade_scales;
pub mod gradebook;
pub mod gradebook_exports;
pub mod gradebook_reports;
pub mod grades;
pub mod grading;
pub mod learner_assessments;
pub mod question_banks;
pub mod question_order;
pub mod questions;
pub mod results;
pub mod rubric_criteria;
pub mod submission_files;
pub mod submission_workflows;

use laravel::prelude::*;
use laravel::validation::InvalidInput;

use crate::models::{Course, CoursePolicy, Enrollment, QuestionBank, User};

/// Course staff only. Everyone else gets a 404 so other tenants can't probe for courses.
pub(crate) async fn authorize_manage(user: &User, course: &Course) -> laravel::Result<()> {
    laravel::abort_if(!user.can(CoursePolicy::manage, course).await?, 404)
}

/// Enrolled learners, plus course staff previewing their own assessments.
pub(crate) async fn authorize_learner(user: &User, course: &Course) -> laravel::Result<()> {
    if Enrollment::has_access(user.id, course.id).await? {
        return Ok(());
    }

    authorize_manage(user, course).await
}

/// Restrict access for learners opening or attempting an assessment; staff are never restricted.
pub(crate) async fn authorize_activity(
    user: &User,
    course: &Course,
    assessment: &crate::models::Assessment,
) -> laravel::Result<crate::actions::activities::outline::Gate> {
    let grade_items = crate::actions::collaboration::grade_item_ids(course.id).await?;
    laravel::abort_if(grade_items.contains(&assessment.id), 404)?;
    crate::actions::activities::outline::authorize(user, course, "assessment", Some(assessment.id)).await
}

pub(crate) fn ensure(belongs: bool) -> laravel::Result<()> {
    laravel::abort_if(!belongs, 404)
}

/// Banks a course may use: its own, and its organization's shared banks.
pub(crate) fn bank_is_available(bank: &QuestionBank, course: &Course) -> bool {
    bank.course_id == Some(course.id)
        || (bank.organization_id.is_some() && bank.organization_id == course.organization_id)
}

pub(crate) fn invalid(field: &str, message: &str) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add(field, message);
    errors.into()
}
