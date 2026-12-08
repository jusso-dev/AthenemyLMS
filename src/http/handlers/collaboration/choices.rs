//! Answering a choice, seeing its results, and the teacher's option list.

use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use super::activities::managed;
use super::{back_to, frame, toast};
use crate::actions::collaboration::{self, activity_ref, choice, course_ref};
use crate::models::{ChoiceOption, CollaborativeActivity, Course, User};

pub async fn show(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
) -> laravel::Result<Page> {
    let (activity, viewer) = collaboration::open(user, &course, "choice", collaborative_activity, true).await?;
    let settings: choice::Settings = activity.config();
    let options = choice::options(activity.id).await?;
    let mine = choice::my_answers(activity.id, viewer.id()).await?;
    let open = activity.is_open(laravel::now().timestamp());
    let results = if choice::can_see_results(&settings, &activity, !mine.is_empty(), viewer.manages) {
        Some(choice::results(&activity, &viewer).await?)
    } else {
        None
    };
    let counts = choice::results(&activity, &viewer).await?;

    Ok(inertia::render(
        "collaboration/Choice",
        props! {
            course => course_ref(&course),
            activity => activity_ref(&course, &activity),
            settings => json!({ "multiple": settings.multiple, "allow_update": settings.allow_update, "anonymous": settings.anonymous, "show_results": settings.show_results, "limit_answers": settings.limit_answers }),
            options => options.iter().map(|option| {
                let taken = counts.iter().find(|result| result.id == option.id).map_or(0, |result| result.count);
                json!({
                    "id": option.id,
                    "text": option.text,
                    "full": settings.limit_answers && option.max_answers.is_some_and(|max| taken >= i64::from(max)) && !mine.contains(&option.id),
                    "remaining": if settings.limit_answers { option.max_answers.map(|max| (i64::from(max) - taken).max(0)) } else { None },
                })
            }).collect::<Vec<_>>(),
            mine,
            open,
            can_answer => open && viewer.enrolled && (settings.allow_update || choice::my_answers(activity.id, viewer.id()).await?.is_empty()),
            results,
            frame => frame(&course, &viewer).await?,
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct AnswerForm {
    #[serde(default)]
    #[validate(max_items(50))]
    pub options: Vec<i64>,
}

pub async fn answer(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    Valid(input): Valid<AnswerForm>,
) -> laravel::Result<Redirect> {
    let (activity, viewer) = collaboration::open(user, &course, "choice", collaborative_activity, false).await?;
    laravel::abort_unless(viewer.enrolled, 403)?;
    if let Err(message) = choice::answer(&course, &activity, &viewer, &input.options).await? {
        invalid!(options => message);
    }
    toast("Answer saved.")?;
    Ok(back_to(&course, &activity))
}

pub async fn remove_answer(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
) -> laravel::Result<Redirect> {
    let (activity, viewer) = collaboration::open(user, &course, "choice", collaborative_activity, false).await?;
    if let Err(message) = choice::remove_answer(&course, &activity, viewer.id()).await? {
        invalid!(options => message);
    }
    toast("Answer removed.")?;
    Ok(back_to(&course, &activity))
}

#[laravel::input]
#[validate(authenticated)]
pub struct OptionForm {
    #[validate(required, min_length(1), max_length(255))]
    pub text: String,
    #[validate(min_value(1), max_value(100000))]
    pub max_answers: Option<i32>,
}

pub async fn store_option(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    Valid(input): Valid<OptionForm>,
) -> laravel::Result<Redirect> {
    let activity = choice_of(&user, &course, collaborative_activity).await?;
    let position = choice::options(activity.id).await?.len() as i32;
    create!(ChoiceOption {
        activity_id: activity.id,
        text: input.text.trim(),
        max_answers: input.max_answers,
        position,
    })
    .await?;
    toast("Option added.")?;
    Ok(Redirect::to(collaboration::teacher_url(&course, &activity)))
}

pub async fn destroy_option(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    choice_option: ChoiceOption,
) -> laravel::Result<Redirect> {
    let activity = choice_of(&user, &course, collaborative_activity).await?;
    laravel::abort_unless(choice_option.activity_id == activity.id, 404)?;
    choice_option.delete().await?;
    toast("Option removed.")?;
    Ok(Redirect::to(collaboration::teacher_url(&course, &activity)))
}

async fn choice_of(
    user: &User,
    course: &Course,
    activity: CollaborativeActivity,
) -> laravel::Result<CollaborativeActivity> {
    let activity = managed(user, course, activity).await?;
    laravel::abort_unless(activity.kind == "choice", 404)?;
    Ok(activity)
}
