//! Per-learner and per-team exceptions, and the submission rules they feed into: due dates,
//! cut-off, time limits, attempts, late penalties, and reopening.

use laravel::time::Timestamp;

use super::teams;
use crate::models::{Assessment, AssessmentOverride, AssessmentSubmission, ReopenMethod, SubmissionStatus};

/// The assessment as one learner experiences it once their overrides apply.
#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct Effective {
    pub due_at: Option<Timestamp>,
    pub closes_at: Option<Timestamp>,
    pub time_limit_minutes: Option<i32>,
    pub max_attempts: Option<i32>,
    pub overridden: bool,
}

/// A learner's own override wins over their team's, which wins over the assessment's settings.
pub async fn effective(assessment: &Assessment, user_id: i64) -> laravel::Result<Effective> {
    let mut rules = Effective {
        due_at: assessment.due_at,
        closes_at: assessment.closes_at,
        time_limit_minutes: assessment.time_limit_minutes,
        max_attempts: assessment.max_attempts,
        overridden: false,
    };

    let team = teams::team_for(assessment.id, user_id).await?;
    let mut overrides = Vec::new();
    if let Some(team) = &team
        && let Some(row) = AssessmentOverride::query()
            .filter(AssessmentOverride::assessment_id.eq(assessment.id) & AssessmentOverride::team_id.eq(team.id))
            .first()
            .await?
    {
        overrides.push(row);
    }
    if let Some(row) = AssessmentOverride::query()
        .filter(AssessmentOverride::assessment_id.eq(assessment.id) & AssessmentOverride::user_id.eq(user_id))
        .first()
        .await?
    {
        overrides.push(row);
    }

    for row in overrides {
        rules.overridden = true;
        rules.due_at = row.due_at.or(rules.due_at);
        rules.closes_at = row.closes_at.or(rules.closes_at);
        rules.time_limit_minutes = row.time_limit_minutes.or(rules.time_limit_minutes);
        rules.max_attempts = row.max_attempts.or(rules.max_attempts);
    }

    Ok(rules)
}

/// The assessment with a learner's overrides applied, so existing timing code can use it as is.
pub async fn for_learner(assessment: &Assessment, user_id: i64) -> laravel::Result<Assessment> {
    let rules = effective(assessment, user_id).await?;
    let mut adjusted = assessment.clone();
    adjusted.due_at = rules.due_at;
    adjusted.closes_at = rules.closes_at;
    adjusted.time_limit_minutes = rules.time_limit_minutes;
    adjusted.max_attempts = rules.max_attempts;
    Ok(adjusted)
}

/// Minutes past the due date, and the penalty in percentage points that lateness costs.
pub fn lateness(assessment: &Assessment, due_at: Option<Timestamp>, submitted_at: Timestamp) -> (i32, i32) {
    let Some(due_at) = due_at else {
        return (0, 0);
    };
    let late_seconds = submitted_at.as_second() - due_at.as_second();
    if late_seconds <= 0 {
        return (0, 0);
    }

    let minutes = i32::try_from((late_seconds + 59) / 60).unwrap_or(i32::MAX);
    let days = i32::try_from((late_seconds + 86_399) / 86_400).unwrap_or(i32::MAX);
    let penalty = assessment
        .late_penalty_per_day
        .max(0)
        .saturating_mul(days)
        .min(assessment.late_penalty_max.clamp(0, 100));

    (minutes, penalty)
}

pub fn apply_penalty(score: i32, penalty: i32) -> i32 {
    (score - penalty.max(0)).clamp(0, 100)
}

/// Whether the learner may start another attempt after the submissions they already have, given
/// how the assessment reopens. Attempt limits are checked separately.
pub fn reopen_allows(assessment: &Assessment, history: &[AssessmentSubmission]) -> bool {
    let real: Vec<&AssessmentSubmission> = history.iter().filter(|submission| !submission.is_preview).collect();
    let Some(latest) = real.iter().max_by_key(|submission| submission.attempt_number) else {
        return true;
    };

    match assessment.reopen_method {
        ReopenMethod::AttemptLimit => true,
        ReopenMethod::Never => false,
        ReopenMethod::Manual => latest.reopened_at.is_some(),
        ReopenMethod::UntilPass => latest.status != SubmissionStatus::Submitted && !real.iter().any(|s| s.passed),
    }
}

/// Words in a piece of learner writing, for word limits.
pub fn word_count(text: &str) -> usize {
    text.split_whitespace()
        .filter(|word| word.chars().any(char::is_alphanumeric))
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_counts_ignore_punctuation_runs() {
        assert_eq!(word_count("Hello,  world — this is   five."), 5);
        assert_eq!(word_count(""), 0);
    }
}
