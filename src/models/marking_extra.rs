use laravel::model::model;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

/// Where a submission sits in the marking workflow. Learners only see a mark once it is released.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum WorkflowState {
    #[default]
    NotMarked,
    InMarking,
    ReadyForReview,
    InReview,
    ReadyForRelease,
    Released,
}

impl WorkflowState {
    pub const ALL: [Self; 6] = [
        Self::NotMarked,
        Self::InMarking,
        Self::ReadyForReview,
        Self::InReview,
        Self::ReadyForRelease,
        Self::Released,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::NotMarked => "Not marked",
            Self::InMarking => "In marking",
            Self::ReadyForReview => "Marking completed",
            Self::InReview => "In review",
            Self::ReadyForRelease => "Ready for release",
            Self::Released => "Released",
        }
    }
}

/// How several markers' marks become the agreed grade.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ModerationMethod {
    Average,
    Highest,
    #[default]
    Moderator,
}

/// When a learner may hand in again after their work is marked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ReopenMethod {
    /// Any number of attempts up to the attempt limit.
    #[default]
    AttemptLimit,
    Never,
    Manual,
    UntilPass,
}

/// How a gradebook category combines its items.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Aggregation {
    /// Follow the gradebook's equal/points toggle.
    #[default]
    Inherit,
    /// Every item counts equally.
    Mean,
    /// Sum of points earned over points available; missing work counts as zero.
    Natural,
    /// Items weighted by their maximum points, ignoring items not graded yet.
    SimpleWeightedMean,
    /// Items weighted by the weight the teacher gives each one.
    WeightedMean,
}

/// A non-numeric scale such as "Not yet / Achieved / Excellent", lowest item first.
#[model]
pub struct GradeScale {
    pub id: i64,
    pub organization_id: Option<i64>,
    pub course_id: Option<i64>,
    pub name: String,
    #[default]
    pub items: serde_json::Value,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl GradeScale {
    pub fn labels(&self) -> Vec<String> {
        self.items
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|item| item.as_str().map(str::to_owned))
            .collect()
    }

    /// The percentage a scale position stands for: the lowest item is 0%, the highest 100%.
    pub fn percent(&self, value: i32) -> i32 {
        let steps = self.labels().len() as i32 - 1;
        if steps <= 0 {
            return 0;
        }
        (value.clamp(0, steps) * 100 + steps / 2) / steps
    }

    pub fn label(&self, value: i32) -> Option<String> {
        self.labels().get(usize::try_from(value).ok()?).cloned()
    }

    /// The scale position nearest to a percentage, for displaying overridden or averaged grades.
    pub fn nearest(&self, percent: i32) -> i32 {
        let steps = self.labels().len() as i32 - 1;
        if steps <= 0 {
            return 0;
        }
        (percent.clamp(0, 100) * steps + 50) / 100
    }
}

/// An organisation- or course-level outcome graded on a scale for each activity that uses it.
#[model]
pub struct GradeOutcome {
    pub id: i64,
    pub organization_id: Option<i64>,
    pub course_id: Option<i64>,
    pub short_name: String,
    pub full_name: String,
    pub scale_id: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct AssessmentOutcome {
    pub id: i64,
    pub assessment_id: i64,
    pub outcome_id: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct OutcomeRating {
    pub id: i64,
    pub assessment_id: i64,
    pub outcome_id: i64,
    pub user_id: i64,
    pub scale_value: i32,
    pub rated_by_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// A team for a group assignment. Kept behind `actions::assessments::teams` so course groups can
/// replace it without touching the marking code.
#[model]
pub struct AssessmentTeam {
    pub id: i64,
    pub assessment_id: i64,
    pub name: String,
    pub cohort_id: Option<i64>,
    pub course_group_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct AssessmentTeamMember {
    pub id: i64,
    pub assessment_id: i64,
    pub team_id: i64,
    pub user_id: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// The stable anonymous number a learner carries while an assessment is blind marked.
#[model]
pub struct AssessmentParticipant {
    pub id: i64,
    pub assessment_id: i64,
    pub user_id: i64,
    pub number: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// One marker's independent mark for a submission.
#[model]
pub struct SubmissionMarker {
    pub id: i64,
    pub submission_id: i64,
    pub marker_id: i64,
    pub score: Option<i32>,
    pub scale_value: Option<i32>,
    pub feedback: Option<String>,
    pub graded_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum FileRole {
    #[default]
    Submission,
    Draft,
    Feedback,
}

/// A file handed in with a submission or draft, or attached by a marker as feedback.
#[model]
pub struct AssessmentFile {
    pub id: i64,
    pub assessment_id: i64,
    pub attempt_id: Option<i64>,
    pub submission_id: Option<i64>,
    pub uploaded_by_id: Option<i64>,
    #[default]
    pub role: FileRole,
    #[serde(skip)]
    pub path: String,
    pub name: String,
    #[default]
    pub size: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl AssessmentFile {
    pub fn extension(&self) -> String {
        self.name
            .rsplit_once('.')
            .map(|(_, ext)| ext.to_lowercase())
            .unwrap_or_default()
    }

    pub fn is_pdf(&self) -> bool {
        self.extension() == "pdf"
    }

    pub fn media_kind(&self) -> Option<&'static str> {
        match self.extension().as_str() {
            "mp3" | "m4a" | "wav" | "ogg" | "oga" => Some("audio"),
            "mp4" | "webm" | "mov" => Some("video"),
            _ => None,
        }
    }
}

/// A marker's annotations on one page of a submitted PDF, stored as JSON drawing items.
#[model]
pub struct SubmissionAnnotation {
    pub id: i64,
    pub file_id: i64,
    pub page: i32,
    #[default]
    pub items: serde_json::Value,
    pub updated_by_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// Per-learner or per-team exceptions to an assessment's dates, time limit, and attempts.
#[model]
pub struct AssessmentOverride {
    pub id: i64,
    pub assessment_id: i64,
    pub user_id: Option<i64>,
    pub team_id: Option<i64>,
    pub due_at: Option<Timestamp>,
    pub closes_at: Option<Timestamp>,
    pub time_limit_minutes: Option<i32>,
    pub max_attempts: Option<i32>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// A gradebook value set by hand. `item_key` is `assessment:<id>` or `course` for the course total.
#[model]
pub struct GradeOverride {
    pub id: i64,
    pub course_id: i64,
    pub assessment_id: Option<i64>,
    pub user_id: i64,
    pub item_key: String,
    pub score: Option<i32>,
    #[default]
    pub locked: bool,
    pub feedback: Option<String>,
    pub overridden_by_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl GradeOverride {
    pub fn key_for(assessment_id: Option<i64>) -> String {
        assessment_id.map_or_else(|| "course".to_owned(), |id| format!("assessment:{id}"))
    }
}

/// Every change to a learner's grade, for the gradebook audit trail.
#[model(table = "grade_history")]
pub struct GradeHistory {
    pub id: i64,
    pub course_id: i64,
    pub assessment_id: Option<i64>,
    pub user_id: i64,
    pub submission_id: Option<i64>,
    pub action: String,
    pub old_score: Option<i32>,
    pub new_score: Option<i32>,
    pub actor_id: Option<i64>,
    pub note: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
