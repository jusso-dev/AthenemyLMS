//! Classical test statistics for a quiz, computed from learners' first graded attempts the way
//! Moodle's quiz statistics report does by default.

use std::collections::{BTreeMap, HashMap};

use serde::Serialize;
use serde_json::Value;

use super::attempts;
use crate::models::{Assessment, AssessmentAttempt, AssessmentSubmission, SubmissionStatus};

#[derive(Serialize)]
pub struct QuestionStats {
    pub id: i64,
    pub prompt: String,
    #[serde(rename = "type")]
    pub kind: crate::models::QuestionType,
    pub attempts: usize,
    /// Mean score on the question as a percentage of its points.
    pub facility: Option<f64>,
    pub standard_deviation: Option<f64>,
    /// Correlation between this question and the rest of the quiz, as a percentage.
    pub discrimination: Option<f64>,
}

#[derive(Serialize)]
pub struct Report {
    pub attempts: usize,
    pub mean: Option<f64>,
    pub median: Option<f64>,
    pub standard_deviation: Option<f64>,
    pub questions: Vec<QuestionStats>,
}

pub async fn for_assessment(assessment: &Assessment) -> laravel::Result<Report> {
    let submissions = AssessmentSubmission::query()
        .filter(AssessmentSubmission::assessment_id.eq(assessment.id))
        .filter(AssessmentSubmission::is_preview.eq(false))
        .filter(AssessmentSubmission::status.ne(SubmissionStatus::Submitted))
        .filter(AssessmentSubmission::attempt_id.is_not_null())
        .order_by(AssessmentSubmission::attempt_number.asc())
        .get()
        .await?;

    let mut first: BTreeMap<i64, &AssessmentSubmission> = BTreeMap::new();
    for submission in &submissions {
        first.entry(submission.user_id).or_insert(submission);
    }

    let attempt_ids: Vec<i64> = first.values().filter_map(|submission| submission.attempt_id).collect();
    let attempts_by_id: HashMap<i64, AssessmentAttempt> = AssessmentAttempt::query()
        .filter(AssessmentAttempt::id.is_in(attempt_ids))
        .get()
        .await?
        .into_iter()
        .map(|attempt| (attempt.id, attempt))
        .collect();

    // question id → (prompt, kind, points), then per learner: question id → fraction earned.
    let mut meta: BTreeMap<i64, (String, crate::models::QuestionType, i32)> = BTreeMap::new();
    let mut rows: Vec<(f64, HashMap<i64, f64>)> = Vec::new();
    for submission in first.values() {
        let Some(attempt) = submission.attempt_id.and_then(|id| attempts_by_id.get(&id)) else {
            continue;
        };
        let questions = attempts::questions_for(attempt).await?;
        let mut fractions = HashMap::new();
        for question in &questions {
            meta.entry(question.id)
                .or_insert_with(|| (question.learner_prompt(), question.kind, question.points));
            let earned = submission
                .question_scores
                .get(question.id.to_string())
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            if question.points > 0 {
                fractions.insert(question.id, earned / f64::from(question.points));
            }
        }
        rows.push((f64::from(submission.raw_score.unwrap_or(submission.score)), fractions));
    }

    let totals: Vec<f64> = rows.iter().map(|(total, _)| *total).collect();
    let questions = meta
        .into_iter()
        .map(|(id, (prompt, kind, points))| {
            let pairs: Vec<(f64, f64)> = rows
                .iter()
                .filter_map(|(total, fractions)| {
                    let fraction = *fractions.get(&id)?;
                    let rest = total - fraction * f64::from(points);
                    Some((fraction, rest))
                })
                .collect();
            let scores: Vec<f64> = pairs.iter().map(|(fraction, _)| *fraction * 100.0).collect();
            QuestionStats {
                id,
                prompt,
                kind,
                attempts: pairs.len(),
                facility: mean(&scores).map(round1),
                standard_deviation: deviation(&scores).map(round1),
                discrimination: correlation(&pairs).map(|r| round1(r * 100.0)),
            }
        })
        .collect();

    Ok(Report {
        attempts: rows.len(),
        mean: mean(&totals).map(round1),
        median: median(&totals).map(round1),
        standard_deviation: deviation(&totals).map(round1),
        questions,
    })
}

fn mean(values: &[f64]) -> Option<f64> {
    (!values.is_empty()).then(|| values.iter().sum::<f64>() / values.len() as f64)
}

fn median(values: &[f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let mid = sorted.len() / 2;
    Some(if sorted.len().is_multiple_of(2) {
        (sorted[mid - 1] + sorted[mid]) / 2.0
    } else {
        sorted[mid]
    })
}

/// Sample standard deviation.
fn deviation(values: &[f64]) -> Option<f64> {
    if values.len() < 2 {
        return None;
    }
    let m = mean(values)?;
    let variance = values.iter().map(|value| (value - m).powi(2)).sum::<f64>() / (values.len() - 1) as f64;
    Some(variance.sqrt())
}

/// Pearson correlation; `None` when either side has no variance.
fn correlation(pairs: &[(f64, f64)]) -> Option<f64> {
    if pairs.len() < 2 {
        return None;
    }
    let xs: Vec<f64> = pairs.iter().map(|(x, _)| *x).collect();
    let ys: Vec<f64> = pairs.iter().map(|(_, y)| *y).collect();
    let (mx, my) = (mean(&xs)?, mean(&ys)?);
    let covariance: f64 = pairs.iter().map(|(x, y)| (x - mx) * (y - my)).sum();
    let sx: f64 = xs.iter().map(|x| (x - mx).powi(2)).sum::<f64>().sqrt();
    let sy: f64 = ys.iter().map(|y| (y - my).powi(2)).sum::<f64>().sqrt();
    (sx > 0.0 && sy > 0.0).then_some(covariance / (sx * sy))
}

fn round1(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discrimination_is_positive_when_strong_learners_get_it_right() {
        let pairs = [(1.0, 80.0), (1.0, 70.0), (0.0, 30.0), (0.0, 20.0)];
        assert!(correlation(&pairs).expect("varies") > 0.9);
        assert_eq!(correlation(&[(1.0, 50.0), (1.0, 60.0)]), None);
        assert_eq!(median(&[3.0, 1.0, 2.0, 10.0]), Some(2.5));
    }
}
