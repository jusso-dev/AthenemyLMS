use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{ValidatesRequest, invalid};

use super::{authorize, authorize_request, groups};
use crate::actions::groups as group_actions;
use crate::models::{Course, CourseGroup, CourseGrouping, User};

#[laravel::input]
pub struct GroupingDetails {
    #[validate(required, min_length(1), max_length(255))]
    pub name: String,
    #[validate(max_length(2000))]
    pub description: Option<String>,
    #[validate(max_items(500))]
    #[serde(default)]
    pub groups: Vec<i64>,
}

impl ValidatesRequest for GroupingDetails {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        authorize_request(request).await
    }
}

pub async fn store(course: Course, Valid(input): Valid<GroupingDetails>) -> laravel::Result<Redirect> {
    let group_ids = course_groups(&course, &input.groups).await?;
    let grouping = create!(CourseGrouping {
        course_id: course.id,
        name: input.name.trim(),
        description: input.description,
    })
    .await?;
    group_actions::set_grouping_groups(&grouping, &group_ids).await?;
    inertia::flash("toast", "Grouping created.")?;

    Ok(redirect!(groups::index, &course))
}

pub async fn update(
    course: Course,
    mut course_grouping: CourseGrouping,
    Valid(input): Valid<GroupingDetails>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(course_grouping.course_id == course.id, 404)?;
    let group_ids = course_groups(&course, &input.groups).await?;
    update!(course_grouping {
        name: input.name.trim(),
        description: input.description,
    })
    .await?;
    group_actions::set_grouping_groups(&course_grouping, &group_ids).await?;
    inertia::flash("toast", "Grouping saved.")?;

    Ok(redirect!(groups::index, &course))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    course: Course,
    course_grouping: CourseGrouping,
) -> laravel::Result<Redirect> {
    authorize(&user, &course).await?;
    laravel::abort_unless(course_grouping.course_id == course.id, 404)?;
    course_grouping.delete().await?;
    inertia::flash("toast", "Grouping deleted.")?;

    Ok(redirect!(groups::index, &course))
}

async fn course_groups(course: &Course, requested: &[i64]) -> laravel::Result<Vec<i64>> {
    let owned = CourseGroup::query()
        .filter(CourseGroup::course_id.eq(course.id))
        .pluck(CourseGroup::id)
        .await?;
    if requested.iter().any(|id| !owned.contains(id)) {
        invalid!(groups => "Choose groups from this course.");
    }

    Ok(requested.to_vec())
}
