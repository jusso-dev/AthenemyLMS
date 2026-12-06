//! Responding to a feedback survey, its results, exports, and the teacher's question builder.

use std::collections::HashMap;

use laravel::http::Download;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use rust_xlsxwriter::{Format, Workbook};
use serde_json::{Value, json};

use super::activities::managed;
use super::{back_to, frame, toast};
use crate::actions::collaboration::{self, activity_ref, course_ref, database::neutralise, feedback};
use crate::models::{CollaborativeActivity, Course, FeedbackQuestion, FeedbackResponse, User};
use crate::support::lesson_content::render_markdown;

pub async fn show(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
) -> laravel::Result<Page> {
    let (activity, viewer) = collaboration::open(user, &course, "feedback", collaborative_activity, true).await?;
    let settings: feedback::Settings = activity.config();
    let questions = feedback::questions(activity.id).await?;
    let submitted = feedback::submissions_by(activity.id, viewer.id()).await?;
    let open = activity.is_open(laravel::now().timestamp());
    let can_respond = viewer.enrolled && open && (submitted == 0 || settings.multiple_submissions);
    let results = if viewer.manages || (settings.results_to_learners && submitted > 0) {
        let responses = scoped_responses(&activity, &viewer).await?;
        Some(json!({ "count": responses.len(), "questions": feedback::analyse(&questions, &responses) }))
    } else {
        None
    };

    Ok(inertia::render(
        "collaboration/Feedback",
        props! {
            course => course_ref(&course),
            activity => activity_ref(&course, &activity),
            settings => json!({ "anonymous": settings.anonymous, "multiple_submissions": settings.multiple_submissions }),
            questions => questions.iter().map(|question| json!({
                "id": question.id,
                "kind": question.kind,
                "label": question.label,
                "html": (question.kind == "info").then(|| render_markdown(&question.label)),
                "options": question.option_list(),
                "scale": feedback::scale_max(question),
                "required": question.required,
            })).collect::<Vec<_>>(),
            submitted,
            open,
            can_respond,
            results,
            export_url => viewer.manages.then(|| format!("/dashboard/courses/{}/collaboration/{}/feedback-export", course.slug, activity.id)),
            frame => frame(&course, &viewer).await?,
        },
    ))
}

/// Responses limited to the groups the viewer may see. Anonymous responses have no author, so
/// group filtering can't apply to them; staff in separate-groups mode see them all.
async fn scoped_responses(
    activity: &CollaborativeActivity,
    viewer: &collaboration::Viewer,
) -> laravel::Result<Vec<FeedbackResponse>> {
    let mut responses = feedback::responses(activity.id).await?;
    if let Some(groups) = &viewer.visible_groups {
        let members = crate::actions::groups::members_in(groups).await?;
        responses.retain(|response| {
            response
                .user_id
                .is_none_or(|id| members.contains(&id) || id == viewer.id())
        });
    }
    Ok(responses)
}

#[laravel::input]
#[validate(authenticated)]
pub struct ResponseForm {
    /// Question id → answer, sent as JSON so multi-answer questions keep their arrays.
    #[validate(required, max_length(200000))]
    pub answers: String,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    Valid(input): Valid<ResponseForm>,
) -> laravel::Result<Redirect> {
    let (activity, viewer) = collaboration::open(user, &course, "feedback", collaborative_activity, false).await?;
    laravel::abort_unless(viewer.enrolled, 403)?;
    let Ok(raw) = serde_json::from_str::<HashMap<String, Value>>(&input.answers) else {
        invalid!(answers => "Your answers couldn't be read. Reload and try again.");
    };
    let questions = feedback::questions(activity.id).await?;
    let answers = match feedback::validate(&questions, &raw) {
        Ok(answers) => answers,
        Err((field, message)) => {
            let mut errors = laravel::validation::InvalidInput::new();
            errors.add(format!("answers.{field}"), message.clone());
            errors.add("answers", message);
            return Err(errors.into());
        }
    };
    if let Err(message) = feedback::submit(&course, &activity, &viewer.user, answers).await? {
        invalid!(answers => message);
    }
    toast("Thanks — your response was recorded.")?;
    Ok(back_to(&course, &activity))
}

#[laravel::query]
pub struct ExportQuery {
    pub format: Option<String>,
}

