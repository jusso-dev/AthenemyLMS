use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::{ValidatesRequest, invalid};
use serde::Serialize;

use crate::actions::activities::availability::Restriction;
use crate::actions::activities::completion::Rule;
use crate::actions::activities::{self, outline as activity_outline};
use crate::actions::authoring::curriculum::{self as outline, Placement};
use crate::actions::authoring::readiness;
use crate::models::{Course, CourseAuthoringPolicy, CourseSection, Lesson, User};

#[derive(Serialize)]
struct SectionOutline {
    id: i64,
    title: String,
    summary: Option<String>,
    visible: bool,
    restrictions: Option<Restriction>,
    lessons: Vec<LessonOutline>,
    activities: Vec<ActivityOutline>,
}

#[derive(Serialize)]
struct LessonOutline {
    id: i64,
    title: String,
    slug: String,
    duration_minutes: i32,
    preview: bool,
    visible: bool,
    has_content: bool,
    has_video: bool,
    resources: u64,
    available_from: Option<laravel::time::Timestamp>,
}

#[derive(Serialize)]
struct ActivityOutline {
    id: i64,
    kind: String,
    kind_label: &'static str,
    icon: &'static str,
    ref_id: Option<i64>,
    title: String,
    detail: Option<String>,
    visible: bool,
    hidden_by_source: bool,
    indent: i32,
    completion: Option<String>,
    restricted: bool,
    available_from: Option<laravel::time::Timestamp>,
    teacher_url: Option<String>,
    settings_url: String,
    removable: bool,
    lesson: Option<LessonOutline>,
}

pub async fn show(Authenticated(user): Authenticated<User>, course: Course) -> laravel::Result<Page> {
    user.authorize(CourseAuthoringPolicy::manage, &course).await?;

    let modules = activity_outline::modules(course.id).await?;
    let summaries = activity_outline::summaries(course.id, &modules).await?;
    let mut sections: Vec<SectionOutline> = Vec::new();
    for section in CourseSection::query()
        .filter(CourseSection::course_id.eq(course.id))
        .order_by(CourseSection::position)
        .order_by(CourseSection::id)
        .with(CourseSection::lessons.query(|lessons| {
            lessons
                .with_count(Lesson::resources)
                .order_by(Lesson::position)
                .order_by(Lesson::id)
        }))
        .get()
        .await?
    {
        let lessons: Vec<LessonOutline> = section.lessons.iter().map(lesson_outline).collect();
        let mut items = Vec::new();
        for module in modules.iter().filter(|module| module.section_id == section.id) {
            let Some(kind) = activities::kind(&module.kind) else {
                continue;
            };
            let summary = summaries.get(&module.id).cloned().unwrap_or_default();
            let lesson = (module.kind == "lesson")
                .then(|| section.lessons.iter().find(|lesson| Some(lesson.id) == module.ref_id))
                .flatten()
                .map(lesson_outline);
            items.push(ActivityOutline {
                id: module.id,
                kind: module.kind.clone(),
                kind_label: kind.label,
                icon: kind.icon,
                ref_id: module.ref_id,
                title: summary.title,
                detail: summary.detail,
                visible: module.visible,
                hidden_by_source: summary.hidden,
                indent: module.indent,
                completion: Rule::of(module).describe(),
                restricted: Restriction::parse(module.restrictions.as_ref()).is_some()
                    || module.available_from.is_some()
                    || module.available_until.is_some(),
                available_from: module.available_from,
                teacher_url: kind.teacher_url(&course, module.ref_id),
                settings_url: route!(
                    crate::http::handlers::course_structure::activity_settings::edit,
                    &course,
                    module.id
                )?,
                removable: matches!(kind.creation, activities::Creation::Inline) && kind.key != "lesson",
                lesson,
            });
        }

        sections.push(SectionOutline {
            id: section.id,
            lessons,
            activities: items,
            restrictions: Restriction::parse(section.restrictions.as_ref()),
            title: section.title,
            summary: section.summary,
            visible: section.visible,
        });
    }
    let readiness = readiness::evaluate(&course).await?;
    let chooser = activities::chooser(&course);
    let restriction_options =
        crate::http::handlers::course_structure::activity_settings::restriction_options(&course, None).await?;

    Ok(inertia::render(
        "authoring/Curriculum/Show",
        props! {
            course,
            sections,
            readiness,
            chooser,
            modules => restriction_options.modules,
            groups => restriction_options.groups,
            groupings => restriction_options.groupings,
        },
    ))
}

