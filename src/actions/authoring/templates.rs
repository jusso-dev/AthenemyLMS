use laravel::db;
use laravel::model::create;
use laravel::validation::invalid;
use serde::Deserialize;
use serde_json::json;

use crate::actions::authoring::{self, lifecycle, targeting};
use crate::models::{
    Assessment, AssessmentQuestion, Course, CourseSection, CourseStatus, CourseTemplate, Lesson, QuestionType, User,
};

#[derive(Debug, Deserialize)]
pub struct TemplateLesson {
    pub title: String,
    pub minutes: i32,
    pub content: String,
}

#[derive(Debug, Deserialize)]
pub struct TemplateQuestion {
    pub prompt: String,
    pub options: Vec<String>,
    pub correct_index: usize,
    #[serde(default)]
    pub explanation: Option<String>,
}

pub struct Adoption {
    pub organization_id: Option<i64>,
    pub required: bool,
    pub auto_enroll_members: bool,
    pub auto_enroll_future_members: bool,
    pub target: targeting::Target,
    pub due_days: Option<i32>,
}

/// Creates an editable draft copy of a library template, with its lessons and knowledge check.
pub async fn adopt(template: &CourseTemplate, instructor: &User, adoption: Adoption) -> laravel::Result<Course> {
    if let Some(organization_id) = adoption.organization_id {
        let existing = Course::query()
            .filter(Course::organization_id.eq(organization_id))
            .filter(Course::source_template_id.eq(template.id.as_str()))
            .filter(Course::status.ne(CourseStatus::Archived))
            .exists()
            .await?;
        if existing {
            invalid!(organization_id => "This template is already in use by the organisation. Edit the existing course instead.");
        }
    }

    let lessons = template_lessons(template);
    let questions = template_questions(template);
    let slug = authoring::unique_course_slug(&template.slug).await?;
    let in_organization = adoption.organization_id.is_some();

    let course = db::transaction(async |_| {
        let course = create!(Course {
            instructor_id: instructor.id,
            organization_id: adoption.organization_id,
            title: &template.title,
            slug: &slug,
            subtitle: &template.summary,
            description: format!(
                "{}\n\nAdmin note: replace placeholders such as [Insert your reporting channel] before assigning this course. This starter content is training guidance, not legal advice.",
                template.summary
            ),
            certificates_enabled: template.certificates_enabled,
            duration_minutes: template.suggested_duration_minutes,
            source_template_id: &template.id,
            source_template_version: template.version,
            template_category: &template.category,
            required_for_members: adoption.required && in_organization,
            auto_enroll_members: adoption.auto_enroll_members && in_organization,
            auto_enroll_future_members: adoption.auto_enroll_future_members && in_organization,
            required_due_days: adoption.due_days.filter(|_| in_organization),
            target_roles: adoption.target.roles_json(),
            target_cohort_ids: adoption.target.cohorts_json(),
        })
        .await?;

        copy_content(&course, template, &lessons, &questions, adoption.required).await?;

        Ok(course)
    })
    .await?;

    if course.auto_enroll_members || course.required_for_members {
        targeting::enroll_members(&course).await?;
    }

    lifecycle::record(
        &course,
        instructor,
        "created_from_template",
        None,
        Some(CourseStatus::Draft),
        json!({ "template_id": template.id, "template_version": template.version }),
    )
    .await?;

    Ok(course)
}

/// Copies the template's lessons (as one section) and its knowledge check into the course.
pub async fn copy_content(
    course: &Course,
    template: &CourseTemplate,
    lessons: &[TemplateLesson],
    questions: &[TemplateQuestion],
    required: bool,
) -> laravel::Result<()> {
    let section = create!(CourseSection {
        course_id: course.id,
        title: &template.title
    })
    .await?;

    for (position, lesson) in lessons.iter().enumerate() {
        create!(Lesson {
            section_id: section.id,
            title: &lesson.title,
            slug: authoring::slugify(&lesson.title, &format!("lesson-{}", position + 1)),
            content: &lesson.content,
            duration_minutes: lesson.minutes,
            preview: position == 0,
            position: position as i32,
        })
        .await?;
    }

    if !questions.is_empty() {
        create_knowledge_check(course, template, questions, required).await?;
    }

    Ok(())
}

pub fn template_lessons(template: &CourseTemplate) -> Vec<TemplateLesson> {
    serde_json::from_value(template.lessons.clone()).unwrap_or_default()
}

pub fn template_questions(template: &CourseTemplate) -> Vec<TemplateQuestion> {
    template
        .assessment
        .clone()
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default()
}

async fn create_knowledge_check(
    course: &Course,
    template: &CourseTemplate,
    questions: &[TemplateQuestion],
    required: bool,
) -> laravel::Result<()> {
    let assessment = create!(Assessment {
        course_id: course.id,
        title: format!("{} knowledge check", template.title),
        description: "A short, editable check for understanding.",
        passing_score: 70,
        required_for_completion: required,
    })
    .await?;

    for (position, question) in questions.iter().enumerate() {
        create!(AssessmentQuestion {
            assessment_id: assessment.id,
            kind: QuestionType::MultipleChoice,
            prompt: &question.prompt,
            options: json!(question.options),
            correct_answers: json!([question.correct_index]),
            explanation: question.explanation.as_deref(),
            points: 1,
            position: position as i32,
        })
        .await?;
    }

    Ok(())
}
