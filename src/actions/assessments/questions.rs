use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::cloze;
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

impl Question {
    /// The prompt a learner may see. Cloze and drag-into-text prompts carry their answers inline,
    /// so learners get numbered gap markers (`{#1}`) instead...
    pub fn learner_prompt(&self) -> String {
        learner_prompt(self.kind, &self.prompt)
    }

    /// The options a learner may see, with anything that would reveal the answer removed and
    /// choices shown in a stable shuffled order.
    pub fn learner_options(&self) -> Value {
        match self.kind {
            QuestionType::Matching => json!({
                "stems": self.options.get("stems").cloned().unwrap_or(json!([])),
                "choices": shuffled(self.id, &strings(self.options.get("choices"))),
            }),
            QuestionType::Ordering => json!({ "items": shuffled(self.id, &strings(self.options.get("items"))) }),
            QuestionType::DragDropText => {
                json!({ "choices": shuffled(self.id, &strings(self.options.get("choices"))) })
            }
            QuestionType::Cloze => json!({
                "parts": self.options.get("parts").and_then(Value::as_array).into_iter().flatten().map(|part| {
                    json!({ "type": part.get("type"), "choices": part.get("choices"), "weight": part.get("weight") })
                }).collect::<Vec<_>>(),
            }),
            QuestionType::Numerical => json!({ "units": self.options.get("units").cloned().unwrap_or(json!([])) }),
            QuestionType::LongAnswer => match &self.options {
                Value::Object(_) => self.options.clone(),
                _ => json!({}),
            },
            _ => self.options.clone(),
        }
    }

    /// The correct answer in the learner's view of the options, for review screens.
    pub fn learner_correct_answers(&self) -> Value {
        match self.kind {
            QuestionType::Matching | QuestionType::DragDropText => {
                let order = display_order(self.id, strings(self.options.get("choices")).len());
                json!(
                    indexes(&self.correct_answers)
                        .iter()
                        .map(|authored| order.iter().position(|shown| *shown as i64 == *authored))
                        .collect::<Vec<_>>()
                )
            }
            QuestionType::Ordering => {
                let n = strings(self.options.get("items")).len();
                let order = display_order(self.id, n);
                json!(
                    (0..n)
                        .map(|authored| order.iter().position(|shown| *shown == authored))
                        .collect::<Vec<_>>()
                )
            }
            QuestionType::Cloze => json!(
                self.correct_answers
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(cloze::Part::from_key)
                    .map(|part| part.best())
                    .collect::<Vec<_>>()
            ),
            _ => self.correct_answers.clone(),
        }
    }
}

/// The options and correct answers to store for a question, from the editor's raw fields.
pub struct Normalized {
    pub options: Value,
    pub correct_answers: Value,
}

/// Everything the question editor (or an import) supplies for one question.
#[derive(Default)]
pub struct Draft {
    pub kind: Option<QuestionType>,
    pub prompt: String,
    pub options: Vec<String>,
    pub correct: Vec<i64>,
    pub accepted: Vec<String>,
    pub stems: Vec<String>,
    pub numeric_answer: Option<f64>,
    pub tolerance: Option<f64>,
    pub units: Vec<(String, f64)>,
    pub min_words: Option<i32>,
    pub max_words: Option<i32>,
}

