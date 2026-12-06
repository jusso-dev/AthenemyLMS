//! Moodle-style review options: what a learner may see of a quiz attempt (correctness, marks,
//! feedback, right answer) during it, immediately after, later while open, and after close.
//! Assessments without a matrix fall back to their simple feedback mode.

use laravel::time::{Timestamp, ToSpan};
use serde::Serialize;
use serde_json::{Map, Value, json};

use super::scoring;
use crate::models::{Assessment, AssessmentSubmission, SubmissionStatus};

pub const TIMINGS: [&str; 4] = ["during", "immediately", "open", "closed"];
pub const ITEMS: [&str; 4] = ["correctness", "marks", "feedback", "answer"];

/// "Immediately after" lasts this long after submitting, as in Moodle.
const IMMEDIATE_MINUTES: i64 = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Visibility {
    pub correctness: bool,
    pub marks: bool,
    pub feedback: bool,
    pub answer: bool,
}

/// Keeps only known timings and items, as booleans.
pub fn sanitize(value: &Value) -> Value {
    let mut clean = Map::new();
    for timing in TIMINGS {
        let mut row = Map::new();
        for item in ITEMS {
            let on = value
                .get(timing)
                .and_then(|row| row.get(item))
                .and_then(Value::as_bool)
                .unwrap_or(false);
            row.insert(item.into(), json!(on));
        }
        clean.insert(timing.into(), Value::Object(row));
    }
    Value::Object(clean)
}

/// What the learner may see of a submission right now. Marks are never shown before release.
pub fn for_submission(
    assessment: &Assessment,
    submission: &AssessmentSubmission,
    closes_at: Option<Timestamp>,
) -> Visibility {
    let released = submission.status != SubmissionStatus::Submitted;
    let hidden = assessment
        .grades_hidden_until
        .is_some_and(|until| laravel::now().timestamp() < until);

    let mut visibility = match &assessment.review_options {
        Some(matrix) if matrix.is_object() => {
            let timing = timing(submission, closes_at);
            let row = matrix.get(timing);
            let flag = |item: &str| {
                row.and_then(|row| row.get(item))
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
            };
            Visibility {
                correctness: flag("correctness"),
                marks: flag("marks"),
                feedback: flag("feedback"),
                answer: flag("answer"),
            }
        }
        _ => {
            let result = scoring::can_show_result(assessment.feedback_mode, submission.passed, closes_at);
            let answers = scoring::can_show_answers(assessment.feedback_mode, submission.passed, closes_at);
            Visibility {
                correctness: result,
                marks: result,
                feedback: result,
                answer: answers,
            }
        }
    };

    if !released || hidden {
        visibility.marks = false;
        visibility.correctness = false;
        visibility.answer = false;
        if !released {
            visibility.feedback = false;
        }
    }
    if hidden {
        visibility.feedback = false;
    }

    visibility
}

fn timing(submission: &AssessmentSubmission, closes_at: Option<Timestamp>) -> &'static str {
    let now = laravel::now().timestamp();
    if closes_at.is_some_and(|closes_at| now >= closes_at) {
        return "closed";
    }
    let reference = submission.released_at.unwrap_or(submission.created_at);
    if now <= reference + IMMEDIATE_MINUTES.minutes() {
        "immediately"
    } else {
        "open"
    }
}
