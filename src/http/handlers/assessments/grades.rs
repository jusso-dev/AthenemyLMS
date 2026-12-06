use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use super::authorize_learner;
use crate::actions::assessments::gradebook::{self, Learners, Weighting};
use crate::actions::assessments::scoring;
use crate::models::{Assessment, Course, Enrollment, EnrollmentStatus, User};

/// The learner's grades across every course they're enrolled in.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let enrollments = Enrollment::query()
        .filter(Enrollment::user_id.eq(user.id))
        .filter(Enrollment::status.is_in([EnrollmentStatus::Active, EnrollmentStatus::Completed]))
        .with(Enrollment::course)
        .latest(Enrollment::updated_at)
        .get()
        .await?;

    let mut courses = Vec::with_capacity(enrollments.len());
    for enrollment in &enrollments {
        let course: &Course = &enrollment.course;
        let (items, overall, completion) = learner_breakdown(course, &user).await?;
        let graded = items.iter().filter(|item| item["score"].is_number()).count();
        courses.push(json!({
            "id": course.id,
            "title": course.title,
            "slug": course.slug,
            "completion": completion,
            "overall": overall,
            "graded": graded,
            "total": items.len(),
        }));
    }

    Ok(inertia::render("assessments/Grades", props! { courses }))
}

/// One course's grade breakdown for the learner.
pub async fn show(Authenticated(user): Authenticated<User>, course: Course) -> laravel::Result<Page> {
    authorize_learner(&user, &course).await?;

    let (items, overall, completion) = learner_breakdown(&course, &user).await?;

    Ok(inertia::render(
        "assessments/CourseGrades",
        props! {
            course => json!({ "id": course.id, "title": course.title, "slug": course.slug }),
            items,
            overall,
            completion,
        },
    ))
}

/// Hides any score whose feedback policy hasn't released it, and leaves it out of the overall
/// grade so the learner can't infer it...
async fn learner_breakdown(course: &Course, user: &User) -> laravel::Result<(Vec<Value>, Option<i32>, u8)> {
    let book = gradebook::for_course(course, Weighting::Equal, Learners::Only(user.id)).await?;
    let Some(row) = book.rows.into_iter().next() else {
        return Ok((Vec::new(), None, 0));
    };

    let assessments = Assessment::query()
        .filter(Assessment::id.is_in(book.columns.iter().map(|column| column.id).collect::<Vec<_>>()))
        .get()
        .await?;

    let mut items = Vec::with_capacity(book.columns.len());
    let mut hidden_any = false;
    for (column, cell) in book.columns.iter().zip(&row.cells) {
        let Some(assessment) = assessments.iter().find(|assessment| assessment.id == column.id) else {
            continue;
        };
        let hidden_until = assessment
            .grades_hidden_until
            .is_some_and(|until| laravel::now().timestamp() < until);
        let visible = !hidden_until
            && (cell.overridden
                || (assessment.review_options.is_some()
                    || scoring::can_show_result(assessment.feedback_mode, cell.passed, assessment.closes_at)));
        hidden_any |= cell.score.is_some() && !visible;
        items.push(json!({
            "id": column.id,
            "title": column.title,
            "type": column.kind,
            "required": column.required,
            "passing_score": column.passing_score,
            "attempts": cell.attempts,
            "pending": cell.pending,
            "score": if visible { cell.score } else { None },
            "scale_label": if visible { cell.scale_label.clone() } else { None },
            "awaiting_release": cell.unreleased,
            "passed": if visible && cell.score.is_some() { Some(cell.passed) } else { None },
            "released": visible,
        }));
    }

    Ok((items, if hidden_any { None } else { row.overall }, row.completion))
}