/// Validates and normalizes a question's choices. Returns the field and message on failure.
pub fn normalize(kind: QuestionType, draft: &Draft) -> Result<Normalized, (&'static str, &'static str)> {
    let options: Vec<String> = draft
        .options
        .iter()
        .map(|option| option.trim().to_owned())
        .filter(|o| !o.is_empty())
        .collect();
    let correct = &draft.correct;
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
            let accepted: Vec<String> = draft
                .accepted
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
        QuestionType::LongAnswer => {
            if let (Some(min), Some(max)) = (draft.min_words, draft.max_words)
                && min > max
            {
                return Err(("max_words", "The word maximum must be at least the minimum."));
            }
            let mut limits = Map::new();
            if let Some(min) = draft.min_words.filter(|min| *min > 0) {
                limits.insert("min_words".into(), json!(min));
            }
            if let Some(max) = draft.max_words.filter(|max| *max > 0) {
                limits.insert("max_words".into(), json!(max));
            }
            Ok(Normalized {
                options: Value::Object(limits),
                correct_answers: json!([]),
            })
        }
        QuestionType::Matching => {
            let stems: Vec<String> = draft
                .stems
                .iter()
                .map(|stem| stem.trim().to_owned())
                .filter(|s| !s.is_empty())
                .collect();
            if stems.len() < 2 {
                return Err(("stems", "Add at least two items to match."));
            }
            if options.len() < 2 {
                return Err(("options", "Add at least two answers to match against."));
            }
            if correct.len() < stems.len() || !correct.iter().take(stems.len()).all(|i| in_range(&i)) {
                return Err(("correct", "Choose the matching answer for every item."));
            }
            Ok(Normalized {
                options: json!({ "stems": stems, "choices": options }),
                correct_answers: json!(correct.iter().take(stems.len()).collect::<Vec<_>>()),
            })
        }
        QuestionType::Ordering => {
            if options.len() < 2 {
                return Err(("options", "Add at least two items to put in order."));
            }
            Ok(Normalized {
                options: json!({ "items": options }),
                correct_answers: json!((0..options.len()).collect::<Vec<_>>()),
            })
        }
        QuestionType::Numerical => {
            let Some(value) = draft.numeric_answer.filter(|value| value.is_finite()) else {
                return Err(("numeric_answer", "Enter the correct numeric answer."));
            };
            let tolerance = draft.tolerance.unwrap_or(0.0);
            if !tolerance.is_finite() || tolerance < 0.0 {
                return Err(("tolerance", "The tolerance can't be negative."));
            }
            let mut units = Vec::new();
            for (unit, multiplier) in &draft.units {
                let unit = unit.trim();
                if unit.is_empty() {
                    continue;
                }
                if !multiplier.is_finite() || *multiplier <= 0.0 {
                    return Err(("units", "Each unit needs a multiplier above zero."));
                }
                units.push(json!({ "unit": unit, "multiplier": multiplier }));
            }
            Ok(Normalized {
                options: json!({ "units": units }),
                correct_answers: json!([{ "value": value, "tolerance": tolerance }]),
            })
        }
        QuestionType::Cloze => {
            let parsed = cloze::parse(&draft.prompt).map_err(|_| ("prompt", "Check the embedded answer syntax."))?;
            if parsed.parts.is_empty() {
                return Err((
                    "prompt",
                    "Add at least one embedded answer like {1:SHORTANSWER:=Paris}.",
                ));
            }
            Ok(Normalized {
                options: json!({ "parts": parsed.parts.iter().map(cloze::Part::public).collect::<Vec<_>>() }),
                correct_answers: json!(parsed.parts.iter().map(cloze::Part::key).collect::<Vec<_>>()),
            })
        }
        QuestionType::DragDropText => {
            if options.len() < 2 {
                return Err(("options", "Add at least two words to drag."));
            }
            let gaps = drag_gaps(&draft.prompt);
            if gaps.is_empty() {
                return Err((
                    "prompt",
                    "Mark each gap in the text with [[n]], where n is the right word's number.",
                ));
            }
            if gaps.iter().any(|gap| *gap < 1 || *gap > options.len()) {
                return Err(("prompt", "Each [[n]] gap must point at one of the words."));
            }
            Ok(Normalized {
                options: json!({ "choices": options }),
                correct_answers: json!(gaps.iter().map(|gap| gap - 1).collect::<Vec<_>>()),
            })
        }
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
            QuestionType::Numerical => match answer {
                Value::String(text) => Some(Value::from(text.chars().take(100).collect::<String>())),
                Value::Number(number) => Some(Value::from(number.to_string())),
                _ => None,
            },
            QuestionType::Matching | QuestionType::Ordering | QuestionType::DragDropText => Some(Value::Array(
                slots(answer).into_iter().map(|slot| json!(slot)).collect(),
            )),
            QuestionType::Cloze => Some(Value::Array(
                list(answer)
                    .into_iter()
                    .take(50)
                    .map(|part| match part {
                        Value::Number(_) => part,
                        Value::String(text) => Value::from(text.chars().take(500).collect::<String>()),
                        _ => Value::Null,
                    })
                    .collect(),
            )),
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
            prompt: question.learner_prompt(),
            options: question.learner_options(),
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

pub fn learner_prompt(kind: QuestionType, prompt: &str) -> String {
    match kind {
        QuestionType::Cloze => cloze::parse(prompt).map_or_else(|_| prompt.to_owned(), |parsed| parsed.text),
        QuestionType::DragDropText => {
            let mut out = String::with_capacity(prompt.len());
            let mut rest = prompt;
            let mut gap = 0;
            while let Some(start) = rest.find("[[") {
                let Some(len) = rest[start + 2..].find("]]") else {
                    break;
                };
                let inner = &rest[start + 2..start + 2 + len];
                out.push_str(&rest[..start]);
                if inner.trim().parse::<usize>().is_ok() {
                    gap += 1;
                    out.push_str(&format!("{{#{gap}}}"));
                } else {
                    out.push_str(&rest[start..start + 4 + len]);
                }
                rest = &rest[start + 4 + len..];
            }
            out.push_str(rest);
            out
        }
        _ => prompt.to_owned(),
    }
}

/// The `[[n]]` gaps in a drag-into-text prompt, as 1-based word numbers.
pub fn drag_gaps(prompt: &str) -> Vec<usize> {
    let mut gaps = Vec::new();
    let mut rest = prompt;
    while let Some(start) = rest.find("[[") {
        let Some(len) = rest[start + 2..].find("]]") else {
            break;
        };
        if let Ok(number) = rest[start + 2..start + 2 + len].trim().parse::<usize>() {
            gaps.push(number);
        }
        rest = &rest[start + 4 + len..];
    }
    gaps
}

/// The order a question's choices are shown in: a permutation of authored indexes, stable for
/// the question so autosaved answers keep meaning the same choice, and never the authored order
/// when that would give the answer away...
pub fn display_order(question_id: i64, len: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..len).collect();
    super::attempts::shuffle(
        &mut order,
        (question_id as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xA5A5,
    );
    if len > 1 && order.iter().enumerate().all(|(i, shown)| i == *shown) {
        order.rotate_left(1);
    }
    order
}

fn shuffled(question_id: i64, items: &[String]) -> Vec<String> {
    display_order(question_id, items.len())
        .into_iter()
        .map(|index| items[index].clone())
        .collect()
}

pub(crate) fn strings(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|item| item.as_str().map(str::to_owned))
        .collect()
}

