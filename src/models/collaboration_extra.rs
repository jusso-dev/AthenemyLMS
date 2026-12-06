use laravel::model::model;
use laravel::time::Timestamp;
use serde::Serialize;
use serde::de::DeserializeOwned;

/// One of Moodle's collaborative activities (workshop, glossary, wiki, choice, feedback, database
/// or H5P). `kind` names the outline activity kind and `settings` holds that kind's options.
#[model]
pub struct CollaborativeActivity {
    pub id: i64,
    pub course_id: i64,
    pub section_id: Option<i64>,
    pub kind: String,
    pub title: String,
    pub intro: Option<String>,
    #[default]
    pub position: i32,
    #[default]
    pub settings: serde_json::Value,
    pub opens_at: Option<Timestamp>,
    pub closes_at: Option<Timestamp>,
    pub assessment_id: Option<i64>,
    pub secondary_assessment_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl CollaborativeActivity {
    /// The kind's typed settings; unknown or missing keys fall back to their defaults.
    pub fn config<T: DeserializeOwned + Default>(&self) -> T {
        serde_json::from_value(self.settings.clone()).unwrap_or_default()
    }

    pub fn with_settings<T: Serialize>(settings: &T) -> serde_json::Value {
        serde_json::to_value(settings).unwrap_or_default()
    }

    pub fn is_open(&self, now: Timestamp) -> bool {
        self.opens_at.is_none_or(|at| at <= now) && self.closes_at.is_none_or(|at| at > now)
    }

    pub fn is_closed(&self, now: Timestamp) -> bool {
        self.closes_at.is_some_and(|at| at <= now)
    }
}

#[model]
pub struct WorkshopCriterion {
    pub id: i64,
    pub activity_id: i64,
    pub description: String,
    #[default]
    pub max_score: i32,
    #[default]
    pub weight: i32,
    #[default]
    pub levels: serde_json::Value,
    #[default]
    pub position: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct WorkshopSubmission {
    pub id: i64,
    pub activity_id: i64,
    pub author_id: i64,
    pub title: String,
    pub body: String,
    #[default]
    pub example: bool,
    pub grade: Option<f64>,
    pub grade_override: Option<f64>,
    pub feedback: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl WorkshopSubmission {
    pub fn final_grade(&self) -> Option<f64> {
        self.grade_override.or(self.grade)
    }
}

#[model]
pub struct WorkshopAssessment {
    pub id: i64,
    pub submission_id: i64,
    pub reviewer_id: i64,
    pub grade: Option<f64>,
    #[default]
    pub scores: serde_json::Value,
    pub feedback: Option<String>,
    pub grading_grade: Option<f64>,
    pub grading_grade_override: Option<f64>,
    #[default]
    pub weight: i32,
    pub assessed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct GlossaryCategory {
    pub id: i64,
    pub activity_id: i64,
    pub name: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct GlossaryEntry {
    pub id: i64,
    pub activity_id: i64,
    pub author_id: i64,
    pub concept: String,
    pub definition: String,
    #[default]
    pub aliases: serde_json::Value,
    #[default]
    pub category_ids: serde_json::Value,
    #[default]
    pub approved: bool,
    pub approved_at: Option<Timestamp>,
    pub approved_by_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl GlossaryEntry {
    pub fn alias_list(&self) -> Vec<String> {
        serde_json::from_value(self.aliases.clone()).unwrap_or_default()
    }

    pub fn category_list(&self) -> Vec<i64> {
        serde_json::from_value(self.category_ids.clone()).unwrap_or_default()
    }
}

/// A 1–5 rating a course member gave a glossary or database entry.
#[model]
pub struct ActivityRating {
    pub id: i64,
    pub activity_id: i64,
    pub item_type: String,
    pub item_id: i64,
    pub user_id: i64,
    pub rating: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct ActivityComment {
    pub id: i64,
    pub activity_id: i64,
    pub item_type: String,
    pub item_id: i64,
    pub user_id: i64,
    pub body: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// One wiki instance: the shared collaborative wiki (`group_id` and `user_id` 0), a group's wiki,
/// or one learner's individual wiki.
#[model]
pub struct WikiSubwiki {
    pub id: i64,
    pub activity_id: i64,
    #[default]
    pub group_id: i64,
    #[default]
    pub user_id: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct WikiPage {
    pub id: i64,
    pub subwiki_id: i64,
    pub title: String,
    #[default]
    pub body: String,
    #[default]
    pub version: i32,
    pub locked_by_id: Option<i64>,
    pub locked_until: Option<Timestamp>,
    pub updated_by_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct WikiVersion {
    pub id: i64,
    pub page_id: i64,
    pub version: i32,
    pub body: String,
    pub author_id: Option<i64>,
    pub note: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct ChoiceOption {
    pub id: i64,
    pub activity_id: i64,
    pub text: String,
    pub max_answers: Option<i32>,
    #[default]
    pub position: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct ChoiceAnswer {
    pub id: i64,
    pub activity_id: i64,
    pub option_id: i64,
    pub user_id: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct FeedbackQuestion {
    pub id: i64,
    pub activity_id: i64,
    pub kind: String,
    pub label: String,
    #[default]
    pub options: serde_json::Value,
    #[default]
    pub required: bool,
    #[default]
    pub position: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl FeedbackQuestion {
    pub fn option_list(&self) -> Vec<String> {
        serde_json::from_value(self.options.clone()).unwrap_or_default()
    }
}

/// A submitted feedback form. Anonymous responses never store who sent them.
#[model]
pub struct FeedbackResponse {
    pub id: i64,
    pub activity_id: i64,
    pub user_id: Option<i64>,
    #[default]
    pub answers: serde_json::Value,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct FeedbackCompletion {
    pub id: i64,
    pub activity_id: i64,
    pub user_id: i64,
    #[default]
    pub submissions: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct DatabaseField {
    pub id: i64,
    pub activity_id: i64,
    pub name: String,
    pub kind: String,
    pub description: Option<String>,
    #[default]
    pub required: bool,
    #[default]
    pub options: serde_json::Value,
    #[default]
    pub position: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl DatabaseField {
    pub fn option_list(&self) -> Vec<String> {
        serde_json::from_value(self.options.clone()).unwrap_or_default()
    }
}

#[model]
pub struct DatabaseEntry {
    pub id: i64,
    pub activity_id: i64,
    pub user_id: i64,
    #[default]
    pub approved: bool,
    #[default]
    pub content: serde_json::Value,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct H5pAttempt {
    pub id: i64,
    pub activity_id: i64,
    pub user_id: i64,
    #[default]
    pub completed: bool,
    pub score: Option<f64>,
    pub max_score: Option<f64>,
    pub scaled: Option<f64>,
    pub success: Option<bool>,
    #[default]
    pub statements: i32,
    pub completed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct H5pSession {
    pub id: i64,
    pub activity_id: i64,
    pub user_id: i64,
    pub token_hash: String,
    pub expires_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
