use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::{ValidatesRequest, invalid};
use serde::Serialize;

use super::{authorize, authorize_request, course_summary, module_in};
use crate::actions::activities::availability::Restriction;
use crate::actions::activities::completion::{Mode, Rule};
use crate::actions::activities::{self, Signal, outline};
use crate::actions::groups::Directory;
use crate::http::handlers::authoring::curriculum;
use crate::models::{Course, CourseModule, CourseSection, PageActivity, UrlActivity, User};

#[derive(Serialize)]
struct ModuleOption {
    id: i64,
    title: String,
    kind: String,
    section: String,
    graded: bool,
}

/// Settings for one activity: availability dates, completion rule, restrict access and group mode.
pub async fn edit(
    Authenticated(user): Authenticated<User>,
    course: Course,
    course_module: CourseModule,
) -> laravel::Result<Page> {
    authorize(&user, &course).await?;
    module_in(&course_module, &course)?;
    let kind = activities::kind(&course_module.kind).or_abort(404)?;

    let props = restriction_options(&course, Some(course_module.id)).await?;
    let title = outline::title_of(&course, &course_module).await?;
    let content = match kind.key {
        "page" => match course_module.ref_id {
            Some(id) => PageActivity::find(id)
                .await?
                .map(|page| serde_json::json!({ "intro": page.intro, "body": page.body })),
            None => None,
        },
        "url" => match course_module.ref_id {
            Some(id) => UrlActivity::find(id)
                .await?
                .map(|link| serde_json::json!({ "intro": link.intro, "url": link.url })),
            None => None,
        },
        _ => None,
    };

    Ok(inertia::render(
        "course_structure/ActivitySettings",
        props! {
            course => course_summary(&course),
            activity => serde_json::json!({
                "id": course_module.id,
                "kind": course_module.kind,
                "kind_label": kind.label,
                "icon": kind.icon,
                "title": title,
                "name": course_module.name,
                "visible": course_module.visible,
                "indent": course_module.indent,
                "available_from": course_module.available_from,
                "available_until": course_module.available_until,
                "completion": Rule::of(&course_module),
                "completion_expected_at": course_module.completion_expected_at,
                "restrictions": Restriction::parse(course_module.restrictions.as_ref()),
                "group_mode": course_module.group_mode,
                "signals": kind.signals,
                "teacher_url": kind.teacher_url(&course, course_module.ref_id),
                "learner_url": kind.learner_url(&course, course_module.ref_id),
                "content": content,
            }),
            modules => props.modules,
            groups => props.groups,
            groupings => props.groupings,
        },
    ))
}

#[laravel::input]
pub struct ActivitySettings {
    #[validate(max_length(255))]
    pub title: Option<String>,
    #[serde(default)]
    pub visible: bool,
    #[validate(min_value(0), max_value(5))]
    pub indent: Option<i32>,
    pub available_from: Option<Timestamp>,
    pub available_until: Option<Timestamp>,
    #[validate(required, one_of("none", "manual", "automatic"))]
    pub completion_mode: String,
    #[serde(default)]
    pub completion_view: bool,
    #[serde(default)]
    pub completion_native: bool,
    #[serde(default)]
    pub completion_grade: bool,
    #[serde(default)]
    pub completion_pass: bool,
    #[validate(min_value(1), max_value(100))]
    pub completion_posts: Option<i64>,
    #[serde(default)]
    pub completion_attendance: bool,
    #[validate(min_value(1), max_value(1000))]
    pub completion_entries: Option<i64>,
    pub completion_expected_at: Option<Timestamp>,
    #[validate(max_length(20000))]
    pub restrictions: Option<String>,
    #[validate(one_of("none", "separate", "visible"))]
    pub group_mode: Option<String>,
    #[validate(max_length(5000))]
    pub intro: Option<String>,
    #[validate(max_length(100000))]
    pub body: Option<String>,
    #[validate(url, max_length(2048))]
    pub url: Option<String>,
}

impl ValidatesRequest for ActivitySettings {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        authorize_request(request).await
    }
}

pub async fn update(
    course: Course,
    mut course_module: CourseModule,
    Valid(input): Valid<ActivitySettings>,
) -> laravel::Result<Redirect> {
    module_in(&course_module, &course)?;
    let kind = activities::kind(&course_module.kind).or_abort(404)?;

    if let (Some(from), Some(until)) = (input.available_from, input.available_until)
        && until <= from
    {
        invalid!(available_until => "Close the activity after it opens.");
    }

    let rule = Rule {
        mode: match input.completion_mode.as_str() {
            "none" => Mode::None,
            "automatic" => Mode::Automatic,
            _ => Mode::Manual,
        },
        view: input.completion_view,
        native: input.completion_native,
        grade: input.completion_grade,
        pass: input.completion_pass,
        posts: input.completion_posts.filter(|_| input.completion_mode == "automatic"),
        attendance: input.completion_attendance,
        entries: input
            .completion_entries
            .filter(|_| input.completion_mode == "automatic"),
    };
    if rule.mode == Mode::Automatic {
        if rule.signals().is_empty() {
            invalid!(completion_mode => "Choose at least one condition for automatic completion.");
        }
        if let Some(signal) = rule.signals().into_iter().find(|signal| !kind.supports(*signal)) {
            invalid!(completion_mode => format!("A {} can't complete on {}.", kind.label.to_lowercase(), signal_name(signal)));
        }
    }

    let restrictions = parse_restrictions(&course, Some(course_module.id), input.restrictions.as_deref()).await?;
    let completion = serde_json::to_value(&rule).map_err(laravel::Error::from)?;
    let name = match kind.key {
        "forum" => input
            .title
            .as_deref()
            .map(str::trim)
            .filter(|title| !title.is_empty())
            .map(str::to_owned),
        _ => course_module.name.clone(),
    };

    update!(course_module {
        name,
        visible: input.visible,
        indent: input.indent.unwrap_or(0),
        available_from: input.available_from,
        available_until: input.available_until,
        completion,
        completion_expected_at: input.completion_expected_at,
        restrictions,
        group_mode: input.group_mode.clone(),
    })
    .await?;

    update_content(&course_module, &input).await?;
    inertia::flash("toast", "Activity settings saved.")?;

    Ok(redirect!(curriculum::show, &course))
}

