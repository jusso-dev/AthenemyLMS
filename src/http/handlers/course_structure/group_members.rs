use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::{ValidatesRequest, invalid};
use serde::Deserialize;

use super::{authorize, authorize_request, groups};
use crate::actions::groups as group_actions;
use crate::models::{Course, CourseGroup, User};

#[laravel::input]
pub struct NewMember {
    #[validate(required)]
    pub user_id: i64,
}

impl ValidatesRequest for NewMember {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        authorize_request(request).await
    }
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    course_group: CourseGroup,
    Valid(input): Valid<NewMember>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(course_group.course_id == course.id, 404)?;
    let Some(member) = User::find(input.user_id).await? else {
        invalid!(user_id => "Choose a participant of this course.");
    };
    if !group_actions::add_member(Some(&user), &course, &course_group, &member).await? {
        invalid!(user_id => "Choose a participant of this course.");
    }
    inertia::flash("toast", format!("{} added to {}.", member.name, course_group.name))?;

    Ok(redirect!(groups::index, &course))
}

#[derive(Deserialize)]
pub struct MemberParams {
    pub member: i64,
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    course: Course,
    course_group: CourseGroup,
    Params(params): Params<MemberParams>,
) -> laravel::Result<Redirect> {
    authorize(&user, &course).await?;
    laravel::abort_unless(course_group.course_id == course.id, 404)?;

    group_actions::remove_member(&course_group, params.member).await?;
    inertia::flash("toast", "Removed from the group.")?;

    Ok(redirect!(groups::index, &course))
}
