//! Workshop: peer assessment in phases. Learners submit work, assess the submissions allocated to
//! them against the teacher's criteria, and receive two grades — one for their submission (from
//! the assessments it got) and one for their assessing (how closely they agreed with their peers).

use std::collections::{HashMap, HashSet};

use laravel::db;
use laravel::model::{create, update};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::record_event;
use crate::actions::groups::Directory;
use crate::models::{CollaborativeActivity, Course, User, WorkshopAssessment, WorkshopCriterion, WorkshopSubmission};

pub const PHASES: &[&str] = &["setup", "submission", "assessment", "evaluation", "closed"];

pub fn phase_label(phase: &str) -> &'static str {
    match phase {
        "submission" => "Submission",
        "assessment" => "Assessment",
        "evaluation" => "Grading evaluation",
        "closed" => "Closed",
        _ => "Setup",
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub phase: String,
    /// `accumulative` (scored criteria), `rubric` (pick a level per criterion) or `comments` (no grade).
    pub strategy: String,
    pub reviewers: u32,
    pub self_assessment: bool,
    pub exclude_same_group: bool,
    pub anonymous_authors: bool,
    pub anonymous_reviewers: bool,
    pub use_examples: bool,
    /// How hard disagreement with the consensus is penalised when grading assessments (1 lenient – 5 strict).
    pub strictness: u32,
    pub instructions_submission: Option<String>,
    pub instructions_assessment: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            phase: "setup".to_owned(),
            strategy: "accumulative".to_owned(),
            reviewers: 3,
            self_assessment: false,
            exclude_same_group: false,
            anonymous_authors: true,
            anonymous_reviewers: true,
            use_examples: false,
            strictness: 2,
            instructions_submission: None,
            instructions_assessment: None,
        }
    }
}

pub fn settings(activity: &CollaborativeActivity) -> Settings {
    activity.config()
}

/// A rubric level: what the reviewer picks for a criterion under the rubric strategy.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Level {
    pub score: i32,
    pub definition: String,
}

pub async fn criteria(activity_id: i64) -> laravel::Result<Vec<WorkshopCriterion>> {
    WorkshopCriterion::query()
        .filter(WorkshopCriterion::activity_id.eq(activity_id))
        .order_by(WorkshopCriterion::position)
        .order_by(WorkshopCriterion::id)
        .get()
        .await
}

/// Moves the workshop to another phase. Entering grading evaluation or closing recalculates the
/// grades so the gradebook is current.
pub async fn change_phase(
    actor: &User,
    course: &Course,
    activity: &mut CollaborativeActivity,
    phase: &str,
) -> laravel::Result<()> {
    laravel::abort_unless(PHASES.contains(&phase), 422)?;
    let mut settings = settings(activity);
    if settings.phase == phase {
        return Ok(());
    }
    let from = std::mem::replace(&mut settings.phase, phase.to_owned());
    let value = CollaborativeActivity::with_settings(&settings);
    update!(activity { settings: value }).await?;

    if matches!(phase, "evaluation" | "closed") {
        calculate(course, activity).await?;
    }

    record_event(
        "workshop.phase_changed",
        course,
        activity,
        Some(actor.id),
        json!({ "from": from, "to": phase }),
        format!("{}:{}:{}", activity.id, phase, laravel::now().timestamp().as_second()),
    )
    .await
}

/// A reviewer's scores for one submission, as submitted.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Score {
    pub score: Option<f64>,
    pub comment: Option<String>,
}

/// The grade (0–100) an assessment gives, from its per-criterion scores. `None` under the
/// comments-only strategy, or when nothing was scored.
pub fn grade_of(strategy: &str, criteria: &[WorkshopCriterion], scores: &HashMap<String, Score>) -> Option<f64> {
    if strategy == "comments" || criteria.is_empty() {
        return None;
    }
    let (mut earned, mut weight) = (0.0, 0.0);
    for criterion in criteria {
        let max = match strategy {
            "rubric" => rubric_max(criterion),
            _ => f64::from(criterion.max_score.max(1)),
        };
        if max <= 0.0 {
            continue;
        }
        let w = f64::from(criterion.weight.max(0));
        let score = scores
            .get(&criterion.id.to_string())
            .and_then(|score| score.score)
            .unwrap_or(0.0)
            .clamp(0.0, max);
        earned += w * score / max;
        weight += w;
    }

    (weight > 0.0).then(|| (earned / weight * 100.0 * 100.0).round() / 100.0)
}

