use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};

use super::{after_graded, questions, record_event, scoring};
use crate::models::{
    Assessment, AssessmentAttempt, AssessmentQuestion, AssessmentSubmission, AssessmentType, Course, Enrollment,
    SubmissionStatus, User,
};

/// Seconds after the deadline a submission still counts, covering ordinary network latency.
pub const GRACE_SECONDS: i64 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocked {
    NotOpen,
    Closed,
    Exhausted,
    NoQuestions,
}

impl Blocked {
    pub fn message(self) -> &'static str {
        match self {
            Self::NotOpen => "This assessment hasn't opened yet.",
            Self::Closed => "This assessment is closed.",
            Self::Exhausted => "You have used all of your attempts.",
            Self::NoQuestions => "This assessment has no questions yet.",
        }
    }
}

/// The work a learner hands in. Expired attempts ignore it and grade their autosaved answers.
#[derive(Default)]
pub struct Work {
    pub answers: Value,
    pub response_text: Option<String>,
    pub file_url: Option<String>,
}

pub fn now() -> Timestamp {
    laravel::now().timestamp()
}

/// The attempt's deadline, pulled in if the teacher has since moved the closing time earlier.
pub fn effective_deadline(assessment: &Assessment, attempt: &AssessmentAttempt) -> Option<Timestamp> {
    match (attempt.deadline_at, assessment.closes_at) {
        (Some(deadline), Some(closes_at)) => Some(deadline.min(closes_at)),
        (deadline, closes_at) => deadline.or(closes_at),
    }
}

pub fn is_expired(assessment: &Assessment, attempt: &AssessmentAttempt) -> bool {
    effective_deadline(assessment, attempt).is_some_and(|deadline| now() > deadline + GRACE_SECONDS.seconds())
}

pub fn deadline_for(assessment: &Assessment, started_at: Timestamp) -> Option<Timestamp> {
    let timed = assessment
        .time_limit_minutes
        .filter(|minutes| *minutes > 0)
        .map(|minutes| started_at + i64::from(minutes).minutes());

    match (timed, assessment.closes_at) {
        (Some(timed), Some(closes_at)) => Some(timed.min(closes_at)),
        (timed, closes_at) => timed.or(closes_at),
    }
}

pub async fn attempts_used(assessment_id: i64, user_id: i64) -> laravel::Result<i32> {
    let attempts = AssessmentAttempt::query()
        .filter(AssessmentAttempt::assessment_id.eq(assessment_id) & AssessmentAttempt::user_id.eq(user_id))
        .max(AssessmentAttempt::attempt_number)
        .await?;
    let submissions = AssessmentSubmission::query()
        .filter(AssessmentSubmission::assessment_id.eq(assessment_id) & AssessmentSubmission::user_id.eq(user_id))
        .max(AssessmentSubmission::attempt_number)
        .await?;

    Ok(attempts.unwrap_or(0).max(submissions.unwrap_or(0)))
}

pub async fn open_attempt(assessment_id: i64, user_id: i64) -> laravel::Result<Option<AssessmentAttempt>> {
    AssessmentAttempt::query()
        .filter(AssessmentAttempt::assessment_id.eq(assessment_id) & AssessmentAttempt::user_id.eq(user_id))
        .filter(AssessmentAttempt::submitted_at.is_null())
        .first()
        .await
}

pub fn blocked_from_starting(assessment: &Assessment, used: i32) -> Option<Blocked> {
    let now = now();

    if assessment.opens_at.is_some_and(|opens_at| opens_at > now) {
        Some(Blocked::NotOpen)
    } else if assessment.closes_at.is_some_and(|closes_at| closes_at <= now) {
        Some(Blocked::Closed)
    } else if assessment.max_attempts.is_some_and(|max| max > 0 && used >= max) {
        Some(Blocked::Exhausted)
    } else {
        None
    }
}

/// Resumes the learner's open attempt or starts the next one. Concurrent starts converge on a
/// single attempt: the enrolment row lock serializes them, and the partial unique index on open
/// attempts backs that up if a request slips past the lock.
pub async fn start(
    course: &Course,
    assessment: &Assessment,
    user: &User,
) -> laravel::Result<Result<AssessmentAttempt, Blocked>> {
    finalize_expired(course, assessment, user).await?;

    db::transaction(async |_| {
        Enrollment::query()
            .filter(Enrollment::user_id.eq(user.id) & Enrollment::course_id.eq(course.id))
            .lock_for_update()
            .first()
            .await?;

        if let Some(open) = open_attempt(assessment.id, user.id).await? {
            return Ok(Ok(open));
        }

        let used = attempts_used(assessment.id, user.id).await?;
        if let Some(blocked) = blocked_from_starting(assessment, used) {
            return Ok(Err(blocked));
        }

        let question_ids = select_questions(assessment).await?;
        if question_ids.is_empty() && assessment.kind != AssessmentType::Assignment {
            return Ok(Err(Blocked::NoQuestions));
        }

        let started_at = now();
        let inserted = db::transaction(async |_| {
            create!(AssessmentAttempt {
                assessment_id: assessment.id,
                user_id: user.id,
                attempt_number: used + 1,
                question_ids: json!(question_ids),
                started_at,
                deadline_at: deadline_for(assessment, started_at),
            })
            .await
        })
        .await;

        match inserted {
            Ok(attempt) => Ok(Ok(attempt)),
            Err(error) if db::is_unique_violation(&error) => {
                Ok(Ok(open_attempt(assessment.id, user.id).await?.or_abort(409)?))
            }
            Err(error) => Err(error),
        }
    })
    .await
}

