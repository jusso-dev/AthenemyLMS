use laravel::auth::Auth;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use serde::Deserialize;
use serde::Serialize;

use crate::actions::activities::completion::{Mode, Rule};
use crate::actions::activities::outline::{self as activities, Viewer};
use crate::actions::learning;
use crate::http::handlers::learning::outline::{self, OutlineLesson};
use crate::models::{Course, CoursePolicy, Enrollment, LessonProgress, LessonResource, User};
use crate::support::lesson_content::{self, VideoPlayback};

#[derive(Deserialize)]
pub struct LessonParams {
    pub lesson: i64,
}

#[derive(Serialize)]
struct LessonView {
    id: i64,
    title: String,
    html: String,
    video: Option<VideoPlayback>,
    duration_minutes: i32,
    preview: bool,
    completed: bool,
    available_from: Option<laravel::time::Timestamp>,
    locked: bool,
    manual_completion: bool,
}

#[derive(Serialize)]
struct ResourceView {
    id: i64,
    title: String,
    url: String,
    file_type: Option<String>,
    file_size: Option<i64>,
}

#[derive(Serialize)]
struct Neighbour {
    id: i64,
    title: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Access {
    Enrolled,
    Manager,
    Preview,
}

/// The lesson player. Enrolled learners and course managers see every lesson; anyone who can see
/// the course may open lessons marked as previews. Guests are sent to the course page to enrol.
pub async fn show(auth: Auth<User>, course: Course, Params(params): Params<LessonParams>) -> laravel::Result<Response> {
    let user = auth.user().await?;
    let lesson = outline::course_lesson(&course, params.lesson).await?;

    let access = match &user {
        Some(user) if Enrollment::has_access(user.id, course.id).await? => Access::Enrolled,
        Some(user) if user.can(CoursePolicy::manage, &course).await? => Access::Manager,
        _ if lesson.preview && course.is_viewable_by(user.as_ref()).await? => Access::Preview,
        None => return Ok(redirect!(crate::http::handlers::catalog::courses::show, &course).into_response()),
        Some(_) => laravel::abort!(404),
    };

    let completed = match (&user, access) {
        (Some(user), Access::Enrolled) => {
            let gate = activities::authorize(user, &course, "lesson", Some(lesson.id)).await?;
            learning::record_visit(user, &course, &lesson).await?;
            let rule = gate.module.as_ref().map(Rule::of).unwrap_or_default();
            if rule.mode == Mode::Automatic && rule.view && !lesson_is_locked(&lesson) {
                learning::complete_lesson(user, &course, &lesson).await?;
            }
            activities::visited(user, &course, &gate).await?;
            LessonProgress::completed_lesson_ids(user.id, course.id).await?
        }
        _ => Vec::new(),
    };

    let viewer = match (&user, access) {
        (Some(user), Access::Enrolled) => Viewer::Learner(user),
        (_, Access::Manager) => Viewer::Staff,
        _ => Viewer::Guest,
    };
    let sections = outline::for_viewer(&course, viewer).await?;
    let manual_completion = match viewer {
        Viewer::Learner(_) => outline::activities(&sections)
            .find(|activity| activity.kind == "lesson" && activity.ref_id == Some(lesson.id))
            .is_some_and(|activity| activity.manual),
        _ => true,
    };
    let ordered: Vec<&OutlineLesson> = outline::lessons(&sections).collect();
    let position = ordered.iter().position(|item| item.id == lesson.id);
    let neighbour = |index: Option<usize>| {
        index
            .and_then(|index| ordered.get(index))
            .filter(|item| access != Access::Preview || item.preview)
            .filter(|item| item.available)
            .map(|item| Neighbour {
                id: item.id,
                title: item.title.clone(),
            })
    };
    let previous = neighbour(position.and_then(|index| index.checked_sub(1)));
    let next = neighbour(position.map(|index| index + 1));

    let resources = LessonResource::query()
        .filter(LessonResource::lesson_id.eq(lesson.id))
        .order_by(LessonResource::id)
        .get()
        .await?
        .into_iter()
        .filter(|resource| is_safe_link(&resource.file_url))
        .map(|resource| ResourceView {
            id: resource.id,
            title: resource.title,
            url: resource.file_url,
            file_type: resource.file_type,
            file_size: resource.file_size,
        })
        .collect::<Vec<_>>();

    let locked = access == Access::Enrolled && lesson_is_locked(&lesson);
    let html = if locked {
        String::new()
    } else {
        crate::actions::collaboration::glossary::link_course_html(
            &course,
            lesson_content::render_markdown(lesson.content.as_deref().unwrap_or_default()),
        )
        .await?
    };
    let view = LessonView {
        html,
        video: if locked {
            None
        } else if lesson.video_asset_key.is_some() {
            Some(VideoPlayback::uploaded(route!(
                super::lesson_media::video,
                &course,
                lesson.id
            )?))
        } else {
            lesson_content::video_playback(lesson.video_url.as_deref())
        },
        completed: completed.contains(&lesson.id),
        id: lesson.id,
        title: lesson.title,
        duration_minutes: lesson.duration_minutes,
        preview: lesson.preview,
        available_from: lesson.available_from,
        locked,
        manual_completion,
    };
    let progress = learning::completion(user.as_ref().map_or(0, |user| user.id), course.id)
        .await?
        .percent();

    Ok(inertia::render(
        "learning/Lesson",
        props! {
            course => serde_json::json!({ "id": course.id, "title": course.title, "slug": course.slug }),
            lesson => view,
            sections,
            resources => if locked { Vec::new() } else { resources },
            previous,
            next,
            access,
            progress,
        },
    )
    .into_response())
}

fn lesson_is_locked(lesson: &crate::models::Lesson) -> bool {
    lesson
        .available_from
        .is_some_and(|from| from > laravel::now().timestamp())
}

fn is_safe_link(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://") || (url.starts_with('/') && !url.starts_with("//"))
}
