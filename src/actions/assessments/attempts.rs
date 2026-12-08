use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};

use super::questions::{self, Question};
use super::{after_graded, overrides, record_event, scoring, teams};
use crate::models::{
    Assessment, AssessmentAttempt, AssessmentFile, AssessmentQuestion, AssessmentSubmission, AssessmentType, Course,
    Enrollment, FileRole, QuestionBankQuestion, SubmissionStatus, User, WorkflowState,
};

/// Seconds after the deadline a submission still counts, covering ordinary network latency.
pub const GRACE_SECONDS: i64 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocked {
    NotOpen,
    Closed,
    Exhausted,
    NoQuestions,
    NotReopened,
    TeamSubmitted,
}

impl Blocked {
    pub fn message(self) -> &'static str {
        match self {
            Self::NotOpen => "This assessment hasn't opened yet.",
            Self::Closed => "This assessment is closed.",
            Self::Exhausted => "You have used all of your attempts.",
            Self::NoQuestions => "This assessment has no questions yet.",
            Self::NotReopened => "Your teacher hasn't reopened this for another attempt.",
            Self::TeamSubmitted => "Your team has already handed this in.",
        }
    }
}

/// The work a learner hands in. Expired attempts ignore it and grade their autosaved answers.
#[derive(Default)]
pub struct Work {
    pub answers: Value,
    pub response_text: Option<String>,
    pub file_url: Option<String>,
    pub files: Vec<NewFile>,
}

/// An upload already stored on the private disk, waiting to be attached to a submission.
#[derive(Clone)]
pub struct NewFile {
    pub path: String,
    pub name: String,
    pub size: i64,
}

pub fn now() -> Timestamp {
    laravel::now().timestamp()
}

/// The attempt's deadline, pulled in if the teacher has since moved the closing time earlier.
/// Previews ignore the assessment window so staff can try it before it opens or after it closes.
pub fn effective_deadline(assessment: &Assessment, attempt: &AssessmentAttempt) -> Option<Timestamp> {
    if attempt.is_preview {
        return attempt.deadline_at;
    }

    match (attempt.deadline_at, assessment.closes_at) {
        (Some(deadline), Some(closes_at)) => Some(deadline.min(closes_at)),
        (deadline, closes_at) => deadline.or(closes_at),
    }
}

pub fn is_expired(assessment: &Assessment, attempt: &AssessmentAttempt) -> bool {
    effective_deadline(assessment, attempt).is_some_and(|deadline| now() > deadline + GRACE_SECONDS.seconds())
}

pub fn deadline_for(assessment: &Assessment, started_at: Timestamp) -> Option<Timestamp> {
    let timed = timed_deadline(assessment, started_at);

    match (timed, assessment.closes_at) {
        (Some(timed), Some(closes_at)) => Some(timed.min(closes_at)),
        (timed, closes_at) => timed.or(closes_at),
    }
}

/// Real attempts the learner has used. Staff previews never count.
fn timed_deadline(assessment: &Assessment, started_at: Timestamp) -> Option<Timestamp> {
    assessment
        .time_limit_minutes
        .filter(|minutes| *minutes > 0)
        .map(|minutes| started_at + i64::from(minutes).minutes())
}

pub async fn attempts_used(assessment_id: i64, user_id: i64) -> laravel::Result<i32> {
    let attempts = AssessmentAttempt::query()
        .filter(AssessmentAttempt::assessment_id.eq(assessment_id) & AssessmentAttempt::user_id.eq(user_id))
        .filter(AssessmentAttempt::is_preview.eq(false))
        .max(AssessmentAttempt::attempt_number)
        .await?;
    let submissions = AssessmentSubmission::query()
        .filter(AssessmentSubmission::assessment_id.eq(assessment_id) & AssessmentSubmission::user_id.eq(user_id))
        .filter(AssessmentSubmission::is_preview.eq(false))
        .max(AssessmentSubmission::attempt_number)
        .await?;

    Ok(attempts.unwrap_or(0).max(submissions.unwrap_or(0)))
}

