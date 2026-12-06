//! The assignment marking workflow: allocation, independent marks and moderation, controlled
//! release, blind identities, team grade propagation, and the grade audit trail.

use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::{Value, json};

use super::{after_graded, record_event};
use crate::models::{
    Assessment, AssessmentParticipant, AssessmentSubmission, Course, CoursePolicy, GradeHistory, ModerationMethod,
    OrganizationMembership, SubmissionMarker, SubmissionStatus, User, WorkflowState,
};

/// Whether learners can see this submission's mark yet. Workflow assessments hold marks back
/// until release; others show them once graded.
pub fn is_released(submission: &AssessmentSubmission) -> bool {
    submission.status != SubmissionStatus::Submitted
}

/// Staff who may release marks and reveal blind identities: site admins, the course instructor,
/// and organisation members with `grades.release`.
pub async fn can_release(user: &User, course: &Course) -> laravel::Result<bool> {
    if user.is_admin() || course.instructor_id == user.id {
        return Ok(true);
    }
    match course.organization_id {
        Some(organization_id) => {
            OrganizationMembership::has_capability(organization_id, user.id, "grades.release").await
        }
        None => Ok(false),
    }
}

/// Staff who may allocate markers: releasers plus members with `grades.allocate`.
pub async fn can_allocate(user: &User, course: &Course) -> laravel::Result<bool> {
    if can_release(user, course).await? {
        return Ok(true);
    }
    match course.organization_id {
        Some(organization_id) => {
            OrganizationMembership::has_capability(organization_id, user.id, "grades.allocate").await
        }
        None => Ok(false),
    }
}

/// The learner's anonymous participant number for a blind-marked assessment, assigned on first use.
pub async fn participant_number(assessment_id: i64, user_id: i64) -> laravel::Result<i32> {
    if let Some(existing) = AssessmentParticipant::query()
        .filter(AssessmentParticipant::assessment_id.eq(assessment_id) & AssessmentParticipant::user_id.eq(user_id))
        .first()
        .await?
    {
        return Ok(existing.number);
    }

    for _ in 0..20 {
        let number = random_number();
        let inserted = db::transaction(async |_| {
            create!(AssessmentParticipant {
                assessment_id,
                user_id,
                number,
            })
            .await
        })
        .await;
        match inserted {
            Ok(participant) => return Ok(participant.number),
            Err(error) if db::is_unique_violation(&error) => {
                if let Some(existing) = AssessmentParticipant::query()
                    .filter(
                        AssessmentParticipant::assessment_id.eq(assessment_id)
                            & AssessmentParticipant::user_id.eq(user_id),
                    )
                    .first()
                    .await?
                {
                    return Ok(existing.number);
                }
            }
            Err(error) => return Err(error),
        }
    }

    Err(laravel::abort(409))
}

/// How a learner appears to staff on this assessment: themselves, or a participant number while
/// the assessment is blind marked. Never includes the user id when blind.
pub async fn identity(assessment: &Assessment, user: &User) -> laravel::Result<Value> {
    if assessment.is_blind() {
        let number = participant_number(assessment.id, user.id).await?;
        return Ok(json!({ "id": null, "name": format!("Participant {number}"), "email": null, "blind": true }));
    }

    Ok(json!({ "id": user.id, "name": user.name, "email": user.email, "blind": false }))
}

/// One change to a learner's grade, for the audit trail.
pub struct Change<'a> {
    pub course_id: i64,
    pub assessment_id: Option<i64>,
    pub user_id: i64,
    pub submission_id: Option<i64>,
    pub action: &'a str,
    pub old_score: Option<i32>,
    pub new_score: Option<i32>,
    pub actor_id: Option<i64>,
    pub note: Option<String>,
}

pub async fn history(change: Change<'_>) -> laravel::Result<()> {
    create!(GradeHistory {
        course_id: change.course_id,
        assessment_id: change.assessment_id,
        user_id: change.user_id,
        submission_id: change.submission_id,
        action: change.action,
        old_score: change.old_score,
        new_score: change.new_score,
        actor_id: change.actor_id,
        note: change.note,
    })
    .await?;
    Ok(())
}

