//! Activity completion: the rule a teacher sets per activity, and each learner's state against it.

use std::collections::HashMap;

use laravel::db;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{Evidence, Signal, kind};
use crate::actions::events::{self, NewEvent};
use crate::models::{Course, CourseModule, Enrollment, User};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Not tracked: never counts towards progress.
    None,
    /// The learner ticks it off themselves.
    #[default]
    Manual,
    /// Complete once every chosen condition holds.
    Automatic,
}

/// Moodle-style completion conditions. With `Automatic`, every condition that is switched on must hold.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rule {
    pub mode: Mode,
    pub view: bool,
    pub native: bool,
    pub grade: bool,
    pub pass: bool,
    pub posts: Option<i64>,
    pub attendance: bool,
    pub entries: Option<i64>,
}

impl Rule {
    pub fn manual() -> Self {
        Self::default()
    }

    pub fn automatic(conditions: impl FnOnce(&mut Self)) -> Self {
        let mut rule = Self {
            mode: Mode::Automatic,
            ..Self::default()
        };
        conditions(&mut rule);
        rule
    }

    pub fn of(module: &CourseModule) -> Self {
        serde_json::from_value(module.completion.clone()).unwrap_or_default()
    }

    pub fn is_tracked(&self) -> bool {
        self.mode != Mode::None
    }

    /// The signals this rule depends on, so a kind that can't report one is rejected up front.
    pub fn signals(&self) -> Vec<Signal> {
        let mut signals = Vec::new();
        if self.view {
            signals.push(Signal::View);
        }
        if self.native {
            signals.push(Signal::Native);
        }
        if self.grade {
            signals.push(Signal::Grade);
        }
        if self.pass {
            signals.push(Signal::Pass);
        }
        if self.posts.is_some() {
            signals.push(Signal::Posts);
        }
        if self.attendance {
            signals.push(Signal::Attendance);
        }
        if self.entries.is_some() {
            signals.push(Signal::Entries);
        }
        signals
    }

    /// A short, learner-facing description such as "Pass it" or "View it".
    pub fn describe(&self) -> Option<String> {
        match self.mode {
            Mode::None => None,
            Mode::Manual => Some("Mark it done".to_owned()),
            Mode::Automatic => {
                let mut parts = Vec::new();
                if self.view {
                    parts.push("view it".to_owned());
                }
                if self.native {
                    parts.push("finish it".to_owned());
                }
                if self.grade {
                    parts.push("receive a grade".to_owned());
                }
                if self.pass {
                    parts.push("pass it".to_owned());
                }
                if let Some(posts) = self.posts {
                    parts.push(match posts {
                        1 => "post once in the discussions".to_owned(),
                        n => format!("post {n} times in the discussions"),
                    });
                }
                if self.attendance {
                    parts.push("attend".to_owned());
                }
                if let Some(entries) = self.entries {
                    parts.push(match entries {
                        1 => "contribute once".to_owned(),
                        n => format!("contribute {n} times"),
                    });
                }
                let mut text = parts.join(", ");
                if let Some(first) = text.get_mut(0..1) {
                    first.make_ascii_uppercase();
                }
                Some(text)
            }
        }
    }
}

/// One learner's standing in one activity.
#[derive(Clone, Debug, Default, Serialize)]
pub struct State {
    pub tracked: bool,
    pub complete: bool,
    pub viewed: bool,
    /// `Some(false)` once a graded attempt failed; `Some(true)` once one passed.
    pub passed: Option<bool>,
    pub grade: Option<f64>,
}

