//! Course completion criteria (Moodle's "Course completion" settings). Without saved criteria a
//! course completes the way it always has: every visible lesson, every required assessment, and
//! every ready SCORM package attached to a lesson.

use std::collections::HashMap;

use laravel::db;
use laravel::time::{Timestamp, ToSpan};
use serde::{Deserialize, Serialize};

use super::completion::{self, State};
use crate::models::{Course, CourseCompletionMark, CourseModule, Enrollment};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Aggregation {
    #[default]
    All,
    Any,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Criteria {
    /// How the enabled criteria combine.
    pub aggregation: Aggregation,
    /// Activities that must be complete.
    pub activities: Vec<i64>,
    /// Whether any one, or all, of `activities` must be complete.
    pub activity_aggregation: Aggregation,
    /// Minimum course grade (percentage across graded assessments).
    pub min_grade: Option<f64>,
    /// Complete on or after this date (Moodle's "Date" criterion).
    pub complete_on: Option<Timestamp>,
    /// Complete once enrolled for this many days.
    pub duration_days: Option<i64>,
    /// The learner may mark the course complete themselves.
    pub self_completion: bool,
    /// Course staff must mark the learner complete.
    pub teacher_mark: bool,
}

impl Criteria {
    pub fn of(course: &Course) -> Option<Self> {
        let value = course.completion_criteria.as_ref()?;
        let criteria: Self = serde_json::from_value(value.clone()).ok()?;
        (!criteria.is_empty()).then_some(criteria)
    }

    pub fn is_empty(&self) -> bool {
        self.activities.is_empty()
            && self.min_grade.is_none()
            && self.complete_on.is_none()
            && self.duration_days.is_none()
            && !self.self_completion
            && !self.teacher_mark
    }
}

/// One criterion's standing for a learner, shown on the course home.
#[derive(Clone, Debug, Serialize)]
pub struct Requirement {
    pub key: &'static str,
    pub label: String,
    pub met: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Standing {
    pub aggregation: Aggregation,
    pub requirements: Vec<Requirement>,
    pub complete: bool,
    pub self_completion: bool,
    pub self_marked: bool,
}

/// Evaluates saved criteria for a learner. `None` when the course uses the default rules.
pub async fn standing(course: &Course, user_id: i64) -> laravel::Result<Option<Standing>> {
    let Some(criteria) = Criteria::of(course) else {
        return Ok(None);
    };

    let modules = super::outline::modules(course.id).await?;
    let all = completion::states(course.id, &modules, &[user_id]).await?;
    let states: HashMap<i64, State> = all
        .into_iter()
        .map(|((module_id, _), state)| (module_id, state))
        .collect();
    let summaries = super::outline::summaries(course.id, &modules).await?;
    let enrollment = Enrollment::find_for(user_id, course.id).await?;
    let marks: Vec<String> = CourseCompletionMark::query()
        .filter(CourseCompletionMark::course_id.eq(course.id) & CourseCompletionMark::user_id.eq(user_id))
        .pluck(CourseCompletionMark::kind)
        .await?;
    let now = laravel::now().timestamp();

    let mut requirements = Vec::new();
    let chosen: Vec<&CourseModule> = modules
        .iter()
        .filter(|module| criteria.activities.contains(&module.id))
        .collect();
    if !chosen.is_empty() {
        let done: Vec<bool> = chosen
            .iter()
            .map(|module| states.get(&module.id).is_some_and(|state| state.complete))
            .collect();
        let names: Vec<String> = chosen
            .iter()
            .map(|module| {
                summaries
                    .get(&module.id)
                    .map_or_else(|| module.kind.clone(), |summary| summary.title.clone())
            })
            .collect();
        let (met, label) = match criteria.activity_aggregation {
            Aggregation::All => (
                done.iter().all(|done| *done),
                format!("Complete {}", join_names(&names, "and")),
            ),
            Aggregation::Any => (
                done.iter().any(|done| *done),
                format!("Complete {}", join_names(&names, "or")),
            ),
        };
        requirements.push(Requirement {
            key: "activities",
            label,
            met,
        });
    }

    if let Some(min) = criteria.min_grade {
        let grade = course_grade(course.id, user_id).await?;
        requirements.push(Requirement {
            key: "grade",
            label: format!("Reach a course grade of at least {min}%"),
            met: grade.is_some_and(|grade| grade >= min),
        });
    }

    if let Some(on) = criteria.complete_on {
        requirements.push(Requirement {
            key: "date",
            label: format!("Stay enrolled until {}", on.strftime("%-d %b %Y")),
            met: now >= on,
        });
    }

    if let Some(days) = criteria.duration_days {
        let since = enrollment.as_ref().map(|enrollment| enrollment.created_at);
        requirements.push(Requirement {
            key: "duration",
            label: format!("Stay enrolled for {days} days"),
            met: since.is_some_and(|since| since.checked_add((days * 24).hours()).is_ok_and(|due| now >= due)),
        });
    }

    let self_marked = marks.iter().any(|kind| kind == "self");
    if criteria.self_completion {
        requirements.push(Requirement {
            key: "self",
            label: "Mark the course complete yourself".to_owned(),
            met: self_marked,
        });
    }

    if criteria.teacher_mark {
        requirements.push(Requirement {
            key: "teacher",
            label: "Your teacher marks you complete".to_owned(),
            met: marks.iter().any(|kind| kind == "teacher"),
        });
    }

    let complete = match criteria.aggregation {
        Aggregation::All => requirements.iter().all(|requirement| requirement.met),
        Aggregation::Any => requirements.iter().any(|requirement| requirement.met),
    };

    Ok(Some(Standing {
        aggregation: criteria.aggregation,
        requirements,
        complete,
        self_completion: criteria.self_completion,
        self_marked,
    }))
}

/// The learner's average percentage across graded assessments in the course.
pub async fn course_grade(course_id: i64, user_id: i64) -> laravel::Result<Option<f64>> {
    db::query!(
        "SELECT AVG(best)::float8 FROM (
             SELECT MAX(s.score) AS best FROM assessment_submissions s
             JOIN assessments a ON a.id = s.assessment_id
             WHERE a.course_id = {course_id} AND s.user_id = {user_id} AND NOT s.is_preview AND s.status <> 'submitted'
             GROUP BY s.assessment_id
         ) grades"
    )
    .scalar::<Option<f64>>()
    .await
    .map(Option::flatten)
}

fn join_names(names: &[String], word: &str) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} {word} {last}", rest.join(", ")),
    }
}
