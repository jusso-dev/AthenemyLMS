use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use super::{authorize_manage, ensure, gradebook};
use crate::models::{Course, GradeCategory, User};

#[laravel::input(fills = GradeCategory)]
#[validate(authenticated)]
pub struct CategoryForm {
    #[validate(required, max_length(120))]
    pub name: String,
    #[validate(required, min_value(0), max_value(100))]
    pub weight: i32,
    #[serde(default)]
    pub aggregation: crate::models::Aggregation,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Valid(form): Valid<CategoryForm>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    ensure_total(&course, None, form.weight).await?;

    let position = GradeCategory::query()
        .filter(GradeCategory::course_id.eq(course.id))
        .max(GradeCategory::position)
        .await?
        .map_or(0, |max: i32| max + 1);
    create!(GradeCategory {
        course_id: course.id,
        position,
        ..form
    })
    .await?;

    inertia::flash("toast", "Grade category added.")?;
    Ok(redirect!(gradebook::show, &course))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    course: Course,
    mut grade_category: GradeCategory,
    Valid(form): Valid<CategoryForm>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    ensure(grade_category.course_id == course.id)?;
    ensure_total(&course, Some(grade_category.id), form.weight).await?;

    update!(grade_category { ..form }).await?;

    inertia::flash("toast", "Grade category saved.")?;
    Ok(redirect!(gradebook::show, &course))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    course: Course,
    grade_category: GradeCategory,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    ensure(grade_category.course_id == course.id)?;

    grade_category.delete().await?;

    inertia::flash("toast", "Grade category removed.")?;
    Ok(redirect!(gradebook::show, &course))
}

/// Category weights are percentages of the course total, so together they can't exceed 100.
async fn ensure_total(course: &Course, except: Option<i64>, weight: i32) -> laravel::Result<()> {
    let others: i32 = GradeCategory::query()
        .filter(GradeCategory::course_id.eq(course.id))
        .get()
        .await?
        .iter()
        .filter(|category| Some(category.id) != except)
        .map(|category| category.weight)
        .sum();

    if others + weight > 100 {
        invalid!(weight => format!("Category weights can't add up to more than 100% ({}% is already used).", others));
    }

    Ok(())
}
