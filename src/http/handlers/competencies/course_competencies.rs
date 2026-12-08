//! Linking competencies to a course and its activities, and the course competency breakdown.

use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::actions::competencies;
use crate::models::{
    ActivityCompetency, Assessment, Competency, CompetencyFramework, Course, CourseCompetency, CoursePolicy, Lesson,
    User,
};

#[laravel::input]
#[validate(authenticated)]
pub struct CourseLink {
    #[validate(required)]
    pub competency_id: i64,
    #[validate(required, one_of("complete", "evidence"))]
    pub rule_outcome: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct ActivityLink {
    #[validate(required)]
    pub competency_id: i64,
    pub assessment_id: Option<i64>,
    pub lesson_id: Option<i64>,
    #[validate(required, one_of("complete", "evidence"))]
    pub rule_outcome: String,
    #[validate(min_value(0), max_value(100))]
    pub min_score: Option<i32>,
}

#[derive(Serialize, db::FromRow)]
struct ActivityRow {
    id: i64,
    competency_id: i64,
    activity: String,
    kind: String,
    rule_outcome: String,
    min_score: Option<i32>,
}

#[derive(Serialize, db::FromRow)]
struct Choice {
    id: i64,
    label: String,
}

pub async fn index(Authenticated(user): Authenticated<User>, course: Course) -> laravel::Result<Page> {
    user.authorize(CoursePolicy::manage, &course).await?;
    let course_id = course.id;
    let breakdown = competencies::breakdown(course.id).await?;
    let activities = db::query!(
        "SELECT ac.id, ac.competency_id, COALESCE(a.title, l.title) AS activity,
                CASE WHEN ac.assessment_id IS NOT NULL THEN 'assessment' ELSE 'lesson' END AS kind,
                ac.rule_outcome, ac.min_score
         FROM activity_competencies ac
         LEFT JOIN assessments a ON a.id = ac.assessment_id
         LEFT JOIN lessons l ON l.id = ac.lesson_id
         WHERE ac.course_id = {course_id}
         ORDER BY ac.id"
    )
    .select_as::<ActivityRow>()
    .await?;
    let organization_id = course.organization_id;
    let available = db::query!(
        "SELECT c.id, f.name || ' — ' || c.id_number || ' ' || c.short_name AS label
         FROM competencies c JOIN competency_frameworks f ON f.id = c.framework_id
         WHERE f.organization_id = {organization_id}
         ORDER BY f.name, c.position, c.id LIMIT 1000"
    )
    .select_as::<Choice>()
    .await?;
    let assessments =
        db::query!("SELECT id, title AS label FROM assessments WHERE course_id = {course_id} ORDER BY position, id")
            .select_as::<Choice>()
            .await?;
    let lessons = db::query!(
        "SELECT l.id, s.title || ' — ' || l.title AS label FROM lessons l JOIN course_sections s ON s.id = l.section_id
         WHERE s.course_id = {course_id} ORDER BY s.position, l.position, l.id"
    )
    .select_as::<Choice>()
    .await?;
    let outcomes = competencies::OUTCOMES;
    let has_organization = course.organization_id.is_some();

    Ok(inertia::render(
        "competencies/CourseCompetencies",
        props! { course, breakdown, activities, available, assessments, lessons, outcomes, has_organization },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Valid(form): Valid<CourseLink>,
) -> laravel::Result<Redirect> {
    user.authorize(CoursePolicy::manage, &course).await?;
    if !competency_available(&course, form.competency_id).await? {
        invalid!(competency_id => "Choose a competency from this organisation's frameworks.");
    }
    let (course_id, competency_id, outcome, now) = (
        course.id,
        form.competency_id,
        form.rule_outcome.as_str(),
        laravel::now().timestamp(),
    );
    db::query!(
        "INSERT INTO course_competencies (course_id, competency_id, rule_outcome, created_at, updated_at)
         VALUES ({course_id}, {competency_id}, {outcome}, {now}, {now})
         ON CONFLICT (course_id, competency_id) DO UPDATE SET rule_outcome = {outcome}, updated_at = {now}"
    )
    .update()
    .await?;

    inertia::flash("toast", "Competency linked to the course.")?;
    Ok(Redirect::back())
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Params(params): Params<LinkParams>,
) -> laravel::Result<Redirect> {
    user.authorize(CoursePolicy::manage, &course).await?;
    CourseCompetency::query()
        .filter(CourseCompetency::course_id.eq(course.id) & CourseCompetency::competency_id.eq(params.competency))
        .delete()
        .await?;
    ActivityCompetency::query()
        .filter(ActivityCompetency::course_id.eq(course.id) & ActivityCompetency::competency_id.eq(params.competency))
        .delete()
        .await?;

    inertia::flash("toast", "Competency unlinked.")?;
    Ok(Redirect::back())
}

#[derive(serde::Deserialize)]
pub struct LinkParams {
    competency: i64,
}

/// Links a competency to an assessment or lesson as evidence ("activity competency" in Moodle).
pub async fn store_activity(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Valid(form): Valid<ActivityLink>,
) -> laravel::Result<Redirect> {
    user.authorize(CoursePolicy::manage, &course).await?;
    if !CourseCompetency::query()
        .filter(CourseCompetency::course_id.eq(course.id) & CourseCompetency::competency_id.eq(form.competency_id))
        .exists()
        .await?
    {
        invalid!(competency_id => "Link the competency to the course first.");
    }
    match (form.assessment_id, form.lesson_id) {
        (Some(id), None) => {
            if Assessment::find(id)
                .await?
                .is_none_or(|assessment| assessment.course_id != course.id)
            {
                invalid!(assessment_id => "Choose an assessment from this course.");
            }
        }
        (None, Some(id)) => {
            let in_course = match Lesson::find(id).await? {
                Some(lesson) => crate::models::CourseSection::find(lesson.section_id)
                    .await?
                    .is_some_and(|section| section.course_id == course.id),
                None => false,
            };
            if !in_course {
                invalid!(lesson_id => "Choose a lesson from this course.");
            }
        }
        _ => invalid!(assessment_id => "Choose either an assessment or a lesson."),
    }

    create!(ActivityCompetency {
        course_id: course.id,
        competency_id: form.competency_id,
        assessment_id: form.assessment_id,
        lesson_id: form.lesson_id,
        rule_outcome: &form.rule_outcome,
        min_score: form.assessment_id.and(form.min_score),
    })
    .await?;

    inertia::flash("toast", "Activity linked as evidence.")?;
    Ok(Redirect::back())
}

pub async fn destroy_activity(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Params(params): Params<ActivityParams>,
) -> laravel::Result<Redirect> {
    user.authorize(CoursePolicy::manage, &course).await?;
    ActivityCompetency::query()
        .filter(ActivityCompetency::course_id.eq(course.id) & ActivityCompetency::id.eq(params.link))
        .delete()
        .await?;

    inertia::flash("toast", "Activity link removed.")?;
    Ok(Redirect::back())
}

#[derive(serde::Deserialize)]
pub struct ActivityParams {
    link: i64,
}

pub async fn competency_available(course: &Course, competency_id: i64) -> laravel::Result<bool> {
    let Some(organization_id) = course.organization_id else {
        return Ok(false);
    };
    let Some(competency) = Competency::find(competency_id).await? else {
        return Ok(false);
    };

    Ok(CompetencyFramework::find(competency.framework_id)
        .await?
        .is_some_and(|framework| framework.organization_id == organization_id))
}