fn rubric_max(criterion: &WorkshopCriterion) -> f64 {
    levels(criterion)
        .iter()
        .map(|level| f64::from(level.score))
        .fold(0.0, f64::max)
}

pub fn levels(criterion: &WorkshopCriterion) -> Vec<Level> {
    serde_json::from_value(criterion.levels.clone()).unwrap_or_default()
}

/// Checks a submitted score sheet against the criteria and strategy, returning the cleaned scores.
pub fn validate_scores(
    strategy: &str,
    criteria: &[WorkshopCriterion],
    raw: &HashMap<String, Score>,
) -> Result<HashMap<String, Score>, String> {
    let mut clean = HashMap::new();
    for criterion in criteria {
        let key = criterion.id.to_string();
        let given = raw.get(&key).cloned().unwrap_or_default();
        let comment = given
            .comment
            .map(|comment| comment.trim().chars().take(5000).collect::<String>())
            .filter(|comment| !comment.is_empty());
        let score = match strategy {
            "comments" => None,
            "rubric" => {
                let Some(score) = given.score else {
                    return Err(format!("Choose a level for “{}”.", criterion.description));
                };
                if !levels(criterion).iter().any(|level| f64::from(level.score) == score) {
                    return Err(format!("Choose one of the levels for “{}”.", criterion.description));
                }
                Some(score)
            }
            _ => {
                let Some(score) = given.score else {
                    return Err(format!("Score “{}”.", criterion.description));
                };
                if !(0.0..=f64::from(criterion.max_score)).contains(&score) {
                    return Err(format!(
                        "Scores for “{}” go from 0 to {}.",
                        criterion.description, criterion.max_score
                    ));
                }
                Some(score)
            }
        };
        clean.insert(key, Score { score, comment });
    }
    Ok(clean)
}

/// Who may review whom, given the workshop's rules.
pub struct Pool {
    pub authors: Vec<i64>,
    pub reviewers: Vec<i64>,
    pub groups: HashMap<i64, Vec<i64>>,
}

/// Allocates `settings.reviewers` reviewers to every submission, balancing load. Existing
/// allocations are kept; with `reset` they are removed first (assessed ones always stay).
pub async fn allocate_random(course: &Course, activity: &CollaborativeActivity, reset: bool) -> laravel::Result<usize> {
    let settings = settings(activity);
    let submissions = real_submissions(activity.id).await?;
    let learners: Vec<i64> = super::learners(course.id).await?.iter().map(|user| user.id).collect();
    let directory = Directory::load(course.id).await?;

    if reset {
        let ids: Vec<i64> = submissions.iter().map(|submission| submission.id).collect();
        if !ids.is_empty() {
            WorkshopAssessment::query()
                .filter(WorkshopAssessment::submission_id.is_in(ids) & WorkshopAssessment::assessed_at.is_null())
                .delete()
                .await?;
        }
    }

    let existing = assessments_for(&submissions).await?;
    let mut load: HashMap<i64, usize> = learners.iter().map(|id| (*id, 0)).collect();
    for assessment in &existing {
        *load.entry(assessment.reviewer_id).or_default() += 1;
    }

    let mut created = 0;
    let mut order = submissions.clone();
    shuffle(&mut order);
    for submission in &order {
        let mut assigned: HashSet<i64> = existing
            .iter()
            .filter(|assessment| assessment.submission_id == submission.id)
            .map(|assessment| assessment.reviewer_id)
            .collect();
        if settings.self_assessment && !assigned.contains(&submission.author_id) {
            create_allocation(submission.id, submission.author_id).await?;
            assigned.insert(submission.author_id);
            created += 1;
        }
        let peers_needed = (settings.reviewers as usize).saturating_sub(
            assigned
                .iter()
                .filter(|reviewer| **reviewer != submission.author_id)
                .count(),
        );
        let author_groups = directory.groups_of(submission.author_id);

        let mut candidates: Vec<i64> = learners
            .iter()
            .copied()
            .filter(|id| *id != submission.author_id && !assigned.contains(id))
            .filter(|id| {
                !settings.exclude_same_group
                    || author_groups.is_empty()
                    || !directory
                        .groups_of(*id)
                        .iter()
                        .any(|group| author_groups.contains(group))
            })
            .collect();
        shuffle(&mut candidates);
        candidates.sort_by_key(|id| load.get(id).copied().unwrap_or(0));

        for reviewer in candidates.into_iter().take(peers_needed) {
            create_allocation(submission.id, reviewer).await?;
            *load.entry(reviewer).or_default() += 1;
            created += 1;
        }
    }

    Ok(created)
}

