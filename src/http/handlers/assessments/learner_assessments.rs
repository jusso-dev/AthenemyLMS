use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use super::{authorize_activity, authorize_learner, ensure};
use crate::actions::assessments::{attempts, overrides, review, teams};
use crate::models::{Assessment, AssessmentSubmission, Course, User};

/// The intro page: rules, attempts remaining, the open attempt to resume, and past results.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment: Assessment,
) -> laravel::Result<Page> {
    authorize_learner(&user, &course).await?;
    ensure(assessment.course_id == course.id)?;
    let gate = authorize_activity(&user, &course, &assessment).await?;
    crate::actions::activities::outline::visited(&user, &course, &gate).await?;

    attempts::finalize_expired(&course, &assessment, &user).await?;

    let rules = overrides::effective(&assessment, user.id).await?;
    let personal = overrides::for_learner(&assessment, user.id).await?;
    let preview = attempts::is_preview_for(&user, &course).await?;
    let used = attempts::attempts_used(assessment.id, user.id).await?;
    let open = attempts::open_attempt(assessment.id, user.id).await?;
    let blocked = match open {
        Some(_) => None,
        None if preview => None,
        None => match attempts::blocked_from_starting(&personal, used) {
            Some(blocked) => Some(blocked.message()),
            None => attempts::blocked_by_history(&personal, user.id)
                .await?
                .map(|blocked| blocked.message()),
        },
    };
    let team = if assessment.team_submission {
        teams::team_for(assessment.id, user.id)
            .await?
            .map(|team| json!({ "name": team.name, "members": team.member_ids.len() }))
    } else {
        None
    };

    let history: Vec<serde_json::Value> = AssessmentSubmission::query()
        .filter(AssessmentSubmission::assessment_id.eq(assessment.id) & AssessmentSubmission::user_id.eq(user.id))
        .order_by(AssessmentSubmission::attempt_number.desc())
        .get()
        .await?
        .iter()
        .map(|submission| summary(&assessment, submission))
        .collect();

    Ok(inertia::render(
        "assessments/Intro",
        props! {
            course => json!({ "id": course.id, "title": course.title, "slug": course.slug }),
            assessment => json!({
                "id": assessment.id,
                "title": assessment.title,
                "description": assessment.description,
                "type": assessment.kind,
                "passing_score": assessment.passing_score,
                "max_attempts": rules.max_attempts,
                "time_limit_minutes": rules.time_limit_minutes,
                "opens_at": assessment.opens_at,
                "closes_at": rules.closes_at,
                "due_at": rules.due_at,
                "feedback_mode": assessment.feedback_mode,
                "grading_method": assessment.grading_method,
                "late_penalty_per_day": assessment.late_penalty_per_day,
                "word_limit": assessment.word_limit,
                "team_submission": assessment.team_submission,
                "reopen_method": assessment.reopen_method,
                "has_override": rules.overridden,
            }),
            team,
            attempts_used => used,
            open_attempt => open.map(|attempt| json!({
                "id": attempt.id,
                "attempt_number": attempt.attempt_number,
                "deadline_at": attempts::effective_deadline(&assessment, &attempt),
            })),
            blocked,
            history,
            preview,
        },
    ))
}

/// A past submission as the learner may see it, hiding the score until feedback is released.
pub(crate) fn summary(assessment: &Assessment, submission: &AssessmentSubmission) -> serde_json::Value {
    let visible = review::for_submission(assessment, submission, assessment.closes_at).marks;

    json!({
        "id": submission.id,
        "attempt_number": submission.attempt_number,
        "status": submission.status,
        "submitted_at": submission.created_at,
        "result_visible": visible,
        "score": visible.then_some(submission.score),
        "passed": visible.then_some(submission.passed),
    })
}
