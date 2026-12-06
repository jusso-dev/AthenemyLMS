use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{ValidatesRequest, invalid};

use super::{authorize, authorize_request, course_summary};
use crate::actions::groups::{self, Directory, Split};
use crate::models::{Course, CourseGroup, User};

/// Groups, groupings and the course's group mode in one place.
pub async fn index(Authenticated(user): Authenticated<User>, course: Course) -> laravel::Result<Page> {
    authorize(&user, &course).await?;
    let directory = Directory::load(course.id).await?;

    let course_id = course.id;
    let learners = laravel::db::query!(
        "SELECT u.id, u.name, u.email FROM enrollments e JOIN users u ON u.id = e.user_id
         WHERE e.course_id = {course_id} AND e.status IN ('active', 'completed')
         ORDER BY lower(u.name), u.id"
    )
    .select()
    .await?
    .into_iter()
    .map(|row| -> laravel::Result<serde_json::Value> {
        let id: i64 = row.try_get("id")?;
        Ok(serde_json::json!({
            "id": id,
            "name": row.try_get::<String>("name")?,
            "email": row.try_get::<String>("email")?,
            "groups": directory.groups_of(id),
        }))
    })
    .collect::<laravel::Result<Vec<_>>>()?;

    let groups: Vec<serde_json::Value> = directory
        .groups
        .iter()
        .map(|group| {
            serde_json::json!({
                "id": group.id,
                "name": group.name,
                "description": group.description,
                "members": directory.members_of(group.id),
            })
        })
        .collect();
    let groupings: Vec<serde_json::Value> = directory
        .groupings
        .iter()
        .map(|grouping| {
            serde_json::json!({
                "id": grouping.id,
                "name": grouping.name,
                "description": grouping.description,
                "groups": directory.groups_in(grouping.id),
            })
        })
        .collect();

    Ok(inertia::render(
        "course_structure/Groups",
        props! { course => course_summary(&course), groups, groupings, learners },
    ))
}

#[laravel::input]
pub struct GroupDetails {
    #[validate(required, min_length(1), max_length(255))]
    pub name: String,
    #[validate(max_length(2000))]
    pub description: Option<String>,
}

impl ValidatesRequest for GroupDetails {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        authorize_request(request).await
    }
}

pub async fn store(course: Course, Valid(input): Valid<GroupDetails>) -> laravel::Result<Redirect> {
    let name = input.name.trim();
    if CourseGroup::query()
        .filter(CourseGroup::course_id.eq(course.id) & CourseGroup::name.eq(name))
        .exists()
        .await?
    {
        invalid!(name => "This course already has a group with that name.");
    }

    create!(CourseGroup {
        course_id: course.id,
        name,
        description: input.description,
    })
    .await?;
    inertia::flash("toast", "Group created.")?;

    Ok(redirect!(index, &course))
}

pub async fn update(
    course: Course,
    mut course_group: CourseGroup,
    Valid(input): Valid<GroupDetails>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(course_group.course_id == course.id, 404)?;
    let name = input.name.trim();
    if CourseGroup::query()
        .filter(CourseGroup::course_id.eq(course.id) & CourseGroup::name.eq(name) & CourseGroup::id.ne(course_group.id))
        .exists()
        .await?
    {
        invalid!(name => "This course already has a group with that name.");
    }

    update!(course_group {
        name,
        description: input.description,
    })
    .await?;
    inertia::flash("toast", "Group saved.")?;

    Ok(redirect!(index, &course))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    course: Course,
    course_group: CourseGroup,
) -> laravel::Result<Redirect> {
    authorize(&user, &course).await?;
    laravel::abort_unless(course_group.course_id == course.id, 404)?;

    course_group.delete().await?;
    inertia::flash("toast", "Group deleted.")?;

    Ok(redirect!(index, &course))
}

#[laravel::input]
pub struct AutoCreate {
    #[validate(required, min_length(1), max_length(100))]
    pub prefix: String,
    #[validate(required, one_of("size", "count"))]
    pub split: String,
    #[validate(required, min_value(1), max_value(500))]
    pub number: usize,
    #[serde(default)]
    pub shuffle: bool,
    #[serde(default)]
    pub ungrouped_only: bool,
}

impl ValidatesRequest for AutoCreate {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        authorize_request(request).await
    }
}

/// Moodle's "Auto-create groups": by members per group or number of groups.
pub async fn auto_create(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Valid(input): Valid<AutoCreate>,
) -> laravel::Result<Redirect> {
    let split = if input.split == "count" {
        Split::Count
    } else {
        Split::Size
    };
    let created = groups::auto_create(
        &user,
        &course,
        input.prefix.trim(),
        split,
        input.number,
        input.shuffle,
        input.ungrouped_only,
    )
    .await?;
    inertia::flash(
        "toast",
        match created {
            0 => "No learners to place in groups.".to_owned(),
            1 => "Created 1 group.".to_owned(),
            n => format!("Created {n} groups."),
        },
    )?;

    Ok(redirect!(index, &course))
}

#[laravel::input]
pub struct GroupModeForm {
    #[validate(required, one_of("none", "separate", "visible"))]
    pub group_mode: String,
    #[serde(default)]
    pub group_mode_forced: bool,
}

impl ValidatesRequest for GroupModeForm {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        authorize_request(request).await
    }
}

pub async fn update_mode(mut course: Course, Valid(input): Valid<GroupModeForm>) -> laravel::Result<Redirect> {
    update!(course {
        group_mode: &input.group_mode,
        group_mode_forced: input.group_mode_forced,
    })
    .await?;
    inertia::flash("toast", "Group mode saved.")?;

    Ok(redirect!(index, &course))
}