pub async fn create_allocation(submission_id: i64, reviewer_id: i64) -> laravel::Result<()> {
    let now = laravel::now().timestamp();
    db::query!(
        "INSERT INTO workshop_assessments (submission_id, reviewer_id, created_at, updated_at)
         VALUES ({submission_id}, {reviewer_id}, {now}, {now})
         ON CONFLICT (submission_id, reviewer_id) DO NOTHING"
    )
    .statement()
    .await?;
    Ok(())
}

/// Learner submissions (not the teacher's examples).
pub async fn real_submissions(activity_id: i64) -> laravel::Result<Vec<WorkshopSubmission>> {
    WorkshopSubmission::query()
        .filter(WorkshopSubmission::activity_id.eq(activity_id) & WorkshopSubmission::example.eq(false))
        .order_by(WorkshopSubmission::id)
        .get()
        .await
}

pub async fn examples(activity_id: i64) -> laravel::Result<Vec<WorkshopSubmission>> {
    WorkshopSubmission::query()
        .filter(WorkshopSubmission::activity_id.eq(activity_id) & WorkshopSubmission::example.eq(true))
        .order_by(WorkshopSubmission::id)
        .get()
        .await
}

pub async fn assessments_for(submissions: &[WorkshopSubmission]) -> laravel::Result<Vec<WorkshopAssessment>> {
    let ids: Vec<i64> = submissions.iter().map(|submission| submission.id).collect();
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    WorkshopAssessment::query()
        .filter(WorkshopAssessment::submission_id.is_in(ids))
        .order_by(WorkshopAssessment::id)
        .get()
        .await
}

/// Recalculates both grades for every participant and writes them to the gradebook.
///
/// Submission grade: the weighted mean of the grades its assessments gave. Assessment grade: for
/// each assessment, how close it came to the submission's consensus (the mean of the other
/// assessments, or of all when it's the only one), penalised by `strictness`; a reviewer's
/// overall assessment grade is the mean over their assessments.
pub async fn calculate(course: &Course, activity: &CollaborativeActivity) -> laravel::Result<()> {
    let settings = settings(activity);
    let submissions = real_submissions(activity.id).await?;
    let assessments = assessments_for(&submissions).await?;
    let strictness = f64::from(settings.strictness.clamp(1, 5));

    for submission in &submissions {
        let given: Vec<&WorkshopAssessment> = assessments
            .iter()
            .filter(|assessment| assessment.submission_id == submission.id && assessment.grade.is_some())
            .collect();
        let grade = weighted_mean(&given);
        if submission.grade != grade {
            let mut submission = submission.clone();
            update!(submission { grade }).await?;
        }

        for assessment in &given {
            let others: Vec<&WorkshopAssessment> = given
                .iter()
                .copied()
                .filter(|other| other.id != assessment.id)
                .collect();
            let consensus = if others.is_empty() {
                None
            } else {
                weighted_mean(&others)
            };
            let grading_grade = match (assessment.grade, consensus) {
                (Some(own), Some(consensus)) => Some((100.0 - (own - consensus).abs() * strictness).clamp(0.0, 100.0)),
                (Some(_), None) => Some(100.0),
                _ => None,
            };
            if assessment.grading_grade != grading_grade {
                let mut assessment = (*assessment).clone();
                update!(assessment { grading_grade }).await?;
            }
        }
    }

    let refreshed = assessments_for(&submissions).await?;
    let refreshed_submissions = real_submissions(activity.id).await?;
    let learners: Vec<i64> = super::learners(course.id).await?.iter().map(|user| user.id).collect();
    for user_id in learners {
        let submission_grade = refreshed_submissions
            .iter()
            .find(|submission| submission.author_id == user_id)
            .and_then(WorkshopSubmission::final_grade);
        super::record_grade(activity.assessment_id, user_id, submission_grade).await?;

        let mine: Vec<f64> = refreshed
            .iter()
            .filter(|assessment| assessment.reviewer_id == user_id && assessment.assessed_at.is_some())
            .filter_map(|assessment| assessment.grading_grade_override.or(assessment.grading_grade))
            .collect();
        let assessing_grade = (!mine.is_empty()).then(|| mine.iter().sum::<f64>() / mine.len() as f64);
        super::record_grade(activity.secondary_assessment_id, user_id, assessing_grade).await?;
    }

    Ok(())
}

