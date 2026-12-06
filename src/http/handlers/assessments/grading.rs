use std::collections::BTreeMap;

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use super::course_assessments::course_summary;
use super::{authorize_manage, ensure};
use crate::actions::assessments::{attempts, grading, workflow};
use crate::models::{
    Assessment, AssessmentAttempt, AssessmentFile, AssessmentSubmission, Course, FileRole, GradeScale, RubricCriterion,
    SubmissionAnnotation, SubmissionMarker, SubmissionStatus, User, WorkflowState,
};

const PER_PAGE: u64 = 50;

#[laravel::query]
pub struct QueueFilters {
    #[serde(default)]
    pub all: bool,
    pub assessment: Option<i64>,
    pub state: Option<WorkflowState>,
    #[serde(default)]
    pub mine: bool,
}

#[laravel::input]
#[validate(authenticated)]
pub struct GradeForm {
    #[validate(min_value(0), max_value(100))]
    pub score: Option<i32>,
    #[serde(default)]
    pub rubric_scores: BTreeMap<i64, i32>,
    #[serde(default)]
    pub question_scores: BTreeMap<i64, i32>,
    #[validate(max_length(50000))]
    pub feedback: Option<String>,
    #[serde(default)]
    pub returned: bool,
    #[validate(min_value(0), max_value(100))]
    pub scale_value: Option<i32>,
    pub workflow_state: Option<WorkflowState>,
}

/// The grading queue: submissions awaiting a teacher, oldest first so nobody waits longest.
/// Filters by assessment, workflow state, or the marker's own allocations; learner identities are
/// replaced with participant numbers on blind-marked assessments.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Query(filters): Query<QueueFilters>,
) -> laravel::Result<Page> {
    authorize_manage(&user, &course).await?;

    let assessments = Assessment::query()
        .filter(Assessment::course_id.eq(course.id))
        .order_by(Assessment::position.asc())
        .get()
        .await?;
    let ids: Vec<i64> = match filters.assessment {
        Some(id) => assessments.iter().filter(|a| a.id == id).map(|a| a.id).collect(),
        None => assessments.keys(),
    };
    let mut query = AssessmentSubmission::query()
        .filter(AssessmentSubmission::assessment_id.is_in(ids))
        .filter(AssessmentSubmission::is_preview.eq(false))
        .filter(AssessmentSubmission::team_submission_id.is_null());
    if let Some(state) = filters.state {
        query = query.filter(AssessmentSubmission::workflow_state.eq(state));
    } else if !filters.all {
        query = query.filter(AssessmentSubmission::status.eq(SubmissionStatus::Submitted));
    }
    if filters.mine {
        let allocated: Vec<i64> = SubmissionMarker::query()
            .filter(SubmissionMarker::marker_id.eq(user.id))
            .pluck(SubmissionMarker::submission_id)
            .await?;
        query = query.filter(AssessmentSubmission::id.is_in(allocated));
    }
    let page = query
        .with((AssessmentSubmission::user, AssessmentSubmission::assessment))
        .order_by(AssessmentSubmission::created_at.asc())
        .order_by(AssessmentSubmission::id.asc())
        .paginate(PER_PAGE)
        .await?
        .with_query_string();

    let submission_ids: Vec<i64> = page.items().iter().map(|submission| submission.id).collect();
    let markers = SubmissionMarker::query()
        .filter(SubmissionMarker::submission_id.is_in(submission_ids))
        .get()
        .await?;
    let marker_names = staff_names(markers.iter().map(|marker| marker.marker_id).collect()).await?;

    let mut identities = BTreeMap::new();
    for submission in page.items() {
        identities.insert(
            submission.id,
            workflow::identity(&submission.assessment, &submission.user).await?,
        );
    }
    let submissions = page.map(|submission| {
        let assessment: &Assessment = &submission.assessment;
        json!({
            "id": submission.id,
            "learner": identities.get(&submission.id),
            "assessment": {
                "id": assessment.id,
                "title": assessment.title,
                "type": assessment.kind,
                "marking_workflow": assessment.marking_workflow,
            },
            "attempt_number": submission.attempt_number,
            "status": submission.status,
            "workflow_state": submission.workflow_state,
            "score": submission.graded_at.map(|_| submission.score),
            "late_minutes": submission.late_minutes,
            "team": submission.team_id.is_some(),
            "markers": markers
                .iter()
                .filter(|marker| marker.submission_id == submission.id)
                .map(|marker| json!({
                    "id": marker.marker_id,
                    "name": marker_names.get(&marker.marker_id),
                    "marked": marker.graded_at.is_some(),
                }))
                .collect::<Vec<_>>(),
            "submitted_at": submission.created_at,
        })
    });

    Ok(inertia::render(
        "assessments/GradingQueue",
        props! {
            course => course_summary(&course),
            submissions,
            showing_all => filters.all,
            filters => json!({ "assessment": filters.assessment, "state": filters.state, "mine": filters.mine }),
            assessments => assessments.iter().map(|a| json!({
                "id": a.id,
                "title": a.title,
                "marking_workflow": a.marking_workflow,
                "blind": a.is_blind(),
                "blind_marking": a.blind_marking,
            })).collect::<Vec<_>>(),
            states => WorkflowState::ALL.iter().map(|state| json!({ "value": state, "label": state.label() })).collect::<Vec<_>>(),
            staff => course_staff(&course).await?,
            can_release => workflow::can_release(&user, &course).await?,
            can_allocate => workflow::can_allocate(&user, &course).await?,
        },
    ))
}