/// Responses as CSV or XLSX for staff. Anonymous feedback exports carry no respondent column.
pub async fn export(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    Query(query): Query<ExportQuery>,
) -> laravel::Result<Download> {
    let activity = feedback_of(&user, &course, collaborative_activity).await?;
    let settings: feedback::Settings = activity.config();
    let questions = feedback::questions(activity.id).await?;
    let responses = feedback::responses(activity.id).await?;
    let ids: Vec<i64> = responses.iter().filter_map(|response| response.user_id).collect();
    let names = if settings.anonymous {
        HashMap::new()
    } else {
        collaboration::names(&ids).await?
    };
    let rows = feedback::export_rows(&settings, &questions, &responses, &names);

    if query.format.as_deref() == Some("xlsx") {
        let bytes = xlsx(&rows).map_err(|error| laravel::Error::msg(error.to_string()))?;
        return Ok(Download::new(format!("feedback-{}.xlsx", activity.id), bytes)
            .content_type("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"));
    }
    Ok(Download::new(
        format!("feedback-{}.csv", activity.id),
        collaboration::database::to_csv(&rows),
    )
    .content_type("text/csv; charset=utf-8"))
}

fn xlsx(rows: &[Vec<String>]) -> Result<Vec<u8>, rust_xlsxwriter::XlsxError> {
    let mut workbook = Workbook::new();
    let bold = Format::new().set_bold();
    let sheet = workbook.add_worksheet();
    sheet.set_name("Responses")?;
    for (r, row) in rows.iter().enumerate() {
        for (c, cell) in row.iter().enumerate() {
            let cell = neutralise(cell);
            if r == 0 {
                sheet.write_string_with_format(0, c as u16, &cell, &bold)?;
            } else if let Ok(number) = cell.parse::<f64>() {
                sheet.write_number(r as u32, c as u16, number)?;
            } else {
                sheet.write_string(r as u32, c as u16, &cell)?;
            }
        }
    }
    sheet.set_freeze_panes(1, 0)?;
    workbook.save_to_buffer()
}

#[laravel::input]
#[validate(authenticated)]
pub struct QuestionForm {
    #[validate(
        required,
        one_of(
            "multiple_choice",
            "multiple_answer",
            "rating",
            "short_text",
            "long_text",
            "numeric",
            "info"
        )
    )]
    pub kind: String,
    #[validate(required, min_length(1), max_length(5000))]
    pub label: String,
    /// One option per line (choice questions), or the top of the scale (rating).
    #[validate(max_length(5000))]
    pub options: Option<String>,
    #[serde(default)]
    pub required: bool,
}

pub async fn store_question(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    Valid(input): Valid<QuestionForm>,
) -> laravel::Result<Redirect> {
    let activity = feedback_of(&user, &course, collaborative_activity).await?;
    let options: Vec<String> = input
        .options
        .as_deref()
        .unwrap_or_default()
        .lines()
        .map(|line| line.trim().chars().take(255).collect::<String>())
        .filter(|line| !line.is_empty())
        .take(50)
        .collect();
    let options = match input.kind.as_str() {
        "multiple_choice" | "multiple_answer" if options.len() < 2 => {
            invalid!(options => "Give at least two options, one per line.")
        }
        "multiple_choice" | "multiple_answer" => options,
        "rating" => vec![
            options
                .first()
                .and_then(|max| max.parse::<i64>().ok())
                .filter(|max| (2..=10).contains(max))
                .unwrap_or(5)
                .to_string(),
        ],
        _ => Vec::new(),
    };
    feedback::add_question(&activity, &input.kind, &input.label, options, input.required).await?;
    toast("Question added.")?;
    Ok(Redirect::to(collaboration::teacher_url(&course, &activity)))
}

pub async fn destroy_question(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    feedback_question: FeedbackQuestion,
) -> laravel::Result<Redirect> {
    let activity = feedback_of(&user, &course, collaborative_activity).await?;
    laravel::abort_unless(feedback_question.activity_id == activity.id, 404)?;
    feedback_question.delete().await?;
    toast("Question removed.")?;
    Ok(Redirect::to(collaboration::teacher_url(&course, &activity)))
}

async fn feedback_of(
    user: &User,
    course: &Course,
    activity: CollaborativeActivity,
) -> laravel::Result<CollaborativeActivity> {
    let activity = managed(user, course, activity).await?;
    laravel::abort_unless(activity.kind == "feedback", 404)?;
    Ok(activity)
}
