//! A learner's view of a workshop: their submission, the reviews allocated to them, and (once
//! grading is done) their grades and the feedback they received.

use std::collections::HashMap;

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use super::{back_to, frame, toast};
use crate::actions::collaboration::{self, activity_ref, course_ref, workshop};
use crate::models::{CollaborativeActivity, Course, User, WorkshopAssessment};
use crate::support::lesson_content::render_markdown;

pub async fn show(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
) -> laravel::Result<Page> {
    let (activity, viewer) = collaboration::open(user, &course, "workshop", collaborative_activity, true).await?;
    let settings = workshop::settings(&activity);
    let criteria = workshop::criteria(activity.id).await?;
    let submissions = workshop::real_submissions(activity.id).await?;
    let assessments = workshop::assessments_for(&submissions).await?;
    let me = viewer.id();
    let reveal_authors = viewer.manages || !settings.anonymous_authors;
    let reveal_reviewers = viewer.manages || !settings.anonymous_reviewers;
    let ids: Vec<i64> = submissions
        .iter()
        .map(|submission| submission.author_id)
        .chain(assessments.iter().map(|assessment| assessment.reviewer_id))
        .collect();
    let names = collaboration::names(&ids).await?;

    let mine = submissions.iter().find(|submission| submission.author_id == me);
    let received: Vec<Value> = match mine {
        Some(submission) if matches!(settings.phase.as_str(), "evaluation" | "closed") => assessments
            .iter()
            .filter(|assessment| assessment.submission_id == submission.id && assessment.assessed_at.is_some())
            .enumerate()
            .map(|(index, assessment)| {
                json!({
                    "reviewer": workshop::display_name(&names, assessment.reviewer_id, reveal_reviewers || assessment.reviewer_id == me, "Reviewer", index),
                    "grade": assessment.grade,
                    "feedback": assessment.feedback,
                    "scores": assessment.scores,
                })
            })
            .collect(),
        _ => Vec::new(),
    };

    let to_review: Vec<Value> = assessments
        .iter()
        .filter(|assessment| assessment.reviewer_id == me)
        .enumerate()
        .filter_map(|(index, assessment)| {
            let submission = submissions.iter().find(|submission| submission.id == assessment.submission_id)?;
            Some(json!({
                "id": assessment.id,
                "author": if submission.author_id == me { json!("Your own submission") } else { workshop::display_name(&names, submission.author_id, reveal_authors, "Submission", index) },
                "title": submission.title,
                "assessed": assessment.assessed_at.is_some(),
                "grade": assessment.grade,
            }))
        })
        .collect();

    let grades = if matches!(settings.phase.as_str(), "evaluation" | "closed") {
        let submission_grade = mine.and_then(|submission| submission.final_grade());
        let mine_assessed: Vec<f64> = assessments
            .iter()
            .filter(|assessment| assessment.reviewer_id == me && assessment.assessed_at.is_some())
            .filter_map(|assessment| assessment.grading_grade_override.or(assessment.grading_grade))
            .collect();
        let assessment_grade =
            (!mine_assessed.is_empty()).then(|| mine_assessed.iter().sum::<f64>() / mine_assessed.len() as f64);
        Some(
            json!({ "submission": submission_grade, "assessment": assessment_grade, "feedback": mine.and_then(|submission| submission.feedback.clone()) }),
        )
    } else {
        None
    };

    let examples = if settings.use_examples {
        workshop::examples(activity.id)
            .await?
            .into_iter()
            .map(|example| json!({ "id": example.id, "title": example.title, "html": render_markdown(&example.body) }))
            .collect()
    } else {
        Vec::new()
    };

    Ok(inertia::render(
        "collaboration/Workshop",
        props! {
            course => course_ref(&course),
            activity => activity_ref(&course, &activity),
            phase => json!({ "key": settings.phase, "label": workshop::phase_label(&settings.phase) }),
            strategy => settings.strategy,
            instructions => json!({
                "submission": settings.instructions_submission.as_deref().map(render_markdown),
                "assessment": settings.instructions_assessment.as_deref().map(render_markdown),
            }),
            submission => mine.map(|submission| json!({ "id": submission.id, "title": submission.title, "body": submission.body, "html": render_markdown(&submission.body) })),
            to_review,
            received,
            grades,
            examples,
            criteria => criteria.iter().map(|criterion| json!({ "id": criterion.id, "description": criterion.description, "max_score": criterion.max_score })).collect::<Vec<_>>(),
            can_submit => settings.phase == "submission" && viewer.enrolled,
            frame => frame(&course, &viewer).await?,
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct SubmissionForm {
    #[validate(required, min_length(2), max_length(255))]
    pub title: String,
    #[validate(required, max_length(100000))]
    pub body: String,
}

/// Creates or updates the learner's submission during the submission phase.
pub async fn store_submission(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    Valid(input): Valid<SubmissionForm>,
) -> laravel::Result<Redirect> {
    let (activity, viewer) = collaboration::open(user, &course, "workshop", collaborative_activity, false).await?;
    laravel::abort_unless(viewer.enrolled, 403)?;
    if workshop::settings(&activity).phase != "submission" {
        invalid!(body => "Submissions are closed in this phase.");
    }
    workshop::save_submission(&activity, &viewer.user, &input.title, &input.body, false).await?;
    collaboration::progress_changed(viewer.id(), &course).await?;
    toast("Submission saved.")?;
    Ok(back_to(&course, &activity))
}

/// The assessment form for one allocated review.
pub async fn edit_assessment(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    workshop_assessment: WorkshopAssessment,
) -> laravel::Result<Page> {
    let (activity, viewer) = collaboration::open(user, &course, "workshop", collaborative_activity, false).await?;
    let (assessment, submission) = allocated(&activity, &viewer, workshop_assessment).await?;
    let settings = workshop::settings(&activity);
    let criteria = workshop::criteria(activity.id).await?;
    let names = collaboration::names(&[submission.author_id]).await?;
    let reveal = viewer.manages || !settings.anonymous_authors || submission.author_id == viewer.id();
    let scores: HashMap<String, workshop::Score> =
        serde_json::from_value(assessment.scores.clone()).unwrap_or_default();

    Ok(inertia::render(
        "collaboration/WorkshopAssess",
        props! {
            course => course_ref(&course),
            activity => activity_ref(&course, &activity),
            assessment => json!({ "id": assessment.id, "feedback": assessment.feedback, "scores": scores, "assessed": assessment.assessed_at.is_some() }),
            submission => json!({
                "title": submission.title,
                "html": render_markdown(&submission.body),
                "author": workshop::display_name(&names, submission.author_id, reveal, "Submission", 0),
            }),
            strategy => settings.strategy,
            criteria => criteria.iter().map(|criterion| json!({
                "id": criterion.id,
                "description": criterion.description,
                "max_score": criterion.max_score,
                "weight": criterion.weight,
                "levels": workshop::levels(criterion),
            })).collect::<Vec<_>>(),
            instructions => settings.instructions_assessment.as_deref().map(render_markdown),
            editable => settings.phase == "assessment" || viewer.manages,
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct AssessmentForm {
    /// Criterion id → `{ score, comment }`, sent as JSON.
    #[validate(required, max_length(100000))]
    pub scores: String,
    #[validate(max_length(20000))]
    pub feedback: Option<String>,
}

pub async fn update_assessment(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    workshop_assessment: WorkshopAssessment,
    Valid(input): Valid<AssessmentForm>,
) -> laravel::Result<Redirect> {
    let (activity, viewer) = collaboration::open(user, &course, "workshop", collaborative_activity, false).await?;
    let (assessment, _) = allocated(&activity, &viewer, workshop_assessment).await?;
    if workshop::settings(&activity).phase != "assessment" && !viewer.manages {
        invalid!(scores => "Assessments are closed in this phase.");
    }
    let Ok(scores) = serde_json::from_str::<HashMap<String, workshop::Score>>(&input.scores) else {
        invalid!(scores => "The scores couldn't be read. Reload and try again.");
    };
    if let Err(message) = workshop::save_assessment(&activity, assessment, scores, input.feedback).await? {
        invalid!(scores => message);
    }
    toast("Assessment saved.")?;
    Ok(back_to(&course, &activity))
}

/// The assessment must be allocated to this viewer (staff may open any in their workshop).
async fn allocated(
    activity: &CollaborativeActivity,
    viewer: &collaboration::Viewer,
    assessment: WorkshopAssessment,
) -> laravel::Result<(WorkshopAssessment, crate::models::WorkshopSubmission)> {
    let submission = crate::models::WorkshopSubmission::find(assessment.submission_id)
        .await?
        .or_abort(404)?;
    laravel::abort_unless(submission.activity_id == activity.id, 404)?;
    laravel::abort_unless(assessment.reviewer_id == viewer.id() || viewer.manages, 404)?;
    Ok((assessment, submission))
}
