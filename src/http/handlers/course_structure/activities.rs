use laravel::inertia;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::{ValidatesRequest, invalid};

use super::{activity_settings, authorize, authorize_request, module_in};
use crate::actions::activities::{self, Creation, outline};
use crate::actions::authoring::{self, curriculum::next_lesson_position};
use crate::http::handlers::authoring::{curriculum, lessons};
use crate::models::{Course, CourseModule, Lesson, PageActivity, UrlActivity, User};

#[laravel::input]
pub struct NewActivity {
    #[validate(required)]
    pub section_id: i64,
    #[validate(required, max_length(64))]
    pub kind: String,
    #[validate(required, min_length(2), max_length(255))]
    pub title: String,
    #[validate(url, max_length(2048))]
    pub url: Option<String>,
    #[validate(max_length(100000))]
    pub body: Option<String>,
}

impl ValidatesRequest for NewActivity {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        authorize_request(request).await
    }
}

/// Adds an activity from the chooser. Kinds with their own authoring screen are created there.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Valid(input): Valid<NewActivity>,
) -> laravel::Result<Redirect> {
    let Some(kind) = activities::kind(&input.kind) else {
        invalid!(kind => "Choose an activity type from the list.");
    };
    if !matches!(kind.creation, Creation::Inline) {
        invalid!(kind => "Create this activity from its own screen.");
    }
    let section = match authoring::section_of(&course, input.section_id).await {
        Ok(section) => section,
        Err(_) => invalid!(section_id => "Choose a section from this course."),
    };
    let title = input.title.trim().to_owned();

    match kind.key {
        "lesson" => {
            let slug = authoring::unique_lesson_slug(section.id, &title, None).await?;
            let position = next_lesson_position(section.id).await?;
            let lesson = create!(Lesson {
                section_id: section.id,
                title: &title,
                slug,
                position,
            })
            .await?;
            outline::reconcile(course.id).await?;
            if let Some(module) = module_for(&course, "lesson", lesson.id).await? {
                outline::module_created(&user, &course, &module).await?;
            }
            inertia::flash("toast", "Lesson added. Write its content below.")?;
            Ok(redirect!(lessons::edit, &course, &lesson))
        }
        "page" => {
            let page = create!(PageActivity {
                course_id: course.id,
                title: &title,
                body: input.body.unwrap_or_default(),
            })
            .await?;
            let module = outline::add(&user, &course, &section, "page", Some(page.id), None).await?;
            inertia::flash("toast", "Page added. Write its content below.")?;
            Ok(redirect!(activity_settings::edit, &course, &module))
        }
        "url" => {
            let Some(url) = input
                .url
                .filter(|url| url.starts_with("https://") || url.starts_with("http://"))
            else {
                invalid!(url => "Enter a web address starting with https://.");
            };
            let link = create!(UrlActivity {
                course_id: course.id,
                title: &title,
                url,
            })
            .await?;
            outline::add(&user, &course, &section, "url", Some(link.id), None).await?;
            inertia::flash("toast", "Link added.")?;
            Ok(redirect!(curriculum::show, &course))
        }
        key => {
            outline::add(&user, &course, &section, key, None, Some(title)).await?;
            inertia::flash("toast", format!("{} added.", kind.label))?;
            Ok(redirect!(curriculum::show, &course))
        }
    }
}

/// Removes an activity the outline owns (pages, links, forums). Lessons, assessments, packages and
/// live sessions are deleted from their own screens so their content isn't lost by accident.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    course: Course,
    course_module: CourseModule,
) -> laravel::Result<Redirect> {
    authorize(&user, &course).await?;
    module_in(&course_module, &course)?;
    let owned = activities::kind(&course_module.kind)
        .is_none_or(|kind| matches!(kind.creation, Creation::Inline) && kind.key != "lesson");
    laravel::abort_unless(owned, 422)?;

    outline::remove(course_module).await?;
    inertia::flash("toast", "Activity removed.")?;

    Ok(redirect!(curriculum::show, &course))
}

async fn module_for(course: &Course, kind: &str, ref_id: i64) -> laravel::Result<Option<CourseModule>> {
    CourseModule::query()
        .filter(CourseModule::course_id.eq(course.id) & CourseModule::kind.eq(kind) & CourseModule::ref_id.eq(ref_id))
        .first()
        .await
}