fn lesson_outline(lesson: &Lesson) -> LessonOutline {
    LessonOutline {
        id: lesson.id,
        title: lesson.title.clone(),
        slug: lesson.slug.clone(),
        duration_minutes: lesson.duration_minutes,
        preview: lesson.preview,
        visible: lesson.visible,
        has_content: lesson
            .content
            .as_deref()
            .is_some_and(|content| !content.trim().is_empty()),
        has_video: lesson.video_url.is_some() || lesson.video_asset_key.is_some(),
        resources: lesson.resources.count(),
        available_from: lesson.available_from,
    }
}

#[laravel::input]
pub struct SectionOrder {
    pub id: i64,
    #[serde(default)]
    pub lessons: Vec<i64>,
    /// Module ids in order. When any section sends this, the whole outline is ordered by modules.
    pub activities: Option<Vec<i64>>,
}

#[laravel::input]
pub struct ReorderCurriculum {
    #[validate(bail, required, max_items(200))]
    pub sections: Vec<SectionOrder>,
}

impl ValidatesRequest for ReorderCurriculum {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        let Some(user) = request.user::<User>().await? else {
            return Ok(false);
        };
        let course: Course = request.model("course").await?;
        user.authorize(CourseAuthoringPolicy::manage, &course).await?;

        Ok(true)
    }
}

/// Saves a whole outline order: sections, then every activity (or, from older clients, every
/// lesson) in each section, moving items between sections.
pub async fn update(course: Course, Valid(input): Valid<ReorderCurriculum>) -> laravel::Result<Redirect> {
    if input.sections.iter().any(|section| section.activities.is_some()) {
        save_activity_order(&course, input.sections).await?;
    } else {
        let placements = input
            .sections
            .into_iter()
            .map(|section| Placement {
                section_id: section.id,
                lesson_ids: section.lessons,
            })
            .collect();
        outline::apply_order(&course, placements).await?;
        activity_outline::reconcile(course.id).await?;
        mirror_lesson_order(&course).await?;
    }
    inertia::flash("toast", "Outline order saved.")?;

    Ok(redirect!(show, &course))
}

async fn save_activity_order(course: &Course, sections: Vec<SectionOrder>) -> laravel::Result<()> {
    let known_sections = CourseSection::query()
        .filter(CourseSection::course_id.eq(course.id))
        .pluck(CourseSection::id)
        .await?;
    let modules = activity_outline::modules(course.id).await?;
    let known_modules: Vec<i64> = modules.iter().map(|module| module.id).collect();

    let submitted_sections: Vec<i64> = sections.iter().map(|section| section.id).collect();
    let submitted_modules: Vec<i64> = sections
        .iter()
        .flat_map(|section| section.activities.clone().unwrap_or_default())
        .collect();
    if !outline::same_members(&known_sections, &submitted_sections)
        || !outline::same_members(&known_modules, &submitted_modules)
    {
        invalid!(sections => "The outline changed since you loaded it. Refresh and try again.");
    }

    for (position, section) in sections.iter().enumerate() {
        let position = position as i32;
        let section_id = section.id;
        laravel::model::update!(CourseSection::query().filter(CourseSection::id.eq(section_id)) { position }).await?;
    }
    let placements = sections
        .into_iter()
        .map(|section| (section.id, section.activities.unwrap_or_default()))
        .collect();

    activity_outline::apply_order(course, placements).await
}

/// After a lesson-only reorder, line each section's lesson modules up with the new lesson order
/// while leaving other activities where they were.
async fn mirror_lesson_order(course: &Course) -> laravel::Result<()> {
    let course_id = course.id;
    laravel::db::query!(
        "WITH ordered AS (
             SELECT m.id, ROW_NUMBER() OVER (PARTITION BY m.section_id ORDER BY
                 CASE WHEN m.kind = 'lesson' THEN l.position ELSE m.position END, m.kind <> 'lesson', m.id) - 1 AS position
             FROM course_modules m LEFT JOIN lessons l ON m.kind = 'lesson' AND l.id = m.ref_id
             WHERE m.course_id = {course_id}
         )
         UPDATE course_modules m SET position = ordered.position::int FROM ordered WHERE ordered.id = m.id"
    )
    .update()
    .await?;

    Ok(())
}