/// Moves submissions to a workflow state. Releasing goes through [`release`] so learners are told.
pub async fn set_state(
    course: &Course,
    assessment: &Assessment,
    submissions: Vec<AssessmentSubmission>,
    state: WorkflowState,
    actor: &User,
) -> laravel::Result<usize> {
    if state == WorkflowState::Released {
        return release(course, assessment, submissions, actor).await;
    }

    let mut changed = 0;
    for mut submission in submissions {
        if submission.workflow_state == WorkflowState::Released {
            continue;
        }
        update!(submission { workflow_state: state }).await?;
        propagate_to_team(&submission).await?;
        changed += 1;
    }
    Ok(changed)
}

/// Releases marked submissions to learners: the grade becomes visible, counts toward completion,
/// and `assessment.graded` plus `submission.released` fire. Unmarked submissions are skipped.
pub async fn release(
    course: &Course,
    assessment: &Assessment,
    submissions: Vec<AssessmentSubmission>,
    actor: &User,
) -> laravel::Result<usize> {
    let mut released = 0;
    for mut submission in submissions {
        if submission.graded_at.is_none() || submission.released_at.is_some() {
            continue;
        }

        update!(submission {
            status: SubmissionStatus::Graded,
            passed: submission.score >= assessment.passing_score,
            workflow_state: WorkflowState::Released,
            released_at: laravel::now(),
        })
        .await?;

        for member in propagate_to_team(&submission).await? {
            announce_release(course, assessment, &member, actor).await?;
        }
        announce_release(course, assessment, &submission, actor).await?;
        released += 1;
    }

    Ok(released)
}

async fn announce_release(
    course: &Course,
    assessment: &Assessment,
    submission: &AssessmentSubmission,
    actor: &User,
) -> laravel::Result<()> {
    if submission.is_preview {
        return Ok(());
    }
    history(Change {
        course_id: course.id,
        assessment_id: Some(assessment.id),
        user_id: submission.user_id,
        submission_id: Some(submission.id),
        action: "released",
        old_score: None,
        new_score: Some(submission.score),
        actor_id: Some(actor.id),
        note: None,
    })
    .await?;
    record_event("assessment.graded", course, assessment, submission).await?;
    record_event("submission.released", course, assessment, submission).await?;
    after_graded(submission, assessment).await
}

/// Copies the team lead's mark onto every teammate's submission that hasn't been individually
/// overridden. Returns the updated teammate submissions.
pub async fn propagate_to_team(lead: &AssessmentSubmission) -> laravel::Result<Vec<AssessmentSubmission>> {
    if lead.team_id.is_none() || lead.team_submission_id.is_some() {
        return Ok(Vec::new());
    }

    let members = AssessmentSubmission::query()
        .filter(AssessmentSubmission::team_submission_id.eq(lead.id))
        .filter(AssessmentSubmission::team_override.eq(false))
        .get()
        .await?;

    let mut updated = Vec::with_capacity(members.len());
    for mut member in members {
        update!(member {
            score: lead.score,
            raw_score: lead.raw_score,
            passed: lead.passed,
            status: lead.status,
            feedback: lead.feedback.clone(),
            rubric_scores: lead.rubric_scores.clone(),
            scale_value: lead.scale_value,
            graded_by_id: lead.graded_by_id,
            graded_at: lead.graded_at,
            workflow_state: lead.workflow_state,
            released_at: lead.released_at,
            late_penalty: lead.late_penalty,
        })
        .await?;
        updated.push(member);
    }

    Ok(updated)
}

/// Allocates a marker to submissions. Markers must be able to manage the course.
pub async fn allocate(
    course: &Course,
    submissions: &[AssessmentSubmission],
    marker: &User,
) -> laravel::Result<Result<usize, &'static str>> {
    if !marker.can(CoursePolicy::manage, course).await? {
        return Ok(Err("Markers must be staff on this course."));
    }

    let mut allocated = 0;
    for submission in submissions {
        let exists = SubmissionMarker::query()
            .filter(SubmissionMarker::submission_id.eq(submission.id) & SubmissionMarker::marker_id.eq(marker.id))
            .exists()
            .await?;
        if !exists {
            create!(SubmissionMarker {
                submission_id: submission.id,
                marker_id: marker.id,
            })
            .await?;
            allocated += 1;
        }
    }

    Ok(Ok(allocated))
}

