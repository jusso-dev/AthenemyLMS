//! Feedback: a teacher-built survey with choice, rating, text, numeric and info questions,
//! anonymous or named responses, optional repeat submissions, and analysed results.

use std::collections::HashMap;

use laravel::db;
use laravel::model::create;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::record_event;
use crate::models::{CollaborativeActivity, Course, FeedbackCompletion, FeedbackQuestion, FeedbackResponse, User};

pub const KINDS: &[&str] = &[
    "multiple_choice",
    "multiple_answer",
    "rating",
    "short_text",
    "long_text",
    "numeric",
    "info",
];

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub anonymous: bool,
    pub multiple_submissions: bool,
    /// Learners can see the aggregated results after responding.
    pub results_to_learners: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            anonymous: true,
            multiple_submissions: false,
            results_to_learners: false,
        }
    }
}

pub async fn questions(activity_id: i64) -> laravel::Result<Vec<FeedbackQuestion>> {
    FeedbackQuestion::query()
        .filter(FeedbackQuestion::activity_id.eq(activity_id))
        .order_by(FeedbackQuestion::position)
        .order_by(FeedbackQuestion::id)
        .get()
        .await
}

pub async fn submissions_by(activity_id: i64, user_id: i64) -> laravel::Result<i32> {
    Ok(FeedbackCompletion::query()
        .filter(FeedbackCompletion::activity_id.eq(activity_id) & FeedbackCompletion::user_id.eq(user_id))
        .first()
        .await?
        .map_or(0, |completion| completion.submissions))
}

/// Validates raw answers (question id → value) against the questions. Returns cleaned answers or
/// a field error keyed by question id.
pub fn validate(
    questions: &[FeedbackQuestion],
    raw: &HashMap<String, Value>,
) -> Result<HashMap<String, Value>, (String, String)> {
    let mut clean = HashMap::new();
    for question in questions.iter().filter(|question| question.kind != "info") {
        let key = question.id.to_string();
        let value = raw.get(&key).cloned().unwrap_or(Value::Null);
        let empty = match &value {
            Value::Null => true,
            Value::String(text) => text.trim().is_empty(),
            Value::Array(items) => items.is_empty(),
            _ => false,
        };
        if empty {
            if question.required {
                return Err((key, "Answer this question.".into()));
            }
            continue;
        }
        let options = question.option_list();
        let cleaned = match question.kind.as_str() {
            "multiple_choice" => {
                let text = as_text(&value);
                if !options.contains(&text) {
                    return Err((key, "Choose one of the options.".into()));
                }
                json!(text)
            }
            "multiple_answer" => {
                let picked: Vec<String> = match &value {
                    Value::Array(items) => items.iter().map(as_text).collect(),
                    other => vec![as_text(other)],
                };
                if picked.iter().any(|item| !options.contains(item)) {
                    return Err((key, "Choose from the options.".into()));
                }
                json!(picked)
            }
            "rating" => {
                let scale = scale_max(question);
                match as_text(&value).parse::<i64>() {
                    Ok(n) if (1..=scale).contains(&n) => json!(n),
                    _ => return Err((key, format!("Rate from 1 to {scale}."))),
                }
            }
            "numeric" => match as_text(&value).trim().parse::<f64>() {
                Ok(n) if n.is_finite() && n.abs() < 1e12 => json!(n),
                _ => return Err((key, "Enter a number.".into())),
            },
            "short_text" => json!(as_text(&value).trim().chars().take(255).collect::<String>()),
            _ => json!(as_text(&value).trim().chars().take(10_000).collect::<String>()),
        };
        clean.insert(key, cleaned);
    }
    Ok(clean)
}

fn as_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

pub fn scale_max(question: &FeedbackQuestion) -> i64 {
    question
        .option_list()
        .first()
        .and_then(|value| value.parse::<i64>().ok())
        .filter(|max| (2..=10).contains(max))
        .unwrap_or(5)
}

/// Stores a response. Anonymous feedback stores no user id on the response; only a per-learner
/// counter records that they responded.
pub async fn submit(
    course: &Course,
    activity: &CollaborativeActivity,
    user: &User,
    answers: HashMap<String, Value>,
) -> laravel::Result<Result<(), String>> {
    let settings: Settings = activity.config();
    if !activity.is_open(laravel::now().timestamp()) {
        return Ok(Err("This feedback isn't open.".into()));
    }
    let (activity_id, user_id) = (activity.id, user.id);
    let answers = serde_json::to_value(answers).map_err(laravel::Error::from)?;
    let stored_user = (!settings.anonymous).then_some(user.id);

    let allowed = db::transaction(async |tx| {
        let now = laravel::now().timestamp();
        db::query!(
            tx,
            "INSERT INTO feedback_completions (activity_id, user_id, submissions, created_at, updated_at)
             VALUES ({activity_id}, {user_id}, 0, {now}, {now})
             ON CONFLICT (activity_id, user_id) DO NOTHING"
        )
        .statement()
        .await?;
        let count = db::query!(
            tx,
            "SELECT submissions FROM feedback_completions WHERE activity_id = {activity_id} AND user_id = {user_id} FOR UPDATE"
        )
        .scalar::<i32>()
        .await?
        .unwrap_or(0);
        if count > 0 && !settings.multiple_submissions {
            return Ok(false);
        }
        db::query!(
            tx,
            "UPDATE feedback_completions SET submissions = submissions + 1, updated_at = {now}
             WHERE activity_id = {activity_id} AND user_id = {user_id}"
        )
        .update()
        .await?;
        db::query!(
            tx,
            "INSERT INTO feedback_responses (activity_id, user_id, answers, created_at, updated_at)
             VALUES ({activity_id}, {stored_user}, {answers}, {now}, {now})"
        )
        .statement()
        .await?;
        Ok(true)
    })
    .await?;
    if !allowed {
        return Ok(Err("You've already responded.".into()));
    }

    let count = submissions_by(activity.id, user.id).await?;
    record_event(
        "feedback.submitted",
        course,
        activity,
        (!settings.anonymous).then_some(user.id),
        json!({ "anonymous": settings.anonymous }),
        format!("{}:{}:{}", activity.id, user.id, count),
    )
    .await?;
    super::progress_changed(user.id, course).await?;
    Ok(Ok(()))
}

