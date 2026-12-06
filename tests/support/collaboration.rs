//! Shared fixtures for the collaborative activity tests.
#![allow(dead_code)]

use app::actions::activities::outline;
use app::actions::collaboration::{self, NewActivity};
use app::models::{
    CollaborativeActivity, Course, CourseGroup, CourseGroupMember, CourseModule, CourseSection, Enrollment, User,
};
use laravel::model::{create, update};
use serde_json::{Value, json};

pub struct Fixture {
    pub teacher: User,
    pub course: Course,
    pub section: CourseSection,
}

pub async fn fixture() -> laravel::Result<Fixture> {
    let teacher = User::factory().instructor().create().await?;
    let course = create!(Course::factory().published() { instructor: &teacher }).await?;
    let section = create!(CourseSection {
        course: &course,
        title: "Together",
        position: 0
    })
    .await?;
    Ok(Fixture {
        teacher,
        course,
        section,
    })
}

pub async fn learner(course: &Course) -> laravel::Result<User> {
    let user = User::factory().create().await?;
    create!(Enrollment {
        user_id: user.id,
        course_id: course.id
    })
    .await?;
    Ok(user)
}

pub async fn activity(fixture: &Fixture, kind: &str, settings: Value) -> laravel::Result<CollaborativeActivity> {
    let mut settings = settings;
    if settings.is_null() {
        settings = json!({});
    }
    collaboration::create(
        &fixture.teacher,
        &fixture.course,
        NewActivity {
            kind,
            title: &format!("Demo {kind}"),
            intro: None,
            section: &fixture.section,
            settings,
        },
    )
    .await
}

pub fn url(fixture: &Fixture, activity: &CollaborativeActivity) -> String {
    collaboration::learner_url(&fixture.course, activity)
}

pub fn setup_url(fixture: &Fixture, activity: &CollaborativeActivity) -> String {
    format!(
        "/dashboard/courses/{}/collaboration/{}",
        fixture.course.slug, activity.id
    )
}

pub async fn module(course: &Course, activity: &CollaborativeActivity) -> laravel::Result<CourseModule> {
    outline::reconcile(course.id).await?;
    CourseModule::query()
        .filter(
            CourseModule::course_id.eq(course.id)
                & CourseModule::kind.eq(activity.kind.as_str())
                & CourseModule::ref_id.eq(activity.id),
        )
        .first_or_fail()
        .await
}

/// Hides the activity from learners whose email isn't on the staff domain.
pub async fn restrict_hidden(course: &Course, activity: &CollaborativeActivity) -> laravel::Result<()> {
    let mut module = module(course, activity).await?;
    update!(module {
        restrictions: Some(json!({ "op": "and", "show": false, "conditions": [
            { "type": "profile", "field": "email", "operator": "ends_with", "value": "@staff.example" }
        ]}))
    })
    .await?;
    Ok(())
}

pub async fn group(course: &Course, name: &str, members: &[&User]) -> laravel::Result<CourseGroup> {
    let group = create!(CourseGroup {
        course_id: course.id,
        name
    })
    .await?;
    for member in members {
        create!(CourseGroupMember {
            course_group_id: group.id,
            user_id: member.id
        })
        .await?;
    }
    Ok(group)
}

pub async fn separate_groups(course: &Course) -> laravel::Result<Course> {
    let mut course = course.clone();
    update!(course { group_mode: "separate" }).await?;
    Ok(course)
}

pub async fn reload(activity: &CollaborativeActivity) -> laravel::Result<CollaborativeActivity> {
    CollaborativeActivity::find_or_fail(activity.id).await
}

/// The learner's score in one of the activity's gradebook columns.
pub async fn grade(assessment_id: Option<i64>, user: &User) -> laravel::Result<Option<i32>> {
    let Some(id) = assessment_id else { return Ok(None) };
    Ok(app::models::AssessmentSubmission::query()
        .filter(
            app::models::AssessmentSubmission::assessment_id.eq(id)
                & app::models::AssessmentSubmission::user_id.eq(user.id),
        )
        .first()
        .await?
        .map(|submission| submission.score))
}

pub async fn completed(course: &Course, activity: &CollaborativeActivity, user: &User) -> laravel::Result<bool> {
    let module = module(course, activity).await?;
    let states =
        app::actions::activities::completion::states(course.id, std::slice::from_ref(&module), &[user.id]).await?;
    Ok(states.get(&(module.id, user.id)).is_some_and(|state| state.complete))
}

pub async fn events(kind: &str) -> laravel::Result<u64> {
    app::models::LearningEvent::query()
        .filter(app::models::LearningEvent::kind.eq(kind))
        .count()
        .await
}
