//! Choice: a single poll question with single or multiple answers, per-option limits, a results
//! policy, anonymity, and an optional close date.

use laravel::db;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{Viewer, record_event};
use crate::models::{ChoiceAnswer, ChoiceOption, CollaborativeActivity, Course};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub multiple: bool,
    pub allow_update: bool,
    pub limit_answers: bool,
    /// `never`, `after_answer`, `after_close` or `always`.
    pub show_results: String,
    pub anonymous: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            multiple: false,
            allow_update: true,
            limit_answers: false,
            show_results: "after_answer".to_owned(),
            anonymous: true,
        }
    }
}

pub async fn options(activity_id: i64) -> laravel::Result<Vec<ChoiceOption>> {
    ChoiceOption::query()
        .filter(ChoiceOption::activity_id.eq(activity_id))
        .order_by(ChoiceOption::position)
        .order_by(ChoiceOption::id)
        .get()
        .await
}

pub async fn my_answers(activity_id: i64, user_id: i64) -> laravel::Result<Vec<i64>> {
    ChoiceAnswer::query()
        .filter(ChoiceAnswer::activity_id.eq(activity_id) & ChoiceAnswer::user_id.eq(user_id))
        .pluck(ChoiceAnswer::option_id)
        .await
}

pub fn can_see_results(settings: &Settings, activity: &CollaborativeActivity, answered: bool, manages: bool) -> bool {
    if manages {
        return true;
    }
    match settings.show_results.as_str() {
        "always" => true,
        "after_answer" => answered,
        "after_close" => activity.is_closed(laravel::now().timestamp()),
        _ => false,
    }
}

/// Saves a learner's answer. Returns a message when the choice is closed, already answered,
/// invalid, or an option is full.
pub async fn answer(
    course: &Course,
    activity: &CollaborativeActivity,
    viewer: &Viewer,
    option_ids: &[i64],
) -> laravel::Result<Result<(), String>> {
    let settings: Settings = activity.config();
    let now = laravel::now().timestamp();
    if !activity.is_open(now) {
        return Ok(Err("This choice isn't open for answers.".into()));
    }
    let mut chosen: Vec<i64> = option_ids.to_vec();
    chosen.sort_unstable();
    chosen.dedup();
    if chosen.is_empty() {
        return Ok(Err("Choose an option.".into()));
    }
    if !settings.multiple && chosen.len() > 1 {
        return Ok(Err("Choose only one option.".into()));
    }
    let options = options(activity.id).await?;
    if chosen.iter().any(|id| !options.iter().any(|option| option.id == *id)) {
        return Ok(Err("Choose from the listed options.".into()));
    }

    let user_id = viewer.id();
    let activity_id = activity.id;
    let result = db::transaction(async |tx| {
        db::query!(
            tx,
            "SELECT id FROM collaborative_activities WHERE id = {activity_id} FOR UPDATE"
        )
        .select()
        .await?;
        let previous = db::query!(
            tx,
            "SELECT option_id FROM choice_answers WHERE activity_id = {activity_id} AND user_id = {user_id}"
        )
        .select_as::<i64>()
        .await?;
        if !previous.is_empty() && !settings.allow_update {
            return Ok(Err("You've already answered and answers can't be changed.".to_owned()));
        }
        if settings.limit_answers {
            for option in options.iter().filter(|option| chosen.contains(&option.id)) {
                let Some(limit) = option.max_answers else { continue };
                if previous.contains(&option.id) {
                    continue;
                }
                let option_id = option.id;
                let taken = db::query!(tx, "SELECT COUNT(*) FROM choice_answers WHERE option_id = {option_id}")
                    .scalar::<i64>()
                    .await?
                    .unwrap_or(0);
                if taken >= i64::from(limit) {
                    return Ok(Err(format!("“{}” is full. Choose another option.", option.text)));
                }
            }
        }
        db::query!(
            tx,
            "DELETE FROM choice_answers WHERE activity_id = {activity_id} AND user_id = {user_id}"
        )
        .statement()
        .await?;
        let now = laravel::now().timestamp();
        for option_id in &chosen {
            db::query!(
                tx,
                "INSERT INTO choice_answers (activity_id, option_id, user_id, created_at, updated_at)
                 VALUES ({activity_id}, {option_id}, {user_id}, {now}, {now})"
            )
            .statement()
            .await?;
        }
        Ok(Ok(previous.is_empty()))
    })
    .await?;

    let first = match result {
        Ok(first) => first,
        Err(message) => return Ok(Err(message)),
    };
    let payload = if settings.anonymous {
        json!({ "options": chosen.len() })
    } else {
        json!({ "option_ids": chosen })
    };
    record_event(
        "choice.answered",
        course,
        activity,
        (!settings.anonymous).then_some(user_id),
        payload,
        format!("{}:{}:{}", activity.id, user_id, laravel::str::random(12)),
    )
    .await?;
    if first {
        super::progress_changed(user_id, course).await?;
    }
    Ok(Ok(()))
}

pub async fn remove_answer(
    course: &Course,
    activity: &CollaborativeActivity,
    user_id: i64,
) -> laravel::Result<Result<(), String>> {
    let settings: Settings = activity.config();
    if !settings.allow_update || !activity.is_open(laravel::now().timestamp()) {
        return Ok(Err("Answers can't be changed.".into()));
    }
    ChoiceAnswer::query()
        .filter(ChoiceAnswer::activity_id.eq(activity.id) & ChoiceAnswer::user_id.eq(user_id))
        .delete()
        .await?;
    super::progress_changed(user_id, course).await?;
    Ok(Ok(()))
}

#[derive(Clone, Debug, Serialize)]
pub struct OptionResult {
    pub id: i64,
    pub text: String,
    pub count: i64,
    pub max_answers: Option<i32>,
    /// Who chose it; only filled for named choices shown to someone allowed to see names.
    pub names: Vec<String>,
}

/// Counts per option, limited to the groups the viewer can see. Names only when the choice isn't
/// anonymous (teachers never see names on anonymous choices either).
pub async fn results(activity: &CollaborativeActivity, viewer: &Viewer) -> laravel::Result<Vec<OptionResult>> {
    let settings: Settings = activity.config();
    let options = options(activity.id).await?;
    let mut answers = ChoiceAnswer::query()
        .filter(ChoiceAnswer::activity_id.eq(activity.id))
        .get()
        .await?;
    if let Some(groups) = &viewer.visible_groups {
        let members = crate::actions::groups::members_in(groups).await?;
        answers.retain(|answer| members.contains(&answer.user_id) || answer.user_id == viewer.id());
    }
    let names = if settings.anonymous {
        Default::default()
    } else {
        let ids: Vec<i64> = answers.iter().map(|answer| answer.user_id).collect();
        super::names(&ids).await?
    };

    Ok(options
        .into_iter()
        .map(|option| {
            let chosen: Vec<&ChoiceAnswer> = answers.iter().filter(|answer| answer.option_id == option.id).collect();
            let mut who: Vec<String> = chosen
                .iter()
                .filter_map(|answer| names.get(&answer.user_id).cloned())
                .collect();
            who.sort();
            OptionResult {
                id: option.id,
                text: option.text,
                count: chosen.len() as i64,
                max_answers: option.max_answers,
                names: who,
            }
        })
        .collect())
}
