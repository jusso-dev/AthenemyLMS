use laravel::db;
use laravel::model::{create, update};
use serde::Serialize;
use serde_json::json;

use crate::actions::authoring::templates::{self, TemplateLesson};
use crate::actions::authoring::{self, lifecycle};
use crate::models::{Course, CourseSection, CourseTemplate, Lesson, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LessonState {
    /// Same content as the template; nothing to do.
    Current,
    /// Untouched since it was copied, but the template has moved on.
    Outdated,
    /// Changed locally; only overwritten when the admin explicitly ticks it.
    Edited,
    /// In the template but not (or no longer) in the course.
    Missing,
}

#[derive(Debug, Serialize)]
pub struct LessonDiff {
    pub index: usize,
    pub title: String,
    pub state: LessonState,
    pub lesson_id: Option<i64>,
    pub current_content: Option<String>,
    pub template_content: String,
    /// Pre-ticked in the preview: outdated and missing lessons.
    pub selected: bool,
}

#[derive(Debug, Serialize)]
pub struct Preview {
    pub template_id: String,
    pub template_title: String,
    pub course_version: Option<i32>,
    pub template_version: i32,
    pub lessons: Vec<LessonDiff>,
}

/// Compares each template lesson with the course lesson of the same title.
pub async fn preview(course: &Course, template: &CourseTemplate) -> laravel::Result<Preview> {
    let existing = course_lessons(course).await?;
    let lessons = templates::template_lessons(template)
        .into_iter()
        .enumerate()
        .map(|(index, lesson)| diff(index, lesson, &existing))
        .collect();

    Ok(Preview {
        template_id: template.id.clone(),
        template_title: template.title.clone(),
        course_version: course.source_template_version,
        template_version: template.version,
        lessons,
    })
}

/// Re-copies the chosen template lessons into the course in place, so lesson ids, learner
/// progress, and enrolments survive. Missing lessons are added to the course's first section.
pub async fn apply(
    course: &mut Course,
    template: &CourseTemplate,
    actor: &User,
    chosen: &[usize],
) -> laravel::Result<usize> {
    let before = preview(course, template).await?;
    let template_lessons = templates::template_lessons(template);

    let applied = db::transaction(async |_| {
        let mut applied = 0;
        for diff in before.lessons.iter().filter(|diff| chosen.contains(&diff.index)) {
            let source = &template_lessons[diff.index];
            match diff.lesson_id {
                Some(lesson_id) if diff.state != LessonState::Current => {
                    let mut lesson = Lesson::find_or_fail(lesson_id).await?;
                    update!(lesson {
                        content: source.content.as_str(),
                        duration_minutes: source.minutes,
                    })
                    .await?;
                    applied += 1;
                }
                None => {
                    add_lesson(course, template, source, diff.index).await?;
                    applied += 1;
                }
                _ => {}
            }
        }

        update!(course {
            source_template_version: template.version
        })
        .await?;

        Ok(applied)
    })
    .await?;

    lifecycle::record(
        course,
        actor,
        "reset_from_template",
        None,
        None,
        json!({
            "template_id": template.id,
            "from_version": before.course_version,
            "to_version": template.version,
            "lessons": chosen,
        }),
    )
    .await?;

    Ok(applied)
}

fn diff(index: usize, lesson: TemplateLesson, existing: &[Lesson]) -> LessonDiff {
    let matched = existing
        .iter()
        .find(|candidate| candidate.title.trim().eq_ignore_ascii_case(lesson.title.trim()));
    let state = match matched {
        None => LessonState::Missing,
        Some(found) if found.content.as_deref().unwrap_or_default().trim() == lesson.content.trim() => {
            LessonState::Current
        }
        Some(found) if found.updated_at > found.created_at => LessonState::Edited,
        Some(_) => LessonState::Outdated,
    };

    LessonDiff {
        index,
        title: lesson.title,
        state,
        lesson_id: matched.map(|found| found.id),
        current_content: matched.and_then(|found| found.content.clone()),
        template_content: lesson.content,
        selected: matches!(state, LessonState::Outdated | LessonState::Missing),
    }
}

async fn course_lessons(course: &Course) -> laravel::Result<Vec<Lesson>> {
    Lesson::query()
        .filter(
            Lesson::section_id.is_in(
                CourseSection::query()
                    .filter(CourseSection::course_id.eq(course.id))
                    .select_column(CourseSection::id),
            ),
        )
        .get()
        .await
}

async fn add_lesson(
    course: &Course,
    template: &CourseTemplate,
    source: &TemplateLesson,
    index: usize,
) -> laravel::Result<()> {
    let section = match CourseSection::query()
        .filter(CourseSection::course_id.eq(course.id))
        .order_by(CourseSection::position.asc())
        .order_by(CourseSection::id.asc())
        .first()
        .await?
    {
        Some(section) => section,
        None => {
            create!(CourseSection {
                course_id: course.id,
                title: &template.title
            })
            .await?
        }
    };
    let section_id = section.id;
    let position = db::query!("SELECT COALESCE(MAX(position) + 1, 0) FROM lessons WHERE section_id = {section_id}")
        .scalar::<i32>()
        .await?
        .unwrap_or(0);

    create!(Lesson {
        section_id,
        title: &source.title,
        slug: authoring::slugify(&source.title, &format!("lesson-{}", index + 1)),
        content: &source.content,
        duration_minutes: source.minutes,
        position,
    })
    .await?;

    Ok(())
}