#[derive(Clone, Debug, Serialize)]
pub struct Bar {
    pub label: String,
    pub count: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct QuestionResult {
    pub id: i64,
    pub kind: String,
    pub label: String,
    pub answered: i64,
    pub bars: Vec<Bar>,
    pub average: Option<f64>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// Free-text answers, newest first; never attributed on anonymous feedback.
    pub texts: Vec<String>,
}

pub async fn responses(activity_id: i64) -> laravel::Result<Vec<FeedbackResponse>> {
    FeedbackResponse::query()
        .filter(FeedbackResponse::activity_id.eq(activity_id))
        .order_by(FeedbackResponse::id)
        .get()
        .await
}

pub fn analyse(questions: &[FeedbackQuestion], responses: &[FeedbackResponse]) -> Vec<QuestionResult> {
    questions
        .iter()
        .filter(|question| question.kind != "info")
        .map(|question| {
            let key = question.id.to_string();
            let values: Vec<&Value> = responses
                .iter()
                .filter_map(|response| response.answers.get(&key))
                .filter(|value| !value.is_null())
                .collect();
            let mut bars = Vec::new();
            let mut numbers = Vec::new();
            let mut texts = Vec::new();
            match question.kind.as_str() {
                "multiple_choice" | "multiple_answer" => {
                    for option in question.option_list() {
                        let count = values
                            .iter()
                            .filter(|value| match value {
                                Value::Array(items) => items.iter().any(|item| item.as_str() == Some(option.as_str())),
                                other => other.as_str() == Some(option.as_str()),
                            })
                            .count() as i64;
                        bars.push(Bar { label: option, count });
                    }
                }
                "rating" => {
                    for n in 1..=scale_max(question) {
                        let count = values.iter().filter(|value| value.as_i64() == Some(n)).count() as i64;
                        bars.push(Bar {
                            label: n.to_string(),
                            count,
                        });
                    }
                    numbers = values.iter().filter_map(|value| value.as_f64()).collect();
                }
                "numeric" => numbers = values.iter().filter_map(|value| value.as_f64()).collect(),
                _ => {
                    texts = values
                        .iter()
                        .rev()
                        .filter_map(|value| value.as_str().map(str::to_owned))
                        .take(200)
                        .collect()
                }
            }
            let average = (!numbers.is_empty())
                .then(|| (numbers.iter().sum::<f64>() / numbers.len() as f64 * 100.0).round() / 100.0);
            QuestionResult {
                id: question.id,
                kind: question.kind.clone(),
                label: question.label.clone(),
                answered: values.len() as i64,
                bars,
                average,
                min: numbers.iter().copied().reduce(f64::min),
                max: numbers.iter().copied().reduce(f64::max),
                texts,
            }
        })
        .collect()
}

/// One row per response; the respondent column is only present for named feedback.
pub fn export_rows(
    settings: &Settings,
    questions: &[FeedbackQuestion],
    responses: &[FeedbackResponse],
    names: &HashMap<i64, String>,
) -> Vec<Vec<String>> {
    let asked: Vec<&FeedbackQuestion> = questions.iter().filter(|question| question.kind != "info").collect();
    let mut header = vec!["Response".to_owned(), "Submitted".to_owned()];
    if !settings.anonymous {
        header.push("Respondent".to_owned());
    }
    header.extend(asked.iter().map(|question| question.label.clone()));

    let mut rows = vec![header];
    for (index, response) in responses.iter().enumerate() {
        let mut row = vec![
            (index + 1).to_string(),
            response.created_at.strftime("%Y-%m-%d %H:%M").to_string(),
        ];
        if !settings.anonymous {
            row.push(
                response
                    .user_id
                    .and_then(|id| names.get(&id).cloned())
                    .unwrap_or_default(),
            );
        }
        for question in &asked {
            let value = response
                .answers
                .get(question.id.to_string())
                .cloned()
                .unwrap_or(Value::Null);
            row.push(match value {
                Value::Null => String::new(),
                Value::String(text) => text,
                Value::Array(items) => items.iter().map(as_text).collect::<Vec<_>>().join("; "),
                other => other.to_string(),
            });
        }
        rows.push(row);
    }
    rows
}

pub async fn add_question(
    activity: &CollaborativeActivity,
    kind: &str,
    label: &str,
    options: Vec<String>,
    required: bool,
) -> laravel::Result<FeedbackQuestion> {
    let activity_id = activity.id;
    let position =
        db::query!("SELECT COALESCE(MAX(position) + 1, 0) FROM feedback_questions WHERE activity_id = {activity_id}")
            .scalar::<i32>()
            .await?
            .unwrap_or(0);
    create!(FeedbackQuestion {
        activity_id: activity.id,
        kind,
        label: label.trim(),
        options: json!(options),
        required: required && kind != "info",
        position,
    })
    .await
}
