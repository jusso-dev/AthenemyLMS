use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::models::{AssessmentQuestion, QuestionBankQuestion, QuestionType};

/// A question as an attempt saw it. Attempts keep a snapshot of these so editing the assessment
/// or its linked bank never changes an attempt that has already started...
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Question {
    pub id: i64,
    #[serde(rename = "type")]
    pub kind: QuestionType,
    pub prompt: String,
    pub options: Value,
    pub correct_answers: Value,
    pub explanation: Option<String>,
    pub points: i32,
}

impl From<&AssessmentQuestion> for Question {
    fn from(question: &AssessmentQuestion) -> Self {
        Self {
            id: question.id,
            kind: question.kind,
            prompt: question.prompt.clone(),
            options: question.options.clone(),
            correct_answers: question.correct_answers.clone(),
            explanation: question.explanation.clone(),
            points: question.points,
        }
    }
}

impl From<&QuestionBankQuestion> for Question {
    /// Bank questions take negated ids so they never collide with the assessment's own questions
    /// in an attempt's answers...
    fn from(question: &QuestionBankQuestion) -> Self {
        Self {
            id: -question.id,
            kind: question.kind,
            prompt: question.prompt.clone(),
            options: question.options.clone(),
            correct_answers: question.correct_answers.clone(),
            explanation: question.explanation.clone(),
            points: question.points,
        }
    }
}

/// The options and correct answers to store for a question, from the editor's raw fields.
pub struct Normalized {
    pub options: Value,
    pub correct_answers: Value,
}

/// Validates and normalizes a question's choices. Returns the field and message on failure.
pub fn normalize(
    kind: QuestionType,
    options: &[String],
    correct: &[i64],
    accepted_answers: &[String],
) -> Result<Normalized, (&'static str, &'static str)> {
    let options: Vec<String> = options
        .iter()
        .map(|option| option.trim().to_owned())
        .filter(|o| !o.is_empty())
        .collect();
    let in_range = |index: &&i64| **index >= 0 && (**index as usize) < options.len();

    match kind {
        QuestionType::MultipleChoice => {
            if options.len() < 2 {
                return Err(("options", "Add at least two options."));
            }
            let Some(answer) = correct.iter().find(in_range) else {
                return Err(("correct", "Choose the correct option."));
            };
            Ok(Normalized {
                options: json!(options),
                correct_answers: json!([answer]),
            })
        }
        QuestionType::MultipleSelect => {
            if options.len() < 2 {
                return Err(("options", "Add at least two options."));
            }
            let mut answers: Vec<i64> = correct.iter().filter(in_range).copied().collect();
            answers.sort_unstable();
            answers.dedup();
            if answers.is_empty() {
                return Err(("correct", "Choose at least one correct option."));
            }
            Ok(Normalized {
                options: json!(options),
                correct_answers: json!(answers),
            })
        }
        QuestionType::TrueFalse => {
            let answer = correct.first().copied().unwrap_or(-1);
            if !(0..=1).contains(&answer) {
                return Err(("correct", "Choose whether the statement is true or false."));
            }
            Ok(Normalized {
                options: json!(["True", "False"]),
                correct_answers: json!([answer]),
            })
        }
        QuestionType::ShortAnswer => {
            let accepted: Vec<String> = accepted_answers
                .iter()
                .map(|answer| answer.trim().to_owned())
                .filter(|a| !a.is_empty())
                .collect();
            if accepted.is_empty() {
                return Err(("accepted_answers", "Add at least one accepted answer."));
            }
            Ok(Normalized {
                options: json!([]),
                correct_answers: json!(accepted),
            })
        }
        QuestionType::LongAnswer => Ok(Normalized {
            options: json!([]),
            correct_answers: json!([]),
        }),
    }
}

/// Keeps only answers to the attempt's own questions, in each question type's shape.
pub fn sanitize_answers(questions: &[Question], answers: &Value) -> Value {
    let mut clean = Map::new();

    for question in questions {
        let Some(answer) = answers.get(question.id.to_string()) else {
            continue;
        };
        let value = match question.kind {
            QuestionType::MultipleChoice | QuestionType::TrueFalse => index(answer).map(Value::from),
            QuestionType::MultipleSelect => {
                let mut chosen: Vec<i64> = match answer {
                    Value::Array(items) => items.iter().filter_map(index).collect(),
                    Value::Object(items) => items.values().filter_map(index).collect(),
                    other => index(other).into_iter().collect(),
                };
                chosen.sort_unstable();
                chosen.dedup();
                Some(json!(chosen))
            }
            QuestionType::ShortAnswer | QuestionType::LongAnswer => answer
                .as_str()
                .map(|text| Value::from(text.chars().take(20_000).collect::<String>())),
        };
        if let Some(value) = value {
            clean.insert(question.id.to_string(), value);
        }
    }

    Value::Object(clean)
}

/// What a learner sees of a question while taking it: never the correct answers.
#[derive(Serialize)]
pub struct LearnerQuestion {
    pub id: i64,
    #[serde(rename = "type")]
    pub kind: QuestionType,
    pub prompt: String,
    pub options: Value,
    pub points: i32,
}

impl From<&Question> for LearnerQuestion {
    fn from(question: &Question) -> Self {
        Self {
            id: question.id,
            kind: question.kind,
            prompt: question.prompt.clone(),
            options: question.options.clone(),
            points: question.points,
        }
    }
}

/// A question as the teacher edits it, including the answer key.
#[derive(Serialize)]
pub struct AuthoredQuestion {
    pub id: i64,
    #[serde(rename = "type")]
    pub kind: QuestionType,
    pub prompt: String,
    pub options: Value,
    pub correct_answers: Value,
    pub explanation: Option<String>,
    pub points: i32,
    pub position: i32,
}

impl From<&AssessmentQuestion> for AuthoredQuestion {
    fn from(question: &AssessmentQuestion) -> Self {
        Self {
            id: question.id,
            kind: question.kind,
            prompt: question.prompt.clone(),
            options: question.options.clone(),
            correct_answers: question.correct_answers.clone(),
            explanation: question.explanation.clone(),
            points: question.points,
            position: question.position,
        }
    }
}

fn index(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number.as_i64(),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}