pub async fn unallocate(submissions: &[AssessmentSubmission], marker_id: i64) -> laravel::Result<usize> {
    let ids: Vec<i64> = submissions.iter().map(|submission| submission.id).collect();
    let removed = SubmissionMarker::query()
        .filter(SubmissionMarker::submission_id.is_in(ids) & SubmissionMarker::marker_id.eq(marker_id))
        .filter(SubmissionMarker::graded_at.is_null())
        .delete()
        .await?;
    Ok(removed as usize)
}

pub struct Mark {
    pub score: Option<i32>,
    pub scale_value: Option<i32>,
    pub feedback: Option<String>,
}

/// Records one allocated marker's independent mark. With average or highest moderation the agreed
/// grade follows automatically once every allocated marker has marked; with a moderator it waits
/// for the moderator's grade.
pub async fn record_mark(
    course: &Course,
    assessment: &Assessment,
    mut submission: AssessmentSubmission,
    marker: &User,
    mark: Mark,
) -> laravel::Result<AssessmentSubmission> {
    let mut row = SubmissionMarker::query()
        .filter(SubmissionMarker::submission_id.eq(submission.id) & SubmissionMarker::marker_id.eq(marker.id))
        .first()
        .await?
        .or_abort(404)?;
    update!(row {
        score: mark.score.map(|score| score.clamp(0, 100)),
        scale_value: mark.scale_value,
        feedback: mark.feedback,
        graded_at: laravel::now(),
    })
    .await?;

    let marks = SubmissionMarker::query()
        .filter(SubmissionMarker::submission_id.eq(submission.id))
        .get()
        .await?;
    let all_marked = marks.iter().all(|mark| mark.graded_at.is_some());
    if submission.workflow_state < WorkflowState::InMarking {
        update!(submission {
            workflow_state: WorkflowState::InMarking
        })
        .await?;
    }
    if !all_marked {
        return Ok(submission);
    }

    let scores: Vec<i32> = marks.iter().filter_map(|mark| mark.score).collect();
    let agreed = match assessment.moderation_method {
        ModerationMethod::Moderator => None,
        _ if scores.is_empty() => None,
        ModerationMethod::Average => {
            let total: i64 = scores.iter().map(|score| i64::from(*score)).sum();
            let count = scores.len() as i64;
            Some(((total + count / 2) / count) as i32)
        }
        ModerationMethod::Highest => scores.iter().copied().max(),
    };

    let old = submission.graded_at.map(|_| submission.score);
    match agreed {
        Some(raw) => {
            let score = super::overrides::apply_penalty(raw, submission.late_penalty);
            update!(submission {
                raw_score: raw,
                score,
                graded_by_id: marker.id,
                graded_at: laravel::now(),
                workflow_state: WorkflowState::ReadyForRelease,
            })
            .await?;
            history(Change {
                course_id: course.id,
                assessment_id: Some(assessment.id),
                user_id: submission.user_id,
                submission_id: Some(submission.id),
                action: "moderated",
                old_score: old,
                new_score: Some(score),
                actor_id: Some(marker.id),
                note: Some(format!("{:?} of {} marks", assessment.moderation_method, scores.len()).to_lowercase()),
            })
            .await?;
        }
        None => {
            update!(submission {
                workflow_state: WorkflowState::ReadyForReview
            })
            .await?;
        }
    }
    propagate_to_team(&submission).await?;

    Ok(submission)
}

fn random_number() -> i32 {
    let digits: String = laravel::str::random(32)
        .chars()
        .filter(char::is_ascii_digit)
        .take(6)
        .collect();
    let number: i32 = digits.parse().unwrap_or(0);
    100_000 + number % 900_000
}