async fn update_content(module: &CourseModule, input: &ActivitySettings) -> laravel::Result<()> {
    let Some(ref_id) = module.ref_id else {
        return Ok(());
    };
    let title = input.title.as_deref().map(str::trim).filter(|title| title.len() >= 2);

    match module.kind.as_str() {
        "page" => {
            let Some(mut page) = PageActivity::find(ref_id).await? else {
                return Ok(());
            };
            let title = title.map_or_else(|| page.title.clone(), str::to_owned);
            let body = input.body.clone().unwrap_or_else(|| page.body.clone());
            update!(page {
                title,
                intro: input.intro.clone(),
                body,
            })
            .await?;
        }
        "url" => {
            let Some(mut link) = UrlActivity::find(ref_id).await? else {
                return Ok(());
            };
            let url = match &input.url {
                Some(url) if url.starts_with("https://") || url.starts_with("http://") => url.clone(),
                Some(_) => invalid!(url => "Enter a web address starting with https://."),
                None => link.url.clone(),
            };
            let title = title.map_or_else(|| link.title.clone(), str::to_owned);
            update!(link {
                title,
                intro: input.intro.clone(),
                url,
            })
            .await?;
        }
        _ => {}
    }

    Ok(())
}

/// Parses a restriction from the editor and checks it only refers to this course's activities,
/// groups and groupings. The browser's builder is a convenience; the server decides what is valid.
pub(crate) async fn parse_restrictions(
    course: &Course,
    own_module: Option<i64>,
    raw: Option<&str>,
) -> laravel::Result<Option<serde_json::Value>> {
    let Some(raw) = raw.map(str::trim).filter(|raw| !raw.is_empty() && *raw != "null") else {
        return Ok(None);
    };
    let Ok(rule) = serde_json::from_str::<Restriction>(raw) else {
        invalid!(restrictions => "The access rules couldn't be read. Rebuild them and try again.");
    };
    if rule.conditions.is_empty() {
        return Ok(None);
    }
    if rule.depth() > 4 {
        invalid!(restrictions => "Restriction sets can nest at most four levels deep.");
    }

    let modules = CourseModule::query()
        .filter(CourseModule::course_id.eq(course.id))
        .pluck(CourseModule::id)
        .await?;
    for id in rule.referenced_modules() {
        if !modules.contains(&id) {
            invalid!(restrictions => "Restrictions can only refer to activities in this course.");
        }
        if Some(id) == own_module {
            invalid!(restrictions => "An activity can't depend on itself.");
        }
    }

    let directory = Directory::load(course.id).await?;
    let (groups, groupings) = rule.referenced_groups();
    if groups
        .iter()
        .any(|id| !directory.groups.iter().any(|group| group.id == *id))
        || groupings
            .iter()
            .any(|id| !directory.groupings.iter().any(|grouping| grouping.id == *id))
    {
        invalid!(restrictions => "Restrictions can only refer to this course's groups and groupings.");
    }

    serde_json::to_value(&rule).map(Some).map_err(laravel::Error::from)
}

pub(crate) struct RestrictionOptions {
    pub modules: Vec<serde_json::Value>,
    pub groups: Vec<serde_json::Value>,
    pub groupings: Vec<serde_json::Value>,
}

/// The activities, groups and groupings a restriction may refer to.
pub(crate) async fn restriction_options(course: &Course, except: Option<i64>) -> laravel::Result<RestrictionOptions> {
    let modules = outline::modules(course.id).await?;
    let summaries = outline::summaries(course.id, &modules).await?;
    let sections = CourseSection::query()
        .filter(CourseSection::course_id.eq(course.id))
        .get()
        .await?;
    let directory = Directory::load(course.id).await?;

    Ok(RestrictionOptions {
        modules: modules
            .iter()
            .filter(|module| Some(module.id) != except)
            .map(|module| {
                let graded = activities::kind(&module.kind).is_some_and(|kind| kind.supports(Signal::Grade));
                serde_json::to_value(ModuleOption {
                    id: module.id,
                    title: summaries
                        .get(&module.id)
                        .map_or_else(|| module.kind.clone(), |summary| summary.title.clone()),
                    kind: module.kind.clone(),
                    section: sections
                        .iter()
                        .find(|section| section.id == module.section_id)
                        .map_or_else(String::new, |section| section.title.clone()),
                    graded,
                })
                .unwrap_or_default()
            })
            .collect(),
        groups: directory
            .groups
            .iter()
            .map(|group| serde_json::json!({ "id": group.id, "name": group.name }))
            .collect(),
        groupings: directory
            .groupings
            .iter()
            .map(|grouping| serde_json::json!({ "id": grouping.id, "name": grouping.name }))
            .collect(),
    })
}

fn signal_name(signal: Signal) -> &'static str {
    match signal {
        Signal::View => "views",
        Signal::Native => "its own completion",
        Signal::Grade => "a grade",
        Signal::Pass => "a pass",
        Signal::Posts => "discussion posts",
        Signal::Attendance => "attendance",
        Signal::Entries => "contributions",
    }
}
