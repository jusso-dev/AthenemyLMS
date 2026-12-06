use laravel::event::{Event, listener};
use laravel::model::Created;
use serde_json::Value;

use crate::actions::{badges, competencies, learning_plans};
use crate::models::{Cohort, CohortMembership, Course, LearningEvent};

/// Learning events that can rate a competency or earn a badge.
const TRIGGERS: &[&str] = &[
    "course.completed",
    "lesson.completed",
    "assessment.graded",
    "certificate.issued",
    "member.joined",
    "enrollment.created",
];

pub struct RecognizeAchievements;

/// Rates linked competencies and awards newly earned badges after progress events. Every step is
/// idempotent, so a retried job or a replayed event never double-awards...
#[listener(queued, tries = 3, backoff = 30.seconds())]
impl RecognizeAchievements {
    fn should_queue(event: &Created<LearningEvent>) -> bool {
        TRIGGERS.contains(&event.model.kind.as_str()) && event.model.user_id.is_some()
    }

    async fn handle(event: Event<Created<LearningEvent>>) -> laravel::Result<()> {
        recognize(&event.model).await
    }
}

pub async fn recognize(event: &LearningEvent) -> laravel::Result<()> {
    let Some(user_id) = event.user_id else {
        return Ok(());
    };

    match (event.kind.as_str(), event.course_id) {
        ("course.completed", Some(course_id)) => competencies::course_completed(user_id, course_id).await?,
        ("lesson.completed", Some(course_id)) => {
            if let Some(lesson_id) = event.payload.pointer("/lesson/id").and_then(Value::as_i64) {
                competencies::lesson_completed(user_id, lesson_id, course_id).await?;
            }
        }
        ("assessment.graded", Some(course_id)) => {
            let passed = event.payload.pointer("/submission/passed").and_then(Value::as_bool) == Some(true);
            let assessment_id = event.payload.pointer("/assessment/id").and_then(Value::as_i64);
            let score = event
                .payload
                .pointer("/submission/score")
                .and_then(Value::as_i64)
                .unwrap_or(0) as i32;
            if let (true, Some(assessment_id)) = (passed, assessment_id) {
                competencies::assessment_passed(user_id, assessment_id, course_id, score).await?;
            }
        }
        _ => {}
    }

    learning_plans::sync_user_cohorts(user_id).await?;
    learning_plans::refresh_for_user(user_id).await?;
    badges::evaluate_user(user_id, event.organization_id).await?;

    Ok(())
}

pub struct RecognizeCohortMembership;

/// Joining a cohort can earn a cohort badge or pick up a cohort-linked learning plan.
#[listener(queued, tries = 3, backoff = 30.seconds())]
impl RecognizeCohortMembership {
    async fn handle(event: Event<Created<CohortMembership>>) -> laravel::Result<()> {
        let membership = &event.model;
        let organization_id = match Cohort::find(membership.cohort_id).await? {
            Some(cohort) => match cohort.organization_id {
                Some(id) => Some(id),
                None => Course::find(cohort.course_id)
                    .await?
                    .and_then(|course| course.organization_id),
            },
            None => return Ok(()),
        };

        learning_plans::sync_user_cohorts(membership.user_id).await?;
        badges::evaluate_user(membership.user_id, organization_id).await?;

        Ok(())
    }
}
