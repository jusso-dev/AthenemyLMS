use laravel::db::seeder;
use laravel::model::create;
use laravel::time::{Dates, ToSpan};

use crate::actions::{scorm, social};
use crate::models::{Cohort, CohortMembership, Course, CourseSection, Enrollment, Lesson, LiveSession, User};

/// A demo course exercising the analytics, SCORM, and social slices.
#[seeder]
pub async fn community() -> laravel::Result<()> {
    let teacher = User::query()
        .filter(User::email.eq("instructor@athenemy.test"))
        .first()
        .await?;
    let learner = User::query()
        .filter(User::email.eq("student@athenemy.test"))
        .first()
        .await?;
    let (Some(teacher), Some(learner)) = (teacher, learner) else {
        return Ok(());
    };

    let course = Course::factory()
        .published()
        .state(|course, _| {
            course
                .title("Interactive Learning Lab")
                .slug("interactive-learning-lab")
        })
        .for_(Course::instructor, &teacher)
        .create()
        .await?;
    let section = create!(CourseSection {
        course_id: course.id,
        title: "Getting started"
    })
    .await?;
    let lesson = create!(Lesson {
        section_id: section.id,
        title: "Sample SCORM activity",
        slug: "sample-scorm-activity",
    })
    .await?;
    create!(Enrollment {
        user_id: learner.id,
        course_id: course.id,
        last_accessed_at: laravel::now()
    })
    .await?;

    let sample = tokio::fs::read(
        laravel::config()
            .app
            .base_path
            .join("database/fixtures/scorm/sample.zip"),
    )
    .await?;
    if let Err(message) = scorm::import(&course, &teacher, None, Some(lesson.id), sample).await? {
        tracing::warn!(%message, "sample SCORM package was not imported");
    }

    let mut thread = social::start_thread(
        &course,
        &learner,
        "How do I resume the SCORM activity?",
        "I closed the tab halfway through. Will my **progress** be kept?",
        Some(lesson.id),
        None,
    )
    .await?;
    social::reply(
        &mut thread,
        &teacher,
        "Yes — relaunching restores your bookmark and score.",
        None,
    )
    .await?;

    let cohort = create!(Cohort {
        course_id: course.id,
        name: "Summer cohort",
        capacity: 20,
        status: "active",
        starts_at: laravel::now(),
        ends_at: laravel::now().plus(8.weeks()),
    })
    .await?;
    create!(CohortMembership {
        cohort_id: cohort.id,
        user_id: learner.id
    })
    .await?;
    create!(LiveSession {
        course_id: course.id,
        instructor_id: teacher.id,
        title: "Kick-off call",
        provider_url: "https://meet.jit.si/athenemy-kickoff",
        starts_at: laravel::now().plus(2.days()),
        duration_minutes: 45,
    })
    .await?;

    Ok(())
}
