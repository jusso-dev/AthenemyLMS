//! Restrict access: conditional availability for activities and sections, evaluated on the server
//! for every learner request. Rules nest as AND/OR sets of conditions.

use std::collections::HashMap;

use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use super::completion::State;
use crate::models::{CourseModule, User};

/// The profile fields a restriction may test.
#[derive(Clone, Copy, Debug)]
pub struct Profile<'a> {
    pub email: &'a str,
    pub name: &'a str,
    pub timezone: &'a str,
}

impl<'a> From<&'a User> for Profile<'a> {
    fn from(user: &'a User) -> Self {
        Self {
            email: &user.email,
            name: &user.name,
            timezone: &user.timezone,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    #[default]
    And,
    Or,
}

/// A set of conditions. `show` decides whether learners who don't meet it still see the activity,
/// greyed out with the reason, or don't see it at all. Only the outermost set's `show` matters.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Restriction {
    pub op: Op,
    #[serde(default = "shown")]
    pub show: bool,
    pub conditions: Vec<Condition>,
}

fn shown() -> bool {
    true
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DateDirection {
    From,
    Until,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompletionNeed {
    Complete,
    CompletePass,
    CompleteFail,
    Incomplete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfileField {
    Email,
    Name,
    Timezone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfileOperator {
    Is,
    Contains,
    StartsWith,
    EndsWith,
    IsEmpty,
    NotEmpty,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Condition {
    Date {
        direction: DateDirection,
        at: Timestamp,
    },
    Completion {
        module_id: i64,
        need: CompletionNeed,
    },
    Grade {
        module_id: i64,
        min: Option<f64>,
        max: Option<f64>,
    },
    /// Membership of a specific group, or of any group when `group_id` is empty.
    Group {
        group_id: Option<i64>,
    },
    Grouping {
        grouping_id: i64,
    },
    Profile {
        field: ProfileField,
        operator: ProfileOperator,
        #[serde(default)]
        value: String,
    },
    Set(Restriction),
}

impl Restriction {
    pub fn parse(value: Option<&serde_json::Value>) -> Option<Self> {
        let restriction: Self = serde_json::from_value(value?.clone()).ok()?;
        (!restriction.conditions.is_empty()).then_some(restriction)
    }

    /// Module ids this rule refers to, so the editor can refuse references to other courses.
    pub fn referenced_modules(&self) -> Vec<i64> {
        self.conditions
            .iter()
            .flat_map(|condition| match condition {
                Condition::Completion { module_id, .. } | Condition::Grade { module_id, .. } => vec![*module_id],
                Condition::Set(inner) => inner.referenced_modules(),
                _ => Vec::new(),
            })
            .collect()
    }

    pub fn referenced_groups(&self) -> (Vec<i64>, Vec<i64>) {
        let mut groups = Vec::new();
        let mut groupings = Vec::new();
        for condition in &self.conditions {
            match condition {
                Condition::Group { group_id: Some(id) } => groups.push(*id),
                Condition::Grouping { grouping_id } => groupings.push(*grouping_id),
                Condition::Set(inner) => {
                    let (inner_groups, inner_groupings) = inner.referenced_groups();
                    groups.extend(inner_groups);
                    groupings.extend(inner_groupings);
                }
                _ => {}
            }
        }
        (groups, groupings)
    }

    pub fn depth(&self) -> usize {
        1 + self
            .conditions
            .iter()
            .map(|condition| match condition {
                Condition::Set(inner) => inner.depth(),
                _ => 0,
            })
            .max()
            .unwrap_or(0)
    }
}

/// What the learner's restriction check needs to know about them and the course.
pub struct Context<'a> {
    pub profile: Profile<'a>,
    pub now: Timestamp,
    /// Completion state per module for this learner.
    pub states: &'a HashMap<i64, State>,
    /// Module titles, for reasons like "Available after you complete Intro".
    pub titles: &'a HashMap<i64, String>,
    pub group_ids: &'a [i64],
    /// Group ids in each grouping of the course.
    pub groupings: &'a HashMap<i64, Vec<i64>>,
    pub group_names: &'a HashMap<i64, String>,
    pub grouping_names: &'a HashMap<i64, String>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Availability {
    pub available: bool,
    /// Whether the learner may see it at all; false hides an unavailable item from the outline.
    pub visible: bool,
    /// Learner-facing explanation, e.g. "Available after you complete Intro".
    pub reason: Option<String>,
}

impl Availability {
    pub fn open() -> Self {
        Self {
            available: true,
            visible: true,
            reason: None,
        }
    }
}

/// Checks a module (its own dates and rule, then its section's rule) for a learner.
pub fn check(module: &CourseModule, section: Option<&Restriction>, context: &Context<'_>) -> Availability {
    let mut reasons = Vec::new();
    let mut visible = true;

    if let Some(section) = section
        && !holds(section, context)
    {
        visible &= section.show;
        reasons.push(describe(section, context));
    }

    if let Some(from) = module.available_from
        && from > context.now
    {
        reasons.push(format!("Available from {}", format_time(from)));
    }
    if let Some(until) = module.available_until
        && until <= context.now
    {
        reasons.push(format!("Closed on {}", format_time(until)));
    }

    if let Some(rule) = Restriction::parse(module.restrictions.as_ref())
        && !holds(&rule, context)
    {
        visible &= rule.show;
        reasons.push(describe(&rule, context));
    }

    Availability {
        available: reasons.is_empty(),
        visible: reasons.is_empty() || visible,
        reason: (!reasons.is_empty()).then(|| reasons.join(" · ")),
    }
}

/// Checks a section's own rule.
pub fn check_section(rule: Option<&Restriction>, context: &Context<'_>) -> Availability {
    match rule {
        Some(rule) if !holds(rule, context) => Availability {
            available: false,
            visible: rule.show,
            reason: Some(describe(rule, context)),
        },
        _ => Availability::open(),
    }
}

pub fn holds(rule: &Restriction, context: &Context<'_>) -> bool {
    let mut results = rule
        .conditions
        .iter()
        .map(|condition| condition_holds(condition, context));
    match rule.op {
        Op::And => results.all(|ok| ok),
        Op::Or => results.any(|ok| ok),
    }
}

fn condition_holds(condition: &Condition, context: &Context<'_>) -> bool {
    match condition {
        Condition::Date { direction, at } => match direction {
            DateDirection::From => context.now >= *at,
            DateDirection::Until => context.now < *at,
        },
        Condition::Completion { module_id, need } => {
            let state = context.states.get(module_id).cloned().unwrap_or_default();
            match need {
                CompletionNeed::Complete => state.complete,
                CompletionNeed::CompletePass => state.complete && state.passed != Some(false),
                CompletionNeed::CompleteFail => state.passed == Some(false),
                CompletionNeed::Incomplete => !state.complete,
            }
        }
        Condition::Grade { module_id, min, max } => {
            let Some(grade) = context.states.get(module_id).and_then(|state| state.grade) else {
                return false;
            };
            min.is_none_or(|min| grade >= min) && max.is_none_or(|max| grade < max)
        }
        Condition::Group { group_id } => match group_id {
            Some(id) => context.group_ids.contains(id),
            None => !context.group_ids.is_empty(),
        },
        Condition::Grouping { grouping_id } => context
            .groupings
            .get(grouping_id)
            .is_some_and(|groups| groups.iter().any(|id| context.group_ids.contains(id))),
        Condition::Profile { field, operator, value } => {
            let actual = match field {
                ProfileField::Email => context.profile.email.to_lowercase(),
                ProfileField::Name => context.profile.name.to_lowercase(),
                ProfileField::Timezone => context.profile.timezone.to_lowercase(),
            };
            let expected = value.trim().to_lowercase();
            match operator {
                ProfileOperator::Is => actual == expected,
                ProfileOperator::Contains => actual.contains(&expected),
                ProfileOperator::StartsWith => actual.starts_with(&expected),
                ProfileOperator::EndsWith => actual.ends_with(&expected),
                ProfileOperator::IsEmpty => actual.trim().is_empty(),
                ProfileOperator::NotEmpty => !actual.trim().is_empty(),
            }
        }
        Condition::Set(inner) => holds(inner, context),
    }
}

/// A plain-language explanation of what the learner still needs, listing only unmet conditions
/// of an AND set and every alternative of an OR set.
pub fn describe(rule: &Restriction, context: &Context<'_>) -> String {
    let parts: Vec<String> = match rule.op {
        Op::And => rule
            .conditions
            .iter()
            .filter(|condition| !condition_holds(condition, context))
            .map(|condition| describe_condition(condition, context))
            .collect(),
        Op::Or => rule
            .conditions
            .iter()
            .map(|condition| describe_condition(condition, context))
            .collect(),
    };

    match (rule.op, parts.len()) {
        (_, 0) => "Not available yet".to_owned(),
        (_, 1) => parts.into_iter().next().unwrap_or_default(),
        (Op::And, _) => parts.join(" and "),
        (Op::Or, _) => format!("Available if any of: {}", parts.join("; or ")),
    }
}

fn describe_condition(condition: &Condition, context: &Context<'_>) -> String {
    let title = |id: &i64| {
        context
            .titles
            .get(id)
            .cloned()
            .unwrap_or_else(|| "another activity".to_owned())
    };
    match condition {
        Condition::Date { direction, at } => match direction {
            DateDirection::From => format!("Available from {}", format_time(*at)),
            DateDirection::Until => format!("Available until {}", format_time(*at)),
        },
        Condition::Completion { module_id, need } => match need {
            CompletionNeed::Complete => format!("Available after you complete {}", title(module_id)),
            CompletionNeed::CompletePass => format!("Available after you pass {}", title(module_id)),
            CompletionNeed::CompleteFail => format!("Available if you don't pass {}", title(module_id)),
            CompletionNeed::Incomplete => format!("Available until you complete {}", title(module_id)),
        },
        Condition::Grade { module_id, min, max } => match (min, max) {
            (Some(min), Some(max)) => {
                format!(
                    "Available if you score between {min}% and {max}% in {}",
                    title(module_id)
                )
            }
            (Some(min), None) => format!("Available if you score at least {min}% in {}", title(module_id)),
            (None, Some(max)) => format!("Available if you score below {max}% in {}", title(module_id)),
            (None, None) => format!("Available once {} is graded", title(module_id)),
        },
        Condition::Group { group_id } => match group_id.and_then(|id| context.group_names.get(&id)) {
            Some(name) => format!("Available to members of {name}"),
            None => "Available to members of a group".to_owned(),
        },
        Condition::Grouping { grouping_id } => match context.grouping_names.get(grouping_id) {
            Some(name) => format!("Available to members of {name}"),
            None => "Available to members of a grouping".to_owned(),
        },
        Condition::Profile { field, operator, value } => {
            let field = match field {
                ProfileField::Email => "email address",
                ProfileField::Name => "name",
                ProfileField::Timezone => "timezone",
            };
            match operator {
                ProfileOperator::Is => format!("Available if your {field} is {value}"),
                ProfileOperator::Contains => format!("Available if your {field} contains {value}"),
                ProfileOperator::StartsWith => format!("Available if your {field} starts with {value}"),
                ProfileOperator::EndsWith => format!("Available if your {field} ends with {value}"),
                ProfileOperator::IsEmpty => format!("Available if your {field} is empty"),
                ProfileOperator::NotEmpty => format!("Available if your profile has a {field}"),
            }
        }
        Condition::Set(inner) => format!("({})", describe(inner, context)),
    }
}

fn format_time(at: Timestamp) -> String {
    at.strftime("%-d %b %Y, %H:%M UTC").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use laravel::time::ToSpan;

    fn now() -> Timestamp {
        "2026-06-01T12:00:00Z".parse().expect("timestamp")
    }
    use serde_json::json;

    fn user(email: &str) -> Profile<'_> {
        Profile {
            email,
            name: "Lee Learner",
            timezone: "UTC",
        }
    }

    struct Fixture {
        states: HashMap<i64, State>,
        titles: HashMap<i64, String>,
        groupings: HashMap<i64, Vec<i64>>,
        names: HashMap<i64, String>,
    }

    impl Fixture {
        fn new() -> Self {
            Self {
                states: HashMap::new(),
                titles: HashMap::from([(1, "Intro".to_owned()), (2, "Quiz".to_owned())]),
                groupings: HashMap::from([(5, vec![10, 11])]),
                names: HashMap::from([(10, "Blue".to_owned())]),
            }
        }

        fn context<'a>(&'a self, profile: &Profile<'a>, groups: &'a [i64]) -> Context<'a> {
            Context {
                profile: *profile,
                now: now(),
                states: &self.states,
                titles: &self.titles,
                group_ids: groups,
                groupings: &self.groupings,
                group_names: &self.names,
                grouping_names: &self.names,
            }
        }
    }

    fn rule(value: serde_json::Value) -> Restriction {
        serde_json::from_value(value).expect("restriction")
    }

    #[test]
    fn nested_and_or_sets_combine() {
        let mut fixture = Fixture::new();
        let learner = user("lee@acme.test");
        let rule = rule(json!({
            "op": "and",
            "conditions": [
                { "type": "completion", "module_id": 1, "need": "complete" },
                { "type": "set", "op": "or", "conditions": [
                    { "type": "profile", "field": "email", "operator": "ends_with", "value": "@acme.test" },
                    { "type": "group", "group_id": 10 }
                ]}
            ]
        }));

        assert!(!holds(&rule, &fixture.context(&learner, &[])));
        assert_eq!(
            describe(&rule, &fixture.context(&learner, &[])),
            "Available after you complete Intro"
        );

        fixture.states.insert(
            1,
            State {
                tracked: true,
                complete: true,
                ..State::default()
            },
        );
        assert!(holds(&rule, &fixture.context(&learner, &[])));

        let outsider = user("sam@other.test");
        assert!(!holds(&rule, &fixture.context(&outsider, &[])));
        assert!(holds(&rule, &fixture.context(&outsider, &[10])));
        assert_eq!(rule.depth(), 2);
    }

    #[test]
    fn grades_dates_and_groupings() {
        let mut fixture = Fixture::new();
        let learner = user("lee@acme.test");
        fixture.states.insert(
            2,
            State {
                grade: Some(65.0),
                passed: Some(false),
                ..State::default()
            },
        );
        let grade = rule(json!({ "conditions": [{ "type": "grade", "module_id": 2, "min": 70.0 }] }));
        assert!(!holds(&grade, &fixture.context(&learner, &[])));
        let fail = rule(json!({ "conditions": [{ "type": "completion", "module_id": 2, "need": "complete_fail" }] }));
        assert!(holds(&fail, &fixture.context(&learner, &[])));

        let later = now().checked_add(48.hours()).expect("later");
        let dated = Restriction {
            op: Op::Or,
            show: false,
            conditions: vec![
                Condition::Date {
                    direction: DateDirection::From,
                    at: later,
                },
                Condition::Grouping { grouping_id: 5 },
            ],
        };
        assert!(!holds(&dated, &fixture.context(&learner, &[])));
        assert!(holds(&dated, &fixture.context(&learner, &[11])));
        assert!(describe(&dated, &fixture.context(&learner, &[])).starts_with("Available if any of: Available from"));
    }
}
