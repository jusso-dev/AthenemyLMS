use std::collections::BTreeSet;

use serde_json::{Map, Value, json};

use super::cloze;
use super::questions::{Question, display_order, indexes as key_indexes, slots, strings};
use crate::models::{FeedbackMode, GradingMethod, QuestionType};

/// Points earned on one question, or `None` when it waits for a teacher.
pub fn score_question(question: &Question, answer: Option<&Value>) -> Option<i32> {
    if !question.kind.is_auto_graded() {
        return None;
    }

    let fraction = match question.kind {
        QuestionType::MultipleChoice | QuestionType::TrueFalse => {
            let expected = indexes(&question.correct_answers);
            whole(
                answer
                    .and_then(as_index)
                    .is_some_and(|choice| expected.first() == Some(&choice)),
            )
        }
        QuestionType::MultipleSelect => {
            let expected: BTreeSet<i64> = indexes(&question.correct_answers).into_iter().collect();
            let chosen: BTreeSet<i64> = answer.map(indexes).unwrap_or_default().into_iter().collect();
            whole(!expected.is_empty() && chosen == expected)
        }
        QuestionType::ShortAnswer => whole(answer.and_then(Value::as_str).is_some_and(|text| {
            let text = normalize(text);
            !text.is_empty()
                && question
                    .correct_answers
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .any(|accepted| normalize(accepted) == text)
        })),
        QuestionType::LongAnswer => 0.0,
        QuestionType::Matching | QuestionType::DragDropText => {
            let expected = key_indexes(&question.correct_answers);
            let order = display_order(question.id, strings(question.options.get("choices")).len());
            let given = answer.map(slots).unwrap_or_default();
            per_slot(&expected, |slot| {
                given
                    .get(slot)
                    .copied()
                    .flatten()
                    .and_then(|shown| order.get(usize::try_from(shown).ok()?).copied())
                    .map(|authored| authored as i64)
            })
        }
        QuestionType::Ordering => {
            let n = strings(question.options.get("items")).len();
            let order = display_order(question.id, n);
            let given: Vec<Option<i64>> = answer
                .map(slots)
                .unwrap_or_default()
                .into_iter()
                .map(|shown| {
                    shown
                        .and_then(|shown| order.get(usize::try_from(shown).ok()?).copied())
                        .map(|authored| authored as i64)
                })
                .collect();
            let expected: Vec<i64> = (0..n as i64).collect();
            whole(
                given.len() == n
                    && given
                        .iter()
                        .zip(&expected)
                        .all(|(given, expected)| *given == Some(*expected)),
            )
        }
        QuestionType::Numerical => answer.map_or(0.0, |answer| numerical(question, answer)),
        QuestionType::Cloze => {
            let parts: Vec<cloze::Part> = question
                .correct_answers
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(cloze::Part::from_key)
                .collect();
            let given = answer.and_then(Value::as_array).cloned().unwrap_or_default();
            let total: f64 = parts.iter().map(|part| f64::from(part.weight)).sum();
            if total == 0.0 {
                0.0
            } else {
                parts
                    .iter()
                    .enumerate()
                    .map(|(index, part)| part.grade(given.get(index).unwrap_or(&Value::Null)) * f64::from(part.weight))
                    .sum::<f64>()
                    / total
            }
        }
    };

    Some((f64::from(question.points) * fraction.clamp(0.0, 1.0)).round() as i32)
}

/// A numerical answer within tolerance of the key, after converting any unit the learner typed.
pub fn numerical(question: &Question, answer: &Value) -> f64 {
    let text = match answer {
        Value::Number(number) => number.to_string(),
        Value::String(text) => text.trim().to_owned(),
        _ => return 0.0,
    };
    let units: Vec<(String, f64)> = question
        .options
        .get("units")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|unit| {
            Some((
                unit.get("unit")?.as_str()?.trim().to_owned(),
                unit.get("multiplier")?.as_f64()?,
            ))
        })
        .collect();

    let number_end = text
        .char_indices()
        .find(|(index, character)| {
            !(character.is_ascii_digit()
                || matches!(character, '.' | ',' | '-' | '+')
                || ((*character == 'e' || *character == 'E') && *index > 0))
        })
        .map_or(text.len(), |(index, _)| index);
    let Ok(value) = text[..number_end].replace(',', "").parse::<f64>() else {
        return 0.0;
    };
    let unit = text[number_end..].trim();
    let multiplier = if unit.is_empty() {
        units.first().map_or(1.0, |(_, multiplier)| *multiplier)
    } else {
        match units.iter().find(|(name, _)| name.eq_ignore_ascii_case(unit)) {
            Some((_, multiplier)) => *multiplier,
            None => return 0.0,
        }
    };
    let value = value / multiplier;

    let accepted = question.correct_answers.as_array().into_iter().flatten().any(|key| {
        let expected = key.get("value").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let tolerance = key.get("tolerance").and_then(Value::as_f64).unwrap_or(0.0);
        (value - expected).abs() <= tolerance.abs() + 1e-9 * expected.abs().max(1.0)
    });
    whole(accepted)
}

fn whole(correct: bool) -> f64 {
    if correct { 1.0 } else { 0.0 }
}

/// The share of slots answered correctly.
fn per_slot(expected: &[i64], given: impl Fn(usize) -> Option<i64>) -> f64 {
    if expected.is_empty() {
        return 0.0;
    }
    let right = expected
        .iter()
        .enumerate()
        .filter(|(slot, expected)| given(*slot) == Some(**expected))
        .count();
    right as f64 / expected.len() as f64
}

