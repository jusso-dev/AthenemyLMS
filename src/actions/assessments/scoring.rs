use std::collections::BTreeSet;

use serde_json::{Map, Value, json};

use crate::models::{AssessmentQuestion, FeedbackMode, GradingMethod, QuestionType};

/// Points earned on one question, or `None` when it waits for a teacher.
pub fn score_question(question: &AssessmentQuestion, answer: Option<&Value>) -> Option<i32> {
    if !question.kind.is_auto_graded() {
        return None;
    }

    let correct = match question.kind {
        QuestionType::MultipleChoice | QuestionType::TrueFalse => {
            let expected = indexes(&question.correct_answers);
            answer
                .and_then(as_index)
                .is_some_and(|choice| expected.first() == Some(&choice))
        }
        QuestionType::MultipleSelect => {
            let expected: BTreeSet<i64> = indexes(&question.correct_answers).into_iter().collect();
            let chosen: BTreeSet<i64> = answer.map(indexes).unwrap_or_default().into_iter().collect();
            !expected.is_empty() && chosen == expected
        }
        QuestionType::ShortAnswer => answer.and_then(Value::as_str).is_some_and(|text| {
            let text = normalize(text);
            !text.is_empty()
                && question
                    .correct_answers
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .any(|accepted| normalize(accepted) == text)
        }),
        QuestionType::LongAnswer => false,
    };

    Some(if correct { question.points } else { 0 })
}

/// Scores every auto-graded question and returns per-question points keyed by question id.
pub fn score_answers(questions: &[AssessmentQuestion], answers: &Value) -> Map<String, Value> {
    questions
        .iter()
        .map(|question| {
            let earned = score_question(question, answers.get(question.id.to_string()));
            (question.id.to_string(), json!(earned))
        })
        .collect()
}

/// Percentage of available points earned, treating ungraded questions as zero.
pub fn percentage(questions: &[AssessmentQuestion], scores: &Value) -> i32 {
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
pub fn needs_manual_grading(questions: &[AssessmentQuestion]) -> bool {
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