/// Every learner's state in every module, keyed by `(module_id, user_id)`.
pub async fn states(
    course_id: i64,
    modules: &[CourseModule],
    user_ids: &[i64],
) -> laravel::Result<HashMap<(i64, i64), State>> {
    let mut states = HashMap::new();
    if modules.is_empty() || user_ids.is_empty() {
        return Ok(states);
    }

    let mut by_kind: HashMap<&str, Vec<&CourseModule>> = HashMap::new();
    for module in modules {
        by_kind.entry(module.kind.as_str()).or_default().push(module);
    }

    let mut evidence: HashMap<(i64, i64), Evidence> = HashMap::new();
    for (key, group) in &by_kind {
        let Some(kind) = kind(key) else { continue };
        let ref_ids: Vec<i64> = group.iter().filter_map(|module| module.ref_id).collect();
        for item in kind.evidence(course_id, user_ids.to_vec(), ref_ids).await? {
            for module in group
                .iter()
                .filter(|module| item.ref_id.is_none() || item.ref_id == module.ref_id)
            {
                evidence.insert((module.id, item.user_id), item.clone());
            }
        }
    }

    for row in recorded(modules, user_ids).await? {
        let entry = evidence
            .entry((row.course_module_id, row.user_id))
            .or_insert_with(|| Evidence {
                user_id: row.user_id,
                ..Evidence::default()
            });
        entry.viewed |= row.viewed_at.is_some();
        entry.manual_complete |= row.manual_completed_at.is_some();
    }

    for module in modules {
        let rule = Rule::of(module);
        for user_id in user_ids {
            let evidence = evidence.get(&(module.id, *user_id)).cloned().unwrap_or_default();
            states.insert((module.id, *user_id), evaluate(&rule, &evidence));
        }
    }

    Ok(states)
}

pub fn evaluate(rule: &Rule, evidence: &Evidence) -> State {
    let complete = match rule.mode {
        Mode::None => false,
        Mode::Manual => evidence.manual_complete,
        Mode::Automatic => {
            let conditions = rule.signals();
            !conditions.is_empty()
                && (!rule.view || evidence.viewed)
                && (!rule.native || evidence.native_complete)
                && (!rule.grade || evidence.grade.is_some())
                && (!rule.pass || evidence.passed == Some(true))
                && rule.posts.is_none_or(|needed| evidence.posts >= needed)
                && (!rule.attendance || evidence.attended)
                && rule.entries.is_none_or(|needed| evidence.entries >= needed)
        }
    };

    State {
        tracked: rule.is_tracked(),
        complete,
        viewed: evidence.viewed || evidence.manual_complete,
        passed: evidence.passed,
        grade: evidence.grade,
    }
}

#[derive(db::FromRow)]
struct Recorded {
    course_module_id: i64,
    user_id: i64,
    viewed_at: Option<Timestamp>,
    manual_completed_at: Option<Timestamp>,
}

async fn recorded(modules: &[CourseModule], user_ids: &[i64]) -> laravel::Result<Vec<Recorded>> {
    let module_ids: Vec<i64> = modules.iter().map(|module| module.id).collect();
    db::query!(
        "SELECT course_module_id, user_id, viewed_at, manual_completed_at FROM course_module_completions
         WHERE course_module_id IN ({...module_ids}) AND user_id IN ({...user_ids})"
    )
    .select_as::<Recorded>()
    .await
}

/// Notes that a learner opened an activity; completes it when its rule is "view".
pub async fn record_view(user: &User, course: &Course, module: &CourseModule) -> laravel::Result<()> {
    let (module_id, user_id) = (module.id, user.id);
    let now = laravel::now().timestamp();
    db::query!(
        "INSERT INTO course_module_completions (course_module_id, user_id, viewed_at, created_at, updated_at)
         VALUES ({module_id}, {user_id}, {now}, {now}, {now})
         ON CONFLICT (course_module_id, user_id) DO UPDATE
           SET viewed_at = COALESCE(course_module_completions.viewed_at, EXCLUDED.viewed_at)"
    )
    .statement()
    .await?;

    if Rule::of(module).view {
        crate::actions::learning::evaluate_completion(user, course).await?;
    }

    Ok(())
}

/// Ticks a manually completed activity on or off for the learner.
pub async fn set_manual(user: &User, course: &Course, module: &CourseModule, done: bool) -> laravel::Result<()> {
    let (module_id, user_id) = (module.id, user.id);
    let now = laravel::now().timestamp();
    let at = done.then_some(now);
    db::query!(
        "INSERT INTO course_module_completions (course_module_id, user_id, manual_completed_at, created_at, updated_at)
         VALUES ({module_id}, {user_id}, {at}, {now}, {now})
         ON CONFLICT (course_module_id, user_id) DO UPDATE
           SET manual_completed_at = EXCLUDED.manual_completed_at, updated_at = EXCLUDED.updated_at"
    )
    .statement()
    .await?;
    if !done {
        db::query!(
            "UPDATE course_module_completions SET state = 'incomplete', completed_at = NULL
             WHERE course_module_id = {module_id} AND user_id = {user_id}"
        )
        .update()
        .await?;
    }

    crate::actions::learning::evaluate_completion(user, course).await?;

    Ok(())
}