pub(crate) fn indexes(value: &Value) -> Vec<i64> {
    value.as_array().into_iter().flatten().filter_map(index).collect()
}

/// A per-slot answer (matching, ordering, drag into text): one chosen index or nothing per slot.
pub(crate) fn slots(answer: &Value) -> Vec<Option<i64>> {
    list(answer).iter().take(50).map(index).collect()
}

fn list(answer: &Value) -> Vec<Value> {
    match answer {
        Value::Array(items) => items.clone(),
        Value::Object(items) => {
            let mut entries: Vec<(usize, Value)> = items
                .iter()
                .filter_map(|(key, value)| key.parse::<usize>().ok().map(|key| (key, value.clone())))
                .filter(|(key, _)| *key < 50)
                .collect();
            entries.sort_by_key(|(key, _)| *key);
            let len = entries.last().map_or(0, |(key, _)| key + 1);
            let mut out = vec![Value::Null; len];
            for (key, value) in entries {
                out[key] = value;
            }
            out
        }
        _ => Vec::new(),
    }
}

fn index(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number.as_i64(),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drag_prompts_hide_which_word_fills_each_gap() {
        assert_eq!(
            learner_prompt(QuestionType::DragDropText, "The [[2]] sat on the [[1]]."),
            "The {#1} sat on the {#2}."
        );
        assert_eq!(drag_gaps("The [[2]] sat on the [[1]]."), vec![2, 1]);
    }

    #[test]
    fn display_orders_are_stable_non_identity_permutations() {
        let order = display_order(42, 4);
        assert_eq!(order, display_order(42, 4));
        assert_ne!(order, vec![0, 1, 2, 3]);
        let mut sorted = order.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, vec![0, 1, 2, 3]);
    }
}