/// Scores every auto-graded question and returns per-question points keyed by question id.
pub fn score_answers(questions: &[Question], answers: &Value) -> Map<String, Value> {
    questions
        .iter()
        .map(|question| {
            let earned = score_question(question, answers.get(question.id.to_string()));
            (question.id.to_string(), json!(earned))
        })
        .collect()
}

/// Percentage of available points earned, treating ungraded questions as zero.
pub fn percentage(questions: &[Question], scores: &Value) -> i32 {
    let available: i64 = questions.iter().map(|question| i64::from(question.points.max(0))).sum();
    if available == 0 {
        return 0;
    }

    let earned: i64 = questions
        .iter()
        .filter_map(|question| scores.get(question.id.to_string()).and_then(Value::as_i64))
        .sum();

    ((earned * 100 + available / 2) / available).clamp(0, 100) as i32
}

/// Whether any question in the set needs a teacher to grade it.
pub fn needs_manual_grading(questions: &[Question]) -> bool {
    questions.iter().any(|question| !question.kind.is_auto_graded())
}

/// The learner's effective grade for an assessment from their graded attempts, oldest first.
pub fn effective_score(method: GradingMethod, scores: &[i32]) -> Option<i32> {
    match method {
        GradingMethod::Highest => scores.iter().copied().max(),
        GradingMethod::Latest => scores.last().copied(),
        GradingMethod::First => scores.first().copied(),
        GradingMethod::Average if scores.is_empty() => None,
        GradingMethod::Average => {
            let total: i64 = scores.iter().map(|score| i64::from(*score)).sum();
            let count = scores.len() as i64;
            Some(((total + count / 2) / count) as i32)
        }
    }
}

/// Whether the learner may see their score and pass/fail result.
pub fn can_show_result(mode: FeedbackMode, passed: bool, closes_at: Option<laravel::time::Timestamp>) -> bool {
    match mode {
        FeedbackMode::Immediate => true,
        FeedbackMode::AfterPassing => passed,
        FeedbackMode::AfterClose => closes_at.is_some_and(|closes_at| laravel::now().timestamp() >= closes_at),
        FeedbackMode::Hidden => false,
    }
}

/// Whether correct answers and explanations may be revealed. Never before the window closes for
/// "after close", never for hidden, and only once passed for "after passing"...
pub fn can_show_answers(mode: FeedbackMode, passed: bool, closes_at: Option<laravel::time::Timestamp>) -> bool {
    can_show_result(mode, passed, closes_at)
}

fn indexes(value: &Value) -> Vec<i64> {
    match value {
        Value::Array(items) => items.iter().filter_map(as_index).collect(),
        Value::Object(items) => items.values().filter_map(as_index).collect(),
        other => as_index(other).into_iter().collect(),
    }
}

fn as_index(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number.as_i64(),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}

fn normalize(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn question(kind: QuestionType, options: Value, correct: Value) -> Question {
        Question {
            id: 7,
            kind,
            prompt: "Q".into(),
            options,
            correct_answers: correct,
            explanation: None,
            points: 4,
        }
    }

    fn shown(question_id: i64, len: usize, authored: usize) -> usize {
        display_order(question_id, len)
            .iter()
            .position(|index| *index == authored)
            .expect("in range")
    }

    #[test]
    fn numerical_answers_accept_tolerance_and_units() {
        let q = question(
            QuestionType::Numerical,
            json!({ "units": [{ "unit": "m", "multiplier": 1.0 }, { "unit": "cm", "multiplier": 100.0 }] }),
            json!([{ "value": 2.5, "tolerance": 0.1 }]),
        );

        assert_eq!(score_question(&q, Some(&json!("2.55"))), Some(4));
        assert_eq!(score_question(&q, Some(&json!("250 cm"))), Some(4));
        assert_eq!(score_question(&q, Some(&json!("2.5 km"))), Some(0));
        assert_eq!(score_question(&q, Some(&json!("3"))), Some(0));
    }

    #[test]
    fn matching_earns_credit_per_correct_pair() {
        let q = question(
            QuestionType::Matching,
            json!({ "stems": ["a", "b", "c", "d"], "choices": ["A", "B", "C", "D"] }),
            json!([0, 1, 2, 3]),
        );
        let right: Vec<usize> = (0..4).map(|i| shown(7, 4, i)).collect();
        let half = json!([right[0], right[1], right[3], right[2]]);

        assert_eq!(score_question(&q, Some(&json!(right))), Some(4));
        assert_eq!(score_question(&q, Some(&half)), Some(2));
    }

    #[test]
    fn ordering_needs_the_whole_sequence() {
        let q = question(
            QuestionType::Ordering,
            json!({ "items": ["1", "2", "3"] }),
            json!([0, 1, 2]),
        );
        let right: Vec<usize> = (0..3).map(|i| shown(7, 3, i)).collect();

        assert_eq!(score_question(&q, Some(&json!(right))), Some(4));
        assert_eq!(
            score_question(&q, Some(&json!([right[1], right[0], right[2]]))),
            Some(0)
        );
    }

    #[test]
    fn grading_methods_pick_the_right_attempt() {
        let scores = [40, 90, 70];

        assert_eq!(effective_score(GradingMethod::Highest, &scores), Some(90));
        assert_eq!(effective_score(GradingMethod::Latest, &scores), Some(70));
        assert_eq!(effective_score(GradingMethod::First, &scores), Some(40));
        assert_eq!(effective_score(GradingMethod::Average, &scores), Some(67));
        assert_eq!(effective_score(GradingMethod::Average, &[]), None);
    }
}