fn weighted_mean(assessments: &[&WorkshopAssessment]) -> Option<f64> {
    let (mut total, mut weight) = (0.0, 0.0);
    for assessment in assessments {
        let Some(grade) = assessment.grade else { continue };
        let w = f64::from(assessment.weight.max(0));
        total += grade * w;
        weight += w;
    }
    (weight > 0.0).then(|| (total / weight * 100.0).round() / 100.0)
}

/// Saves a reviewer's assessment. Only the allocated reviewer may write it, only in the
/// assessment phase (staff may assess any time).
pub async fn save_assessment(
    activity: &CollaborativeActivity,
    mut assessment: WorkshopAssessment,
    scores: HashMap<String, Score>,
    feedback: Option<String>,
) -> laravel::Result<Result<WorkshopAssessment, String>> {
    let settings = settings(activity);
    let criteria = criteria(activity.id).await?;
    let scores = match validate_scores(&settings.strategy, &criteria, &scores) {
        Ok(scores) => scores,
        Err(message) => return Ok(Err(message)),
    };
    let grade = grade_of(&settings.strategy, &criteria, &scores);
    let scores = serde_json::to_value(&scores).map_err(laravel::Error::from)?;
    let feedback = feedback
        .map(|feedback| feedback.trim().to_owned())
        .filter(|feedback| !feedback.is_empty());

    update!(assessment {
        scores,
        grade,
        feedback,
        assessed_at: Some(laravel::now().timestamp()),
    })
    .await?;

    Ok(Ok(assessment))
}

/// Creates or updates a learner's own submission while the submission phase is open.
pub async fn save_submission(
    activity: &CollaborativeActivity,
    author: &User,
    title: &str,
    body: &str,
    example: bool,
) -> laravel::Result<WorkshopSubmission> {
    let existing = if example {
        None
    } else {
        WorkshopSubmission::query()
            .filter(
                WorkshopSubmission::activity_id.eq(activity.id)
                    & WorkshopSubmission::author_id.eq(author.id)
                    & WorkshopSubmission::example.eq(false),
            )
            .first()
            .await?
    };

    match existing {
        Some(mut submission) => {
            update!(submission {
                title: title.trim(),
                body
            })
            .await?;
            Ok(submission)
        }
        None => {
            create!(WorkshopSubmission {
                activity_id: activity.id,
                author_id: author.id,
                title: title.trim(),
                body,
                example,
            })
            .await
        }
    }
}

/// How each participant shows up to a viewer: anonymous labels unless they may see names.
pub fn display_name(names: &HashMap<i64, String>, user_id: i64, reveal: bool, label: &str, index: usize) -> Value {
    if reveal {
        json!(names.get(&user_id).cloned().unwrap_or_else(|| "Unknown".to_owned()))
    } else {
        json!(format!("{label} {}", index + 1))
    }
}

fn shuffle<T>(items: &mut [T]) {
    for index in (1..items.len()).rev() {
        let mut bytes = [0u8; 8];
        let random = match getrandom::fill(&mut bytes) {
            Ok(()) => u64::from_le_bytes(bytes),
            Err(_) => index as u64,
        };
        items.swap(index, (random % (index as u64 + 1)) as usize);
    }
}