/// Saves in-progress answers so a refresh or an expired timer keeps them. Ignored once the
/// attempt is submitted or past its deadline.
pub async fn autosave(
    assessment: &Assessment,
    attempt: &mut AssessmentAttempt,
    answers: &Value,
) -> laravel::Result<bool> {
    let past_deadline = effective_deadline(assessment, attempt).is_some_and(|deadline| now() > deadline);
    if attempt.submitted_at.is_some() || past_deadline {
        return Ok(false);
    }

    let questions = questions_for(attempt).await?;
    update!(attempt {
        answers: questions::sanitize_answers(&questions, answers)
    })
    .await?;

    Ok(true)
}

/// Submits an attempt exactly once. Repeat or concurrent submissions of the same attempt return
/// the first submission without grading it again or emitting another event.
pub async fn submit(
    course: &Course,
    assessment: &Assessment,
    user: &User,
    attempt_id: i64,
    work: Work,
) -> laravel::Result<AssessmentSubmission> {
    let (submission, fresh) = db::transaction(async |_| {
        let attempt = AssessmentAttempt::query()
            .filter(AssessmentAttempt::id.eq(attempt_id))
            .filter(AssessmentAttempt::assessment_id.eq(assessment.id) & AssessmentAttempt::user_id.eq(user.id))
            .lock_for_update()
            .first()
            .await?
            .or_abort(404)?;

        if attempt.submitted_at.is_some() {
            let existing = AssessmentSubmission::query()
                .filter(AssessmentSubmission::attempt_id.eq(attempt.id))
                .first_or_fail()
                .await?;
            return Ok((existing, false));
        }

        let work = if is_expired(assessment, &attempt) {
            Work {
                answers: attempt.answers.clone(),
                ..Work::default()
            }
        } else {
            let questions = questions_for(&attempt).await?;
            Work {
                answers: questions::sanitize_answers(&questions, &work.answers),
                ..work
            }
        };

        Ok((finalize(course, assessment, attempt, work).await?, true))
    })
    .await?;

    if fresh {
        after_graded(&submission, assessment).await?;
    }

    Ok(submission)
}

/// Consumes an expired open attempt, grading whatever was autosaved before the deadline.
pub async fn finalize_expired(course: &Course, assessment: &Assessment, user: &User) -> laravel::Result<()> {
    if let Some(attempt) = open_attempt(assessment.id, user.id).await?
        && is_expired(assessment, &attempt)
    {
        submit(course, assessment, user, attempt.id, Work::default()).await?;
    }

    Ok(())
}

pub async fn questions_for(attempt: &AssessmentAttempt) -> laravel::Result<Vec<AssessmentQuestion>> {
    let ids: Vec<i64> = serde_json::from_value(attempt.question_ids.clone()).unwrap_or_default();
    let mut questions = AssessmentQuestion::query()
        .filter(AssessmentQuestion::id.is_in(ids.clone()))
        .get()
        .await?;

    questions.sort_by_key(|question| ids.iter().position(|id| *id == question.id));

    Ok(questions)
}

async fn finalize(
    course: &Course,
    assessment: &Assessment,
    mut attempt: AssessmentAttempt,
    work: Work,
) -> laravel::Result<AssessmentSubmission> {
    let submitted_at = now();
    update!(attempt {
        submitted_at,
        answers: work.answers.clone()
    })
    .await?;

    let questions = questions_for(&attempt).await?;
    let question_scores = Value::Object(scoring::score_answers(&questions, &work.answers));
    let survey = assessment.kind == AssessmentType::Survey;
    let manual =
        !survey && (assessment.kind == AssessmentType::Assignment || scoring::needs_manual_grading(&questions));
    let score = if survey {
        0
    } else {
        scoring::percentage(&questions, &question_scores)
    };
    let status = if manual {
        SubmissionStatus::Submitted
    } else {
        SubmissionStatus::Graded
    };

    let submission = create!(AssessmentSubmission {
        assessment_id: assessment.id,
        user_id: attempt.user_id,
        attempt_id: attempt.id,
        attempt_number: attempt.attempt_number,
        answers: work.answers,
        response_text: work.response_text,
        file_url: work.file_url,
        score,
        passed: survey || (!manual && score >= assessment.passing_score),
        status,
        question_scores,
        graded_at: (!manual).then_some(submitted_at),
    })
    .await?;

    record_event("assessment.submitted", course, assessment, &submission).await?;
    if !manual {
        record_event("assessment.graded", course, assessment, &submission).await?;
    }

    Ok(submission)
}

/// Chooses the attempt's questions: a random draw of `random_question_count` from the pool, shown
/// shuffled or in authored order.
async fn select_questions(assessment: &Assessment) -> laravel::Result<Vec<i64>> {
    let ordered = AssessmentQuestion::query()
        .filter(AssessmentQuestion::assessment_id.eq(assessment.id))
        .order_by(AssessmentQuestion::position.asc())
        .order_by(AssessmentQuestion::id.asc())
        .pluck(AssessmentQuestion::id)
        .await?;
    let draw = assessment.random_question_count.filter(|count| *count > 0);

    if !assessment.shuffle_questions && draw.is_none() {
        return Ok(ordered);
    }

    let id = assessment.id;
    let mut picked = Vec::with_capacity(ordered.len());
    for row in db::query!("SELECT id FROM assessment_questions WHERE assessment_id = {id} ORDER BY random()")
        .select()
        .await?
    {
        picked.push(row.try_get::<i64>("id")?);
    }

    if let Some(count) = draw {
        picked.truncate(count as usize);
    }
    if !assessment.shuffle_questions {
        picked.sort_by_key(|id| ordered.iter().position(|other| other == id));
    }

    Ok(picked)
}
