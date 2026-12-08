use laravel::db;
use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde_json::{Value, json};

use super::toast;
use crate::actions::activities::{self as registry, outline};
use crate::actions::collaboration::{
    self, NewActivity, choice, database, feedback, glossary, h5p, teacher_url, wiki, workshop,
};
use crate::models::{
    ChoiceOption, CollaborativeActivity, Course, CourseModule, CoursePolicy, CourseSection, DatabaseField,
    FeedbackQuestion, GlossaryCategory, User, WorkshopCriterion,
};

#[laravel::query]
pub struct CreateQuery {
    pub kind: Option<String>,
    pub section: Option<i64>,
}

/// Choose a collaborative activity type and section, then name it.
pub async fn create(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Query(query): Query<CreateQuery>,
) -> laravel::Result<Page> {
    authorize(&user, &course).await?;
    let kinds: Vec<Value> = collaboration::KINDS
        .iter()
        .filter_map(|key| registry::kind(key))
        .map(
            |kind| json!({ "kind": kind.key, "label": kind.label, "description": kind.description, "icon": kind.icon }),
        )
        .collect();

    Ok(inertia::render(
        "collaboration/Create",
        props! {
            course => collaboration::course_ref(&course),
            kinds,
            sections => sections(&course).await?,
            selected_kind => query.kind.filter(|kind| collaboration::KINDS.contains(&kind.as_str())),
            selected_section => query.section,
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewCollaborative {
    #[validate(
        required,
        one_of("workshop", "glossary", "wiki", "choice", "feedback", "database", "h5p")
    )]
    pub kind: String,
    #[validate(required, min_length(2), max_length(255))]
    pub title: String,
    #[validate(required)]
    pub section_id: i64,
    #[validate(max_length(20000))]
    pub intro: Option<String>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Valid(input): Valid<NewCollaborative>,
) -> laravel::Result<Redirect> {
    authorize(&user, &course).await?;
    let Some(section) = CourseSection::query()
        .filter(CourseSection::id.eq(input.section_id) & CourseSection::course_id.eq(course.id))
        .first()
        .await?
    else {
        invalid!(section_id => "Choose a section from this course.");
    };
    let settings = match input.kind.as_str() {
        "workshop" => CollaborativeActivity::with_settings(&workshop::Settings::default()),
        "glossary" => CollaborativeActivity::with_settings(&glossary::Settings::default()),
        "wiki" => CollaborativeActivity::with_settings(&wiki::Settings::default()),
        "choice" => CollaborativeActivity::with_settings(&choice::Settings::default()),
        "feedback" => CollaborativeActivity::with_settings(&feedback::Settings::default()),
        "database" => CollaborativeActivity::with_settings(&database::Settings::default()),
        _ => CollaborativeActivity::with_settings(&h5p::Settings::default()),
    };

    let activity = collaboration::create(
        &user,
        &course,
        NewActivity {
            kind: &input.kind,
            title: &input.title,
            intro: input.intro.filter(|intro| !intro.trim().is_empty()),
            section: &section,
            settings,
        },
    )
    .await?;
    toast("Activity added. Finish setting it up below.")?;

    Ok(Redirect::to(teacher_url(&course, &activity)))
}

/// The setup screen: common settings plus the kind's own (criteria, entries, options, questions…).
pub async fn show(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
) -> laravel::Result<Page> {
    let activity = managed(&user, &course, collaborative_activity).await?;
    let module = CourseModule::query()
        .filter(
            CourseModule::course_id.eq(course.id)
                & CourseModule::kind.eq(activity.kind.as_str())
                & CourseModule::ref_id.eq(activity.id),
        )
        .first()
        .await?;
    let details = details(&course, &activity).await?;

    Ok(inertia::render(
        "collaboration/Setup",
        props! {
            course => collaboration::course_ref(&course),
            activity => json!({
                "id": activity.id,
                "kind": activity.kind,
                "kind_label": registry::kind(&activity.kind).map(|kind| kind.label),
                "title": activity.title,
                "intro": activity.intro,
                "opens_at": activity.opens_at,
                "closes_at": activity.closes_at,
                "settings": activity.settings,
                "learner_url": collaboration::learner_url(&course, &activity),
                "module_id": module.as_ref().map(|module| module.id),
                "settings_url": module.as_ref().map(|module| format!("/dashboard/courses/{}/activities/{}/edit", course.slug, module.id)),
            }),
            details,
        },
    ))
}

async fn details(course: &Course, activity: &CollaborativeActivity) -> laravel::Result<Value> {
    Ok(match activity.kind.as_str() {
        "workshop" => {
            let criteria = WorkshopCriterion::query()
                .filter(WorkshopCriterion::activity_id.eq(activity.id))
                .order_by(WorkshopCriterion::position)
                .order_by(WorkshopCriterion::id)
                .get()
                .await?;
            super::workshop_setup::overview(course, activity, criteria).await?
        }
        "glossary" => {
            let categories = GlossaryCategory::query()
                .filter(GlossaryCategory::activity_id.eq(activity.id))
                .order_by(GlossaryCategory::name)
                .get()
                .await?;
            let activity_id = activity.id;
            let pending =
                db::query!("SELECT COUNT(*) FROM glossary_entries WHERE activity_id = {activity_id} AND NOT approved")
                    .scalar::<i64>()
                    .await?
                    .unwrap_or(0);
            json!({ "categories": categories, "pending": pending, "entries": glossary::entry_count(activity.id).await? })
        }
        "choice" => {
            let options = ChoiceOption::query()
                .filter(ChoiceOption::activity_id.eq(activity.id))
                .order_by(ChoiceOption::position)
                .order_by(ChoiceOption::id)
                .get()
                .await?;
            json!({ "options": options })
        }
        "feedback" => {
            let questions = FeedbackQuestion::query()
                .filter(FeedbackQuestion::activity_id.eq(activity.id))
                .order_by(FeedbackQuestion::position)
                .order_by(FeedbackQuestion::id)
                .get()
                .await?;
            let activity_id = activity.id;
            let responses = db::query!("SELECT COUNT(*) FROM feedback_responses WHERE activity_id = {activity_id}")
                .scalar::<i64>()
                .await?
                .unwrap_or(0);
            json!({ "questions": questions, "kinds": feedback::KINDS, "responses": responses })
        }
        "database" => {
            let fields = DatabaseField::query()
                .filter(DatabaseField::activity_id.eq(activity.id))
                .order_by(DatabaseField::position)
                .order_by(DatabaseField::id)
                .get()
                .await?;
            json!({ "fields": fields, "kinds": database::FIELD_KINDS })
        }
        "h5p" => {
            let settings: h5p::Settings = activity.config();
            json!({ "ready": settings.storage_key.is_some(), "main_library": settings.main_library, "package_title": settings.package_title, "file_count": settings.file_count, "pass_mark": settings.pass_mark })
        }
        _ => json!({}),
    })
}

/// Common settings (title, intro, dates) plus the kind's own settings object.
#[laravel::input]
#[validate(authenticated)]
pub struct ActivityUpdate {
    #[validate(required, min_length(2), max_length(255))]
    pub title: String,
    #[validate(max_length(20000))]
    pub intro: Option<String>,
    pub opens_at: Option<Timestamp>,
    pub closes_at: Option<Timestamp>,
    #[validate(max_length(20000))]
    pub settings: Option<String>,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    Valid(input): Valid<ActivityUpdate>,
) -> laravel::Result<Redirect> {
    let mut activity = managed(&user, &course, collaborative_activity).await?;
    if let (Some(opens), Some(closes)) = (input.opens_at, input.closes_at)
        && closes <= opens
    {
        invalid!(closes_at => "Close the activity after it opens.");
    }
    let settings = match input.settings.as_deref().map(str::trim).filter(|raw| !raw.is_empty()) {
        Some(raw) => match clean_settings(&activity, raw) {
            Ok(settings) => settings,
            Err(message) => invalid!(settings => message),
        },
        None => activity.settings.clone(),
    };

    update!(activity {
        title: input.title.trim(),
        intro: input.intro.filter(|intro| !intro.trim().is_empty()),
        opens_at: input.opens_at,
        closes_at: input.closes_at,
        settings,
    })
    .await?;
    sync_grade_item_titles(&activity).await?;
    toast("Settings saved.")?;

    Ok(Redirect::to(teacher_url(&course, &activity)))
}

/// Parses the kind's settings through its typed struct, so unknown keys are dropped and values
/// are typed. Workshop phase and the H5P package can only change through their own actions.
fn clean_settings(activity: &CollaborativeActivity, raw: &str) -> Result<Value, String> {
    let bad = |_| "The settings couldn't be read. Reload and try again.".to_string();
    Ok(match activity.kind.as_str() {
        "workshop" => {
            let mut settings: workshop::Settings = serde_json::from_str(raw).map_err(bad)?;
            settings.phase = workshop::settings(activity).phase;
            if !matches!(settings.strategy.as_str(), "accumulative" | "rubric" | "comments") {
                return Err("Choose a grading strategy.".into());
            }
            settings.reviewers = settings.reviewers.clamp(0, 10);
            settings.strictness = settings.strictness.clamp(1, 5);
            CollaborativeActivity::with_settings(&settings)
        }
        "glossary" => {
            CollaborativeActivity::with_settings(&serde_json::from_str::<glossary::Settings>(raw).map_err(bad)?)
        }
        "wiki" => {
            let mut settings: wiki::Settings = serde_json::from_str(raw).map_err(bad)?;
            if !matches!(settings.mode.as_str(), "collaborative" | "individual") {
                return Err("Choose collaborative or individual.".into());
            }
            settings.first_page = wiki::normalise_title(&settings.first_page);
            if settings.first_page.is_empty() {
                settings.first_page = "Home".to_owned();
            }
            CollaborativeActivity::with_settings(&settings)
        }
        "choice" => {
            let settings: choice::Settings = serde_json::from_str(raw).map_err(bad)?;
            if !matches!(
                settings.show_results.as_str(),
                "never" | "after_answer" | "after_close" | "always"
            ) {
                return Err("Choose when to show results.".into());
            }
            CollaborativeActivity::with_settings(&settings)
        }
        "feedback" => {
            CollaborativeActivity::with_settings(&serde_json::from_str::<feedback::Settings>(raw).map_err(bad)?)
        }
        "database" => {
            let mut settings: database::Settings = serde_json::from_str(raw).map_err(bad)?;
            settings.max_entries = settings.max_entries.filter(|max| *max > 0);
            CollaborativeActivity::with_settings(&settings)
        }
        _ => {
            let incoming: h5p::Settings = serde_json::from_str(raw).map_err(bad)?;
            let mut settings: h5p::Settings = activity.config();
            settings.pass_mark = incoming.pass_mark.filter(|mark| (0.0..=100.0).contains(mark));
            CollaborativeActivity::with_settings(&settings)
        }
    })
}

async fn sync_grade_item_titles(activity: &CollaborativeActivity) -> laravel::Result<()> {
    let title = activity.title.clone();
    if let Some(id) = activity.assessment_id {
        let label = if activity.kind == "workshop" {
            format!("{title} (submission)")
        } else {
            title.clone()
        };
        db::query!("UPDATE assessments SET title = {label} WHERE id = {id}")
            .update()
            .await?;
    }
    if let Some(id) = activity.secondary_assessment_id {
        let label = format!("{title} (assessment)");
        db::query!("UPDATE assessments SET title = {label} WHERE id = {id}")
            .update()
            .await?;
    }
    Ok(())
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
) -> laravel::Result<Redirect> {
    let activity = managed(&user, &course, collaborative_activity).await?;
    if activity.kind == "h5p" {
        h5p::delete_files(&activity).await?;
    }
    let grade_items: Vec<i64> = activity
        .assessment_id
        .into_iter()
        .chain(activity.secondary_assessment_id)
        .collect();
    activity.delete().await?;
    if !grade_items.is_empty() {
        db::query!("DELETE FROM assessments WHERE id IN ({...grade_items})")
            .statement()
            .await?;
    }
    outline::reconcile(course.id).await?;
    toast("Activity deleted.")?;

    Ok(Redirect::to(format!("/dashboard/courses/{}/curriculum", course.slug)))
}

#[laravel::input]
#[validate(authenticated)]
pub struct PackageUpload {
    #[validate(required, extensions("h5p", "zip"), max_kilobytes(40960))]
    pub package: UploadedFile,
}

/// Uploads (or replaces) an H5P activity's package.
pub async fn package(
    Authenticated(user): Authenticated<User>,
    course: Course,
    collaborative_activity: CollaborativeActivity,
    Valid(input): Valid<PackageUpload>,
) -> laravel::Result<Redirect> {
    let mut activity = managed(&user, &course, collaborative_activity).await?;
    laravel::abort_unless(activity.kind == "h5p", 404)?;
    if let Err(message) = h5p::import(&mut activity, input.package.path()).await? {
        invalid!(package => message);
    }
    toast("H5P package uploaded.")?;
    Ok(Redirect::to(teacher_url(&course, &activity)))
}

pub(crate) async fn authorize(user: &User, course: &Course) -> laravel::Result<()> {
    laravel::abort_unless(user.can(CoursePolicy::manage, course).await?, 404)
}

pub(crate) async fn managed(
    user: &User,
    course: &Course,
    activity: CollaborativeActivity,
) -> laravel::Result<CollaborativeActivity> {
    authorize(user, course).await?;
    laravel::abort_unless(activity.course_id == course.id, 404)?;
    Ok(activity)
}

async fn sections(course: &Course) -> laravel::Result<Vec<Value>> {
    Ok(CourseSection::query()
        .filter(CourseSection::course_id.eq(course.id))
        .order_by(CourseSection::position)
        .order_by(CourseSection::id)
        .get()
        .await?
        .into_iter()
        .map(|section| json!({ "id": section.id, "title": section.title }))
        .collect())
}
