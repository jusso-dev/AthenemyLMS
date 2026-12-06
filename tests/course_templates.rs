use std::collections::HashSet;

use app::actions::authoring::templates;
use app::models::{
    Assessment, AssessmentQuestion, Course, CourseSection, CourseTemplate, Lesson, Organization,
    OrganizationMembership, OrganizationRole, User,
};
use app::seeders;
use app::support::lesson_content;
use laravel::model::create;
use laravel::testing::prelude::*;

const SECURITY_AWARENESS: &str = "Security Awareness";

async fn security_templates() -> laravel::Result<Vec<CourseTemplate>> {
    CourseTemplate::query()
        .filter(CourseTemplate::category.eq(SECURITY_AWARENESS))
        .order_by(CourseTemplate::id)
        .get()
        .await
}

#[laravel::test]
async fn every_library_template_has_substantive_lessons_and_a_valid_assessment(
    app: Application,
) -> laravel::Result<()> {
    app.seed(seeders::course_templates).await;
    let all = CourseTemplate::query().get().await?;
    let mut slugs = HashSet::new();

    for template in &all {
        assert!(slugs.insert(template.slug.clone()), "{}: duplicate slug", template.id);
        assert!(template.suggested_duration_minutes > 0, "{}: no duration", template.id);

        let lessons = templates::template_lessons(template);
        assert!(lessons.len() >= 4, "{}: {} lessons", template.id, lessons.len());
        for lesson in &lessons {
            assert!(lesson.minutes > 0, "{}: {} has no minutes", template.id, lesson.title);
            assert!(
                lesson.content.split_whitespace().count() >= 150,
                "{}: {} is a placeholder",
                template.id,
                lesson.title
            );
            assert!(
                lesson_content::render_markdown(&lesson.content).contains("<h2>"),
                "{}: {} has no rendered headings",
                template.id,
                lesson.title
            );
        }

        let questions = templates::template_questions(template);
        assert!(questions.len() >= 6, "{}: {} questions", template.id, questions.len());
        for question in &questions {
            assert!(question.options.len() >= 3, "{}: {:?}", template.id, question.prompt);
            assert!(
                question.correct_index < question.options.len(),
                "{}: answer out of range for {:?}",
                template.id,
                question.prompt
            );
        }
    }

    Ok(())
}

#[laravel::test]
async fn the_security_awareness_track_has_at_least_ten_tagged_modules(app: Application) -> laravel::Result<()> {
    app.seed(seeders::course_templates).await;
    let track = security_templates().await?;

    assert!(track.len() >= 10, "only {} modules", track.len());
    for template in &track {
        let tags: Vec<String> = serde_json::from_value(template.tags.clone())?;
        assert!(
            tags.iter().any(|tag| tag == "security"),
            "{}: missing security tag",
            template.id
        );
    }

    Ok(())
}

#[laravel::test]
async fn every_security_awareness_template_becomes_a_course(app: Application) -> laravel::Result<()> {
    app.seed(seeders::course_templates).await;
    let organization = Organization::factory().create().await?;
    let admin = User::factory().create().await?;
    create!(OrganizationMembership {
        organization_id: organization.id,
        user_id: admin.id,
        role: OrganizationRole::Admin
    })
    .await?;
    let organization_id = organization.id.to_string();

    for template in security_templates().await? {
        app.post(format!("/dashboard/library/{}/adoptions", template.id))
            .acting_as(&admin)
            .form([("organization_id", organization_id.as_str()), ("required", "1")])
            .await
            .assert_redirect();

        let course = Course::query()
            .filter(Course::organization_id.eq(organization.id))
            .filter(Course::source_template_id.eq(template.id.as_str()))
            .first()
            .await?
            .expect("adopted course");
        assert_eq!(course.source_template_version, Some(template.version));
        assert_eq!(course.template_category.as_deref(), Some(SECURITY_AWARENESS));

        let sections = CourseSection::query()
            .filter(CourseSection::course_id.eq(course.id))
            .pluck(CourseSection::id)
            .await?;
        let lessons = Lesson::query()
            .filter(Lesson::section_id.is_in(sections))
            .order_by(Lesson::position.asc())
            .get()
            .await?;
        let expected = templates::template_lessons(&template);
        assert_eq!(lessons.len(), expected.len(), "{}", template.id);
        assert_eq!(lessons[0].content.as_deref(), Some(expected[0].content.as_str()));

        let assessment = Assessment::first_where(Assessment::course_id.eq(course.id))
            .await?
            .expect("assessment");
        let questions = AssessmentQuestion::query()
            .filter(AssessmentQuestion::assessment_id.eq(assessment.id))
            .order_by(AssessmentQuestion::position.asc())
            .get()
            .await?;
        let expected = templates::template_questions(&template);
        assert_eq!(questions.len(), expected.len(), "{}", template.id);
        for (question, source) in questions.iter().zip(&expected) {
            assert_eq!(question.correct_answers, serde_json::json!([source.correct_index]));
            assert_eq!(question.explanation, source.explanation);
        }
    }

    Ok(())
}