pub async fn edit(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment_submission: AssessmentSubmission,
) -> laravel::Result<Page> {
    let submission = assessment_submission;
    authorize_manage(&user, &course).await?;
    let assessment = Assessment::find_or_fail(submission.assessment_id).await?;
    ensure(assessment.course_id == course.id)?;

    let learner = User::find_or_fail(submission.user_id).await?;
    let questions = match submission.attempt_id {
        Some(id) => match AssessmentAttempt::find(id).await? {
            Some(attempt) => attempts::questions_for(&attempt).await?,
            None => Vec::new(),
        },
        None => Vec::new(),
    };
    let review: Vec<Value> = questions
        .iter()
        .map(|question| {
            let key = question.id.to_string();
            json!({
                "id": question.id,
                "type": question.kind,
                "prompt": question.learner_prompt(),
                "options": question.learner_options(),
                "correct_answers": question.learner_correct_answers(),
                "points": question.points,
                "answer": submission.answers.get(&key),
                "earned": submission.question_scores.get(&key),
            })
        })
        .collect();
    let rubric = RubricCriterion::query()
        .filter(RubricCriterion::assessment_id.eq(assessment.id))
        .order_by(RubricCriterion::position.asc())
        .get()
        .await?;
    let scale = match assessment.scale_id {
        Some(id) => GradeScale::find(id).await?.map(|scale| scale.labels()),
        None => None,
    };
    let source_id = submission.team_submission_id.unwrap_or(submission.id);
    let files = submission_files(source_id).await?;
    let feedback_files = files_with_role(submission.id, FileRole::Feedback).await?;
    let markers = SubmissionMarker::query()
        .filter(SubmissionMarker::submission_id.eq(submission.id))
        .get()
        .await?;
    let marker_names = staff_names(markers.iter().map(|marker| marker.marker_id).collect()).await?;
    let my_mark = markers.iter().find(|marker| marker.marker_id == user.id);

    Ok(inertia::render(
        "assessments/Grade",
        props! {
            course => course_summary(&course),
            assessment => json!({
                "id": assessment.id,
                "title": assessment.title,
                "type": assessment.kind,
                "passing_score": assessment.passing_score,
                "marking_workflow": assessment.marking_workflow,
                "moderation_method": assessment.moderation_method,
                "blind": assessment.is_blind(),
                "team_submission": assessment.team_submission,
                "late_penalty_per_day": assessment.late_penalty_per_day,
            }),
            learner => workflow::identity(&assessment, &learner).await?,
            submission => json!({
                "id": submission.id,
                "attempt_number": submission.attempt_number,
                "status": submission.status,
                "workflow_state": submission.workflow_state,
                "score": submission.score,
                "raw_score": submission.raw_score,
                "scale_value": submission.scale_value,
                "graded": submission.graded_at.is_some(),
                "feedback": submission.feedback,
                "response_text": submission.response_text,
                "has_file": submission.file_url.is_some(),
                "rubric_scores": submission.rubric_scores,
                "late_minutes": submission.late_minutes,
                "late_penalty": submission.late_penalty,
                "team": submission.team_id.is_some(),
                "team_override": submission.team_override,
                "released_at": submission.released_at,
                "submitted_at": submission.created_at,
            }),
            files,
            feedback_files,
            scale,
            states => WorkflowState::ALL.iter().map(|state| json!({ "value": state, "label": state.label() })).collect::<Vec<_>>(),
            markers => markers.iter().map(|marker| json!({
                "id": marker.marker_id,
                "name": marker_names.get(&marker.marker_id),
                "score": marker.score,
                "scale_value": marker.scale_value,
                "feedback": marker.feedback,
                "marked": marker.graded_at.is_some(),
            })).collect::<Vec<_>>(),
            my_mark => my_mark.map(|mark| json!({ "score": mark.score, "scale_value": mark.scale_value, "feedback": mark.feedback, "marked": mark.graded_at.is_some() })),
            can_release => workflow::can_release(&user, &course).await?,
            review,
            rubric,
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    course: Course,
    assessment_submission: AssessmentSubmission,
    Valid(form): Valid<GradeForm>,
) -> laravel::Result<Redirect> {
    let submission = assessment_submission;
    authorize_manage(&user, &course).await?;
    let assessment = Assessment::find_or_fail(submission.assessment_id).await?;
    ensure(assessment.course_id == course.id)?;
    if form.workflow_state == Some(WorkflowState::Released) && !workflow::can_release(&user, &course).await? {
        return Err(super::invalid("workflow_state", "Only course leads can release marks."));
    }

    let graded = grading::grade(
        &course,
        &assessment,
        submission,
        &user,
        grading::Grade {
            score: form.score,
            rubric_scores: form.rubric_scores,
            question_scores: form.question_scores,
            feedback: form.feedback,
            returned: form.returned,
            scale_value: form.scale_value,
            workflow_state: form.workflow_state,
        },
    )
    .await?;

    let message = if !assessment.marking_workflow || graded.workflow_state == WorkflowState::Released {
        "Grade saved."
    } else {
        "Grade saved. Learners will see it once it's released."
    };
    inertia::flash("toast", message)?;
    Ok(redirect!(index, &course))
}

pub(crate) async fn submission_files(submission_id: i64) -> laravel::Result<Vec<Value>> {
    files_with_role(submission_id, FileRole::Submission).await
}

pub(crate) async fn files_with_role(submission_id: i64, role: FileRole) -> laravel::Result<Vec<Value>> {
    let files = AssessmentFile::query()
        .filter(AssessmentFile::submission_id.eq(submission_id) & AssessmentFile::role.eq(role))
        .order_by(AssessmentFile::id.asc())
        .get()
        .await?;
    let ids: Vec<i64> = files.iter().map(|file| file.id).collect();
    let annotations = SubmissionAnnotation::query()
        .filter(SubmissionAnnotation::file_id.is_in(ids))
        .get()
        .await?;

    Ok(files
        .iter()
        .map(|file| {
            let pages: BTreeMap<String, Value> = annotations
                .iter()
                .filter(|annotation| annotation.file_id == file.id)
                .map(|annotation| (annotation.page.to_string(), annotation.items.clone()))
                .collect();
            json!({
                "id": file.id,
                "name": file.name,
                "size": file.size,
                "is_pdf": file.is_pdf(),
                "media": file.media_kind(),
                "annotations": pages,
                "annotated": !pages.is_empty(),
            })
        })
        .collect())
}

pub(crate) async fn course_staff(course: &Course) -> laravel::Result<Vec<Value>> {
    let mut staff = vec![User::find_or_fail(course.instructor_id).await?];
    if let Some(organization_id) = course.organization_id {
        let members = crate::models::OrganizationMembership::query()
            .filter(crate::models::OrganizationMembership::organization_id.eq(organization_id))
            .with(crate::models::OrganizationMembership::user)
            .get()
            .await?;
        for membership in members {
            if membership.grants("courses.manage").await? && !staff.iter().any(|user| user.id == membership.user_id) {
                staff.push((*membership.user).clone());
            }
        }
    }

    Ok(staff
        .into_iter()
        .map(|user| json!({ "id": user.id, "name": user.name }))
        .collect())
}

async fn staff_names(ids: Vec<i64>) -> laravel::Result<BTreeMap<i64, String>> {
    if ids.is_empty() {
        return Ok(BTreeMap::new());
    }
    Ok(User::query()
        .filter(User::id.is_in(ids))
        .get()
        .await?
        .into_iter()
        .map(|user| (user.id, user.name))
        .collect())
}
