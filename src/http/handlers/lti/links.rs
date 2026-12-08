use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use super::tools::{available_for, ensure_available};
use crate::actions::lti::{self, NewLink};
use crate::models::{Course, CoursePolicy, CourseSection, LtiLineItem, LtiLink, LtiTool, User};

#[laravel::input]
#[validate(authenticated)]
pub struct LinkForm {
    #[validate(required, exists(LtiTool::id))]
    lti_tool_id: i64,
    #[validate(required, max_length(255))]
    title: String,
    #[validate(max_length(2000))]
    description: Option<String>,
    #[validate(url, max_length(2048))]
    url: Option<String>,
    section_id: Option<i64>,
    #[validate(min_value(1), max_value(10000))]
    score_maximum: Option<i64>,
}

/// The course's external tool activities, for teachers.
pub async fn index(Authenticated(user): Authenticated<User>, course: Course) -> laravel::Result<Page> {
    laravel::abort_unless(user.can(CoursePolicy::manage, &course).await?, 404)?;

    let links = LtiLink::query()
        .filter(LtiLink::course_id.eq(course.id))
        .with(LtiLink::lti_tool)
        .order_by(LtiLink::section_id)
        .order_by(LtiLink::position)
        .get()
        .await?;
    let graded: Vec<i64> = LtiLineItem::query()
        .filter(LtiLineItem::course_id.eq(course.id))
        .pluck(LtiLineItem::lti_link_id)
        .await?
        .into_iter()
        .flatten()
        .collect();
    let tools = available_for(&course).await?;
    let sections = CourseSection::query()
        .filter(CourseSection::course_id.eq(course.id))
        .order_by(CourseSection::position)
        .get()
        .await?;

    Ok(inertia::render(
        "lti/CourseLinks",
        props! {
            course => json!({ "id": course.id, "title": course.title, "slug": course.slug }),
            links => links.iter().map(|link| json!({
                "id": link.id,
                "title": link.title,
                "description": link.description,
                "section_id": link.section_id,
                "position": link.position,
                "tool": link.lti_tool.name,
                "graded": graded.contains(&link.id),
            })).collect::<Vec<_>>(),
            tools => tools.iter().map(|tool| json!({ "id": tool.id, "name": tool.name, "deep_linking": tool.offers("deep_linking") })).collect::<Vec<_>>(),
            sections => sections.iter().map(|section| json!({ "id": section.id, "title": section.title })).collect::<Vec<_>>(),
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Valid(form): Valid<LinkForm>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(user.can(CoursePolicy::manage, &course).await?, 404)?;
    let tool = LtiTool::find_or_fail(form.lti_tool_id).await?;
    ensure_available(&tool, &course)?;
    if let Some(section_id) = form.section_id {
        laravel::abort_unless(
            CourseSection::query()
                .filter(CourseSection::id.eq(section_id) & CourseSection::course_id.eq(course.id))
                .exists()
                .await?,
            422,
        )?;
    }

    let link = lti::create_link(
        &tool,
        &course,
        &user,
        NewLink {
            title: form.title.trim(),
            description: form.description.as_deref(),
            url: form.url.as_deref(),
            custom: None,
            section_id: form.section_id,
        },
    )
    .await?;
    if let Some(maximum) = form.score_maximum {
        lti::line_item(&tool, &course, Some(&link), &link.title, maximum as f64, None, None).await?;
    }

    Ok(Redirect::to(format!("/dashboard/courses/{}/lti", course.slug)).with("status", "External activity added."))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    course: Course,
    lti_link: LtiLink,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(user.can(CoursePolicy::manage, &course).await?, 404)?;
    laravel::abort_unless(lti_link.course_id == course.id, 404)?;
    lti_link.delete().await?;

    Ok(Redirect::to(format!("/dashboard/courses/{}/lti", course.slug)).with("status", "External activity removed."))
}

/// Learners see the course's external activities so they can launch them.
pub async fn learner_index(Authenticated(user): Authenticated<User>, course: Course) -> laravel::Result<Page> {
    let manages = user.can(CoursePolicy::manage, &course).await?;
    laravel::abort_unless(
        manages || crate::models::Enrollment::has_access(user.id, course.id).await?,
        404,
    )?;

    let links = LtiLink::query()
        .filter(LtiLink::course_id.eq(course.id))
        .with(LtiLink::lti_tool)
        .order_by(LtiLink::section_id)
        .order_by(LtiLink::position)
        .get()
        .await?;

    Ok(inertia::render(
        "lti/LearnerLinks",
        props! {
            course => json!({ "id": course.id, "title": course.title, "slug": course.slug }),
            links => links.iter().map(|link| json!({
                "id": link.id,
                "title": link.title,
                "description": link.description,
                "tool": link.lti_tool.name,
            })).collect::<Vec<_>>(),
        },
    ))
}

/// One external activity as it appears in the outline: checks restrict access before offering the launch.
pub async fn learner_show(
    Authenticated(user): Authenticated<User>,
    course: Course,
    lti_link: LtiLink,
) -> laravel::Result<Page> {
    laravel::abort_unless(lti_link.course_id == course.id, 404)?;
    let manages = user.can(CoursePolicy::manage, &course).await?;
    laravel::abort_unless(
        manages || crate::models::Enrollment::has_access(user.id, course.id).await?,
        404,
    )?;
    crate::actions::activities::outline::authorize(&user, &course, "lti", Some(lti_link.id)).await?;
    let tool = crate::models::LtiTool::find_or_fail(lti_link.lti_tool_id).await?;

    Ok(inertia::render(
        "lti/LearnerLinks",
        props! {
            course => json!({ "id": course.id, "title": course.title, "slug": course.slug }),
            links => vec![json!({
                "id": lti_link.id,
                "title": lti_link.title,
                "description": lti_link.description,
                "tool": tool.name,
            })],
        },
    ))
}
