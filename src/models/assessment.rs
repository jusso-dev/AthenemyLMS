use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Course, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum AssessmentType {
    Quiz,
    Assignment,
    Survey,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum QuestionType {
    MultipleChoice,
    MultipleSelect,
    TrueFalse,
    ShortAnswer,
    LongAnswer,
}

impl QuestionType {
    pub fn is_auto_graded(self) -> bool {
        !matches!(self, Self::LongAnswer)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum FeedbackMode {
    Immediate,
    AfterPassing,
    AfterClose,
    Hidden,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum GradingMethod {
    Highest,
    Latest,
    First,
    Average,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum SubmissionStatus {
    Submitted,
    Graded,
    Returned,
}

#[model]
pub struct Assessment {
    pub id: i64,
    pub course_id: i64,
    pub section_id: Option<i64>,
    pub question_bank_id: Option<i64>,
    pub title: String,
    pub description: Option<String>,
    #[default]
    #[serde(rename = "type")]
    #[column("type")]
    pub kind: AssessmentType,
    #[default]
    pub passing_score: i32,
    #[default]
    pub required_for_completion: bool,
    pub max_attempts: Option<i32>,
    pub time_limit_minutes: Option<i32>,
    #[default]
    pub feedback_mode: FeedbackMode,
    #[default]
    pub grading_method: GradingMethod,
    #[default]
    pub shuffle_questions: bool,
    pub random_question_count: Option<i32>,
    pub opens_at: Option<Timestamp>,
    pub closes_at: Option<Timestamp>,
    #[default]
    pub position: i32,
    pub grade_category_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub course: BelongsTo<Course>,
    #[has_many]
    pub questions: HasMany<AssessmentQuestion>,
}

#[model]
pub struct AssessmentQuestion {
    pub id: i64,
    pub assessment_id: i64,
    #[default]
    #[serde(rename = "type")]
    #[column("type")]
    pub kind: QuestionType,
    pub prompt: String,
    #[default]
    pub options: serde_json::Value,
    #[default]
    #[serde(skip)]
    pub correct_answers: serde_json::Value,
    pub explanation: Option<String>,
    #[default]
    pub points: i32,
    #[default]
    pub position: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub assessment: BelongsTo<Assessment>,
}

#[model(table = "rubric_criteria")]
pub struct RubricCriterion {
    pub id: i64,
    pub assessment_id: i64,
    pub title: String,
    pub description: Option<String>,
    #[default]
    pub points: i32,
    #[default]
    pub levels: serde_json::Value,
    #[default]
    pub position: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct AssessmentAttempt {
    pub id: i64,
    pub assessment_id: i64,
    pub user_id: i64,
    pub attempt_number: i32,
    #[default]
    pub question_ids: serde_json::Value,
    #[default]
    pub started_at: Timestamp,
    pub deadline_at: Option<Timestamp>,
    pub submitted_at: Option<Timestamp>,
    #[default]
    pub answers: serde_json::Value,
    #[serde(skip)]
    pub question_snapshot: Option<serde_json::Value>,
    #[default]
    pub is_preview: bool,
}

#[model]
pub struct AssessmentSubmission {
    pub id: i64,
    pub assessment_id: i64,
    pub user_id: i64,
    pub attempt_id: Option<i64>,
    #[default]
    pub attempt_number: i32,
    #[default]
    pub answers: serde_json::Value,
    pub response_text: Option<String>,
    pub file_url: Option<String>,
    #[default]
    pub score: i32,
    #[default]
    pub passed: bool,
    #[default]
    pub status: SubmissionStatus,
    pub feedback: Option<String>,
    pub rubric_scores: Option<serde_json::Value>,
    pub graded_by_id: Option<i64>,
    pub graded_at: Option<Timestamp>,
    #[default]
    pub question_scores: serde_json::Value,
    #[default]
    pub is_preview: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub assessment: BelongsTo<Assessment>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}

#[model]
pub struct QuestionBank {
    pub id: i64,
    pub organization_id: Option<i64>,
    pub course_id: Option<i64>,
    pub title: String,
    pub description: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub questions: HasMany<QuestionBankQuestion>,
}

#[model]
pub struct QuestionBankQuestion {
    pub id: i64,
    pub question_bank_id: i64,
    #[default]
    #[serde(rename = "type")]
    #[column("type")]
    pub kind: QuestionType,
    pub prompt: String,
    #[default]
    pub options: serde_json::Value,
    #[default]
    pub correct_answers: serde_json::Value,
    #[default]
    pub points: i32,
    #[default]
    pub tags: serde_json::Value,
    pub explanation: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(Assessment)]
pub struct AssessmentFactory;

impl AssessmentFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Assessment> {
        create!(Assessment {
            course: Course::factory().published(),
            title: fake.sentence(),
        })
    }

    pub fn assignment(self) -> Self {
        self.state(|assessment, _| assessment.kind(AssessmentType::Assignment))
    }
}

#[factory(AssessmentQuestion)]
pub struct AssessmentQuestionFactory;

impl AssessmentQuestionFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<AssessmentQuestion> {
        create!(AssessmentQuestion {
            assessment: Assessment::factory(),
            prompt: fake.sentence(),
            options: serde_json::json!(["Right", "Wrong"]),
            correct_answers: serde_json::json!([0]),
        })
    }

    pub fn essay(self) -> Self {
        self.state(|question, _| {
            question
                .kind(QuestionType::LongAnswer)
                .options(serde_json::json!([]))
                .correct_answers(serde_json::json!([]))
        })
    }
}