/// Stores each newly completed activity and records `activity.completed` for it, once per
/// completion (and again only after a progress reset).
pub async fn sync(user: &User, course: &Course) -> laravel::Result<HashMap<i64, State>> {
    let modules = super::outline::modules(course.id).await?;
    let all = states(course.id, &modules, &[user.id]).await?;
    let mine: HashMap<i64, State> = all
        .into_iter()
        .map(|((module_id, _), state)| (module_id, state))
        .collect();

    let module_ids: Vec<i64> = modules.iter().map(|module| module.id).collect();
    let user_id = user.id;
    let already: Vec<i64> = if module_ids.is_empty() {
        Vec::new()
    } else {
        db::query!(
            "SELECT course_module_id FROM course_module_completions
             WHERE user_id = {user_id} AND completed_at IS NOT NULL AND course_module_id IN ({...module_ids})"
        )
        .select_as::<i64>()
        .await?
    };
    let reset_at = Enrollment::find_for(user.id, course.id)
        .await?
        .and_then(|enrollment| enrollment.progress_reset_at);

    for module in &modules {
        let Some(state) = mine.get(&module.id) else { continue };
        if !state.tracked || !state.complete || already.contains(&module.id) {
            continue;
        }
        let announce = module.kind != "lesson";

        let module_id = module.id;
        let now = laravel::now().timestamp();
        db::query!(
            "INSERT INTO course_module_completions (course_module_id, user_id, state, completed_at, created_at, updated_at)
             VALUES ({module_id}, {user_id}, 'complete', {now}, {now}, {now})
             ON CONFLICT (course_module_id, user_id) DO UPDATE
               SET state = 'complete', completed_at = EXCLUDED.completed_at, updated_at = EXCLUDED.updated_at"
        )
        .statement()
        .await?;

        // Lessons already announce themselves with `lesson.completed`...
        if !announce {
            continue;
        }
        let title = super::outline::title_of(course, module).await?;
        events::record(NewEvent {
            kind: "activity.completed",
            organization_id: course.organization_id,
            user_id: Some(user.id),
            course_id: Some(course.id),
            payload: json!({
                "user": { "id": user.id, "name": user.name, "email": user.email },
                "course": { "id": course.id, "title": course.title, "slug": course.slug },
                "activity": { "id": module.id, "kind": module.kind, "ref_id": module.ref_id, "title": title },
                "passed": state.passed,
                "grade": state.grade,
            }),
            idempotency_key: Some(match reset_at {
                Some(reset) => format!("activity.completed:{}:{}:{}", module.id, user.id, reset.as_second()),
                None => format!("activity.completed:{}:{}", module.id, user.id),
            }),
        })
        .await?;
    }

    Ok(mine)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn evidence() -> Evidence {
        Evidence::default()
    }

    #[test]
    fn automatic_rules_need_every_condition() {
        let rule = Rule::automatic(|rule| {
            rule.view = true;
            rule.pass = true;
        });
        let mut seen = evidence();
        seen.viewed = true;
        assert!(!evaluate(&rule, &seen).complete);
        seen.passed = Some(false);
        assert!(!evaluate(&rule, &seen).complete);
        seen.passed = Some(true);
        assert!(evaluate(&rule, &seen).complete);
    }

    #[test]
    fn untracked_and_empty_rules_never_complete() {
        let untracked = Rule {
            mode: Mode::None,
            ..Rule::default()
        };
        let mut done = evidence();
        done.manual_complete = true;
        assert!(!evaluate(&untracked, &done).complete);
        assert!(!evaluate(&Rule::automatic(|_| {}), &done).complete);
        assert!(evaluate(&Rule::manual(), &done).complete);
    }

    #[test]
    fn post_counts_are_thresholds() {
        let rule = Rule::automatic(|rule| rule.posts = Some(2));
        let mut posted = evidence();
        posted.posts = 1;
        assert!(!evaluate(&rule, &posted).complete);
        posted.posts = 3;
        assert!(evaluate(&rule, &posted).complete);
        assert_eq!(rule.describe().as_deref(), Some("Post 2 times in the discussions"));
    }
}