/// Course staff without a learner enrolment take assessments in preview mode: the attempt is
/// graded so they can see the learner experience, but it never reaches the gradebook, events,
/// attempt limits, or course completion.
pub async fn is_preview_for(user: &User, course: &Course) -> laravel::Result<bool> {
    Ok(!Enrollment::has_access(user.id, course.id).await?)
}

pub async fn open_attempt(assessment_id: i64, user_id: i64) -> laravel::Result<Option<AssessmentAttempt>> {
    AssessmentAttempt::query()
        .filter(AssessmentAttempt::assessment_id.eq(assessment_id) & AssessmentAttempt::user_id.eq(user_id))
        .filter(AssessmentAttempt::submitted_at.is_null())
        .first()
        .await
}

/// Reopen rules and team hand-ins, which depend on what the learner (or their team) already
/// submitted rather than on the attempt count alone.
pub async fn blocked_by_history(assessment: &Assessment, user_id: i64) -> laravel::Result<Option<Blocked>> {
    let history = AssessmentSubmission::query()
        .filter(AssessmentSubmission::assessment_id.eq(assessment.id) & AssessmentSubmission::user_id.eq(user_id))
        .filter(AssessmentSubmission::is_preview.eq(false))
        .get()
        .await?;
    if !overrides::reopen_allows(assessment, &history) {
        return Ok(Some(Blocked::NotReopened));
    }
    if assessment.team_submission
        && let Some(latest) = history.iter().max_by_key(|submission| submission.attempt_number)
        && latest.team_id.is_some()
        && latest.reopened_at.is_none()
        && latest.status == SubmissionStatus::Submitted
    {
        return Ok(Some(Blocked::TeamSubmitted));
    }

    Ok(None)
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
    let assessment = &overrides::for_learner(assessment, user.id).await?;
    finalize_expired(course, assessment, user).await?;
    let preview = is_preview_for(user, course).await?;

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
        if !preview && let Some(blocked) = blocked_from_starting(assessment, used) {
            return Ok(Err(blocked));
        }
        if !preview && let Some(blocked) = blocked_by_history(assessment, user.id).await? {
            return Ok(Err(blocked));
        }

        let questions = select_questions(assessment).await?;
        if questions.is_empty() && assessment.kind != AssessmentType::Assignment {
            return Ok(Err(Blocked::NoQuestions));
        }

        discard_previews(assessment.id, user.id).await?;
        let started_at = now();
        let deadline_at = if preview {
            timed_deadline(assessment, started_at)
        } else {
            deadline_for(assessment, started_at)
        };
        let inserted = db::transaction(async |_| {
            create!(AssessmentAttempt {
                assessment_id: assessment.id,
                user_id: user.id,
                attempt_number: used + 1,
                question_ids: json!(questions.iter().map(|question| question.id).collect::<Vec<_>>()),
                question_snapshot: json!(questions),
                is_preview: preview,
                started_at,
                deadline_at,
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
    let assessment = &overrides::for_learner(assessment, user.id).await?;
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
        for teammate in submit_for_team(course, assessment, &submission).await? {
            after_graded(&teammate, assessment).await?;
        }
    }

    Ok(submission)
}

/// Consumes an expired open attempt, grading whatever was autosaved before the deadline.
pub async fn finalize_expired(course: &Course, assessment: &Assessment, user: &User) -> laravel::Result<()> {
    let assessment = &overrides::for_learner(assessment, user.id).await?;
    if let Some(attempt) = open_attempt(assessment.id, user.id).await?
        && is_expired(assessment, &attempt)
    {
        submit(course, assessment, user, attempt.id, Work::default()).await?;
    }

    Ok(())
}

/// The questions exactly as the attempt saw them. Attempts from before snapshots existed fall
/// back to the assessment's current questions.
pub async fn questions_for(attempt: &AssessmentAttempt) -> laravel::Result<Vec<Question>> {
    if let Some(snapshot) = &attempt.question_snapshot
        && let Ok(questions) = serde_json::from_value::<Vec<Question>>(snapshot.clone())
    {
        return Ok(questions);
    }

    let ids: Vec<i64> = serde_json::from_value(attempt.question_ids.clone()).unwrap_or_default();
    let mut questions = AssessmentQuestion::query()
        .filter(AssessmentQuestion::id.is_in(ids.clone()))
        .get()
        .await?;

    questions.sort_by_key(|question| ids.iter().position(|id| *id == question.id));

    Ok(questions.iter().map(Question::from).collect())
}

/// Clears a user's finished previews so each preview starts clean and never piles up.
async fn discard_previews(assessment_id: i64, user_id: i64) -> laravel::Result<()> {
    AssessmentSubmission::query()
        .filter(AssessmentSubmission::assessment_id.eq(assessment_id) & AssessmentSubmission::user_id.eq(user_id))
        .filter(AssessmentSubmission::is_preview.eq(true))
        .delete()
        .await?;
    AssessmentAttempt::query()
        .filter(AssessmentAttempt::assessment_id.eq(assessment_id) & AssessmentAttempt::user_id.eq(user_id))
        .filter(AssessmentAttempt::is_preview.eq(true) & AssessmentAttempt::submitted_at.is_not_null())
        .delete()
        .await?;

    Ok(())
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
    let (late_minutes, late_penalty) = if attempt.is_preview || survey {
        (0, 0)
    } else {
        overrides::lateness(assessment, assessment.due_at, submitted_at)
    };
    let raw = if survey {
        0
    } else {
        scoring::percentage(&questions, &question_scores)
    };
    let score = overrides::apply_penalty(raw, late_penalty);
    let status = if manual {
        SubmissionStatus::Submitted
    } else {
        SubmissionStatus::Graded
    };
    let team = if assessment.team_submission && !attempt.is_preview {
        teams::team_for(assessment.id, attempt.user_id).await?
    } else {
        None
    };
    let mut files = work.files;
    files.extend(
        AssessmentFile::query()
            .filter(AssessmentFile::attempt_id.eq(attempt.id) & AssessmentFile::role.eq(FileRole::Draft))
            .get()
            .await?
            .into_iter()
            .map(|file| NewFile {
                path: file.path,
                name: file.name,
                size: file.size,
            }),
    );
    let file_url = work.file_url.or_else(|| files.first().map(|file| file.path.clone()));
    let response_text = work.response_text.or_else(|| attempt.draft_text.clone());

    let submission = create!(AssessmentSubmission {
        assessment_id: assessment.id,
        user_id: attempt.user_id,
        attempt_id: attempt.id,
        attempt_number: attempt.attempt_number,
        answers: work.answers,
        response_text,
        file_url,
        score,
        raw_score: (!manual && !survey).then_some(raw),
        late_minutes,
        late_penalty,
        passed: survey || (!manual && score >= assessment.passing_score),
        status,
        question_scores,
        graded_at: (!manual).then_some(submitted_at),
        is_preview: attempt.is_preview,
        workflow_state: if manual {
            WorkflowState::NotMarked
        } else {
            WorkflowState::Released
        },
        released_at: (!manual).then_some(submitted_at),
        team_id: team.as_ref().map(|team| team.id),
    })
    .await?;

    AssessmentFile::query()
        .filter(AssessmentFile::attempt_id.eq(attempt.id) & AssessmentFile::role.eq(FileRole::Draft))
        .delete()
        .await?;
    for file in files {
        create!(AssessmentFile {
            assessment_id: assessment.id,
            attempt_id: attempt.id,
            submission_id: submission.id,
            uploaded_by_id: attempt.user_id,
            role: FileRole::Submission,
            path: file.path,
            name: file.name,
            size: file.size,
        })
        .await?;
    }

    if !submission.is_preview {
        record_event("assessment.submitted", course, assessment, &submission).await?;
        if !manual {
            record_event("assessment.graded", course, assessment, &submission).await?;
        }
    }

    Ok(submission)
}

/// A team hands in once: every teammate gets a linked submission carrying the same work, and
/// later inherits the team's grade unless a marker overrides it individually.
async fn submit_for_team(
    course: &Course,
    assessment: &Assessment,
    lead: &AssessmentSubmission,
) -> laravel::Result<Vec<AssessmentSubmission>> {
    let Some(team_id) = lead.team_id else {
        return Ok(Vec::new());
    };

    let mut created = Vec::new();
    for member_id in teams::member_ids(team_id).await? {
        if member_id == lead.user_id {
            continue;
        }
        let attempt_number = attempts_used(assessment.id, member_id).await? + 1;
        let submission = create!(AssessmentSubmission {
            assessment_id: assessment.id,
            user_id: member_id,
            attempt_number,
            answers: lead.answers.clone(),
            response_text: lead.response_text.clone(),
            file_url: lead.file_url.clone(),
            score: lead.score,
            raw_score: lead.raw_score,
            late_minutes: lead.late_minutes,
            late_penalty: lead.late_penalty,
            passed: lead.passed,
            status: lead.status,
            question_scores: lead.question_scores.clone(),
            graded_at: lead.graded_at,
            workflow_state: lead.workflow_state,
            released_at: lead.released_at,
            team_id,
            team_submission_id: lead.id,
        })
        .await?;
        record_event("assessment.submitted", course, assessment, &submission).await?;
        created.push(submission);
    }

    Ok(created)
}

/// Chooses the attempt's questions from the assessment's own questions plus, when it links a
/// question bank, the bank's current questions. A `random_question_count` draws that many at
/// random, shown shuffled or in authored order.
async fn select_questions(assessment: &Assessment) -> laravel::Result<Vec<Question>> {
    let mut pool: Vec<Question> = AssessmentQuestion::query()
        .filter(AssessmentQuestion::assessment_id.eq(assessment.id))
        .order_by(AssessmentQuestion::position.asc())
        .order_by(AssessmentQuestion::id.asc())
        .get()
        .await?
        .iter()
        .map(Question::from)
        .collect();
    if let Some(bank_id) = assessment.question_bank_id {
        let bank = QuestionBankQuestion::query()
            .filter(QuestionBankQuestion::question_bank_id.eq(bank_id))
            .filter(QuestionBankQuestion::superseded_at.is_null())
            .order_by(QuestionBankQuestion::id.asc())
            .get()
            .await?;
        pool.extend(bank.iter().map(Question::from));
    }

    let draw = assessment
        .random_question_count
        .filter(|count| *count > 0)
        .map(|count| count as usize);
    if !assessment.shuffle_questions && draw.is_none() {
        return Ok(pool);
    }

    let mut order: Vec<usize> = (0..pool.len()).collect();
    shuffle(&mut order, random_seed());
    if let Some(count) = draw {
        order.truncate(count);
    }
    if !assessment.shuffle_questions {
        order.sort_unstable();
    }

    Ok(order.into_iter().map(|index| pool[index].clone()).collect())
}

/// Fisher-Yates driven by SplitMix64, so a draw is reproducible from its seed and doesn't depend
/// on the database's random function...
pub fn shuffle<T>(items: &mut [T], seed: u64) {
    let mut state = seed;
    for i in (1..items.len()).rev() {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        items.swap(i, (z % (i as u64 + 1)) as usize);
    }
}

fn random_seed() -> u64 {
    laravel::str::random(16)
        .bytes()
        .fold(0xCBF2_9CE4_8422_2325, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01B3)
        })
}

#[cfg(test)]
mod tests {
    use super::shuffle;

    #[test]
    fn shuffles_are_reproducible_permutations() {
        let mut first: Vec<u32> = (0..20).collect();
        let mut second = first.clone();
        shuffle(&mut first, 42);
        shuffle(&mut second, 42);

        assert_eq!(first, second);
        assert_ne!(first, (0..20).collect::<Vec<_>>());
        let mut sorted = first.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..20).collect::<Vec<_>>());
    }
}
