//! Bulk marking-workflow changes from the grading queue: move to a state, release, allocate or
//! unallocate a marker, and reopen for another attempt.

use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use super::{authorize_manage, grading, invalid};
use crate::actions::assessments::workflow;
use crate::models::{Assessment, AssessmentSubmission, Course, SubmissionMarker, User, WorkflowState};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum BulkAction {
    SetState,
    Release,
    Allocate,
    Unallocate,
    Reopen,
}

#[laravel::input]
#[validate(authenticated)]
pub struct BulkForm {
    pub action: BulkAction,
    #[validate(required, max_items(500))]
    pub submission_ids: Vec<i64>,
    pub state: Option<WorkflowState>,
    pub marker_id: Option<i64>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Valid(form): Valid<BulkForm>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;

    let assessments = Assessment::query()
        .filter(Assessment::course_id.eq(course.id))
        .get()
        .await?;
    let submissions = AssessmentSubmission::query()
        .filter(AssessmentSubmission::id.is_in(form.submission_ids.clone()))
        .filter(AssessmentSubmission::assessment_id.is_in(assessments.keys()))
        .filter(AssessmentSubmission::team_submission_id.is_null())
        .get()
        .await?;
    if submissions.is_empty() {
        return Err(invalid("submission_ids", "Choose at least one submission."));
    }

    let mut changed = 0;
    for assessment in &assessments {
        let group: Vec<AssessmentSubmission> = submissions
            .iter()
            .filter(|submission| submission.assessment_id == assessment.id)
            .cloned()
            .collect();
        if group.is_empty() {
            continue;
        }
        changed += apply(&user, &course, assessment, group, &form).await?;
    }

    inertia::flash("toast", format!("Updated {changed} submission(s)."))?;
    Ok(Redirect::back())
}

async fn apply(
    user: &User,
    course: &Course,
    assessment: &Assessment,
    group: Vec<AssessmentSubmission>,
    form: &BulkForm,
) -> laravel::Result<usize> {
    match form.action {
        BulkAction::Release => {
            if !workflow::can_release(user, course).await? {
                return Err(invalid("action", "Only course leads can release marks."));
            }
            workflow::release(course, assessment, group, user).await
        }
        BulkAction::SetState => {
            let Some(state) = form.state else {
                return Err(invalid("state", "Choose a workflow state."));
            };
            if state == WorkflowState::Released && !workflow::can_release(user, course).await? {
                return Err(invalid("state", "Only course leads can release marks."));
            }
            workflow::set_state(course, assessment, group, state, user).await
        }
        BulkAction::Allocate | BulkAction::Unallocate => {
            if !workflow::can_allocate(user, course).await? {
                return Err(invalid("action", "You can't allocate markers on this course."));
            }
            let Some(marker_id) = form.marker_id else {
                return Err(invalid("marker_id", "Choose a marker."));
            };
            if form.action == BulkAction::Unallocate {
                return workflow::unallocate(&group, marker_id).await;
            }
            let marker = User::find(marker_id).await?;
            let Some(marker) = marker else {
                return Err(invalid("marker_id", "Choose a marker."));
            };
            workflow::allocate(course, &group, &marker)
                .await?
                .map_err(|message| invalid("marker_id", message))
        }
        BulkAction::Reopen => {
            let mut reopened = 0;
            for mut submission in group {
                update!(submission {
                    reopened_at: laravel::now()
                })
                .await?;
                reopened += 1;
            }
            Ok(reopened)
        }
    }
}

#[laravel::input]
#[validate(authenticated)]
pub struct MarkForm {
    #[validate(min_value(0), max_value(100))]
    pub score: Option<i32>,
    #[validate(min_value(0), max_value(100))]
    pub scale_value: Option<i32>,
    #[validate(max_length(20000))]
    pub feedback: Option<String>,
}

/// An allocated marker's own mark (multi-marker moderation).
pub async fn update(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment_submission: AssessmentSubmission,
    Valid(form): Valid<MarkForm>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    let assessment = Assessment::find_or_fail(assessment_submission.assessment_id).await?;
    super::ensure(assessment.course_id == course.id)?;
    let allocated = SubmissionMarker::query()
        .filter(SubmissionMarker::submission_id.eq(assessment_submission.id))
        .filter(SubmissionMarker::marker_id.eq(user.id))
        .exists()
        .await?;
    if !allocated {
        return Err(invalid("score", "You aren't allocated to mark this submission."));
    }
    if form.score.is_none() && form.scale_value.is_none() {
        return Err(invalid("score", "Enter your mark."));
    }

    let score = match (form.score, assessment.scale_id) {
        (Some(score), _) => Some(score),
        (None, Some(scale_id)) => {
            let scale = crate::models::GradeScale::find_or_fail(scale_id).await?;
            form.scale_value.map(|value| scale.percent(value))
        }
        (None, None) => None,
    };
    workflow::record_mark(
        &course,
        &assessment,
        assessment_submission.clone(),
        &user,
        workflow::Mark {
            score,
            scale_value: form.scale_value,
            feedback: form.feedback,
        },
    )
    .await?;

    inertia::flash("toast", "Your mark is saved.")?;
    Ok(redirect!(grading::edit, &course, &assessment_submission))
}

/// Reveals learner identities on a blind-marked assessment. Irreversible, so it's a separate,
/// explicit action for course leads.
pub async fn reveal(
    Authenticated(user): Authenticated<User>,
    course: Course,
    mut assessment: Assessment,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    super::ensure(assessment.course_id == course.id)?;
    if !workflow::can_release(&user, &course).await? {
        return Err(invalid("assessment", "Only course leads can reveal identities."));
    }

    update!(assessment {
        identities_revealed_at: laravel::now()
    })
    .await?;
    crate::actions::audit::log(
        course.organization_id,
        Some(user.id),
        "assessment.identities_revealed",
        "assessment",
        assessment.id,
        serde_json::json!({ "title": assessment.title }),
    )
    .await?;

    inertia::flash("toast", "Learner identities are now visible to markers.")?;
    Ok(Redirect::back())
}
