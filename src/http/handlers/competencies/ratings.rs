use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::competencies::{self, Evidence};
use crate::models::{Competency, Course, CourseCompetency, CoursePolicy, Enrollment, LearningPlan, User};

#[laravel::input]
#[validate(authenticated)]
pub struct Rating {
    #[validate(required)]
    pub user_id: i64,
    #[validate(required)]
    pub competency_id: i64,
    #[validate(required, min_value(1), max_value(10))]
    pub rating: i32,
    #[validate(max_length(2000))]
    pub note: Option<String>,
}

/// A teacher rates a learner on a course competency, with an evidence note.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Valid(form): Valid<Rating>,
) -> laravel::Result<Redirect> {
    user.authorize(CoursePolicy::manage, &course).await?;
    if !CourseCompetency::query()
        .filter(CourseCompetency::course_id.eq(course.id) & CourseCompetency::competency_id.eq(form.competency_id))
        .exists()
        .await?
    {
        invalid!(competency_id => "That competency isn't linked to this course.");
    }
    if !Enrollment::has_access(form.user_id, course.id).await? {
        invalid!(user_id => "Choose a learner enrolled in this course.");
    }

    rate(&user, form, Some(course.id)).await?;
    Ok(Redirect::back())
}

/// A plan reviewer rates a competency on the learner's plan.
pub async fn store_for_plan(
    Authenticated(user): Authenticated<User>,
    plan: LearningPlan,
    Valid(form): Valid<Rating>,
) -> laravel::Result<Redirect> {
    crate::http::handlers::learning_plans::authorize_review(&user, &plan).await?;
    if form.user_id != plan.user_id
        || !crate::actions::learning_plans::plan_competencies(plan.id)
            .await?
            .contains(&form.competency_id)
    {
        invalid!(competency_id => "That competency isn't on this plan.");
    }

    rate(&user, form, None).await?;
    Ok(Redirect::back())
}

async fn rate(user: &User, form: Rating, course_id: Option<i64>) -> laravel::Result<()> {
    let competency = Competency::find_or_fail(form.competency_id).await?;
    let scale = competencies::scale_for(&competency).await?;
    if scale.level(form.rating).is_none() {
        invalid!(rating => "Choose a level from the competency's scale.");
    }

    let note = form.note.as_deref().map(str::trim).filter(|note| !note.is_empty());
    let mut evidence = Evidence::manual(user, note);
    evidence.course_id = course_id;
    competencies::rate(form.user_id, &competency, Some(form.rating), evidence).await?;

    inertia::flash("toast", "Rating saved.")?;
    Ok(())
}
