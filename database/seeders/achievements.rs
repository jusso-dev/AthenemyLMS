use laravel::model::create;
use serde_json::json;

use crate::actions::competencies;
use crate::models::{BadgeClass, Competency, CompetencyFramework, Course, CourseCompetency, Organization};

/// A demo competency framework linked to the learning design course, and a badge for finishing it.
pub async fn achievements() -> laravel::Result<()> {
    let Some(organization) = Organization::query()
        .filter(Organization::slug.eq("academy"))
        .first()
        .await?
    else {
        return Ok(());
    };
    let Some(course) = Course::query()
        .filter(Course::slug.eq("learning-design-foundations"))
        .first()
        .await?
    else {
        return Ok(());
    };

    let scale = competencies::default_scale(organization.id).await?;
    let framework = create!(CompetencyFramework {
        organization_id: organization.id,
        scale_id: scale.id,
        name: "Learning design",
        id_number: "LD",
        description: "Skills for planning, building and evaluating courses.",
    })
    .await?;
    let parent = create!(Competency {
        framework_id: framework.id,
        short_name: "Design effective courses",
        id_number: "LD-1",
        complete_when_children_proficient: true,
    })
    .await?;
    for (position, (id_number, name)) in [
        ("LD-1.1", "Write learning outcomes"),
        ("LD-1.2", "Sequence and pace content"),
    ]
    .into_iter()
    .enumerate()
    {
        let competency = create!(Competency {
            framework_id: framework.id,
            parent_id: parent.id,
            short_name: name,
            id_number,
            position: position as i32 + 1,
        })
        .await?;
        create!(CourseCompetency {
            course_id: course.id,
            competency_id: competency.id,
        })
        .await?;
    }

    create!(BadgeClass {
        uuid: laravel::str::uuid().to_string(),
        organization_id: organization.id,
        course_id: course.id,
        name: "Learning Design Graduate",
        description: "Completed Foundations of Learning Design.",
        criteria_narrative: "Complete every lesson in Foundations of Learning Design.",
        criteria: json!([{ "type": "course_completion", "course_id": course.id }]),
    })
    .await?;

    Ok(())
}
