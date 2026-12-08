//! Course groups and groupings, group modes, and who can see whose work.

use std::collections::HashMap;

use laravel::db;
use laravel::model::create;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::actions::events::{self, NewEvent};
use crate::models::{
    Course, CourseGroup, CourseGroupMember, CourseGrouping, CourseGroupingGroup, CourseModule, Enrollment,
    OrganizationMembership, User,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GroupMode {
    /// Everyone works together.
    #[default]
    None,
    /// Learners only see their own group; teachers see the groups they belong to.
    Separate,
    /// Learners work in their group but can see other groups' work.
    Visible,
}

impl GroupMode {
    pub fn parse(value: &str) -> Self {
        match value {
            "separate" => Self::Separate,
            "visible" => Self::Visible,
            _ => Self::None,
        }
    }
}

/// The group mode that applies to an activity: the course's forced mode, else the activity's own,
/// else the course default.
pub fn effective_mode(course: &Course, module: Option<&CourseModule>) -> GroupMode {
    if course.group_mode_forced {
        return GroupMode::parse(&course.group_mode);
    }

    module
        .and_then(|module| module.group_mode.as_deref())
        .map_or_else(|| GroupMode::parse(&course.group_mode), GroupMode::parse)
}

/// Every group and grouping of a course with its members, loaded in two queries.
pub struct Directory {
    pub groups: Vec<CourseGroup>,
    pub groupings: Vec<CourseGrouping>,
    members: Vec<(i64, i64)>,
    links: Vec<(i64, i64)>,
}

impl Directory {
    pub async fn load(course_id: i64) -> laravel::Result<Self> {
        let groups = CourseGroup::query()
            .filter(CourseGroup::course_id.eq(course_id))
            .order_by(CourseGroup::name)
            .order_by(CourseGroup::id)
            .get()
            .await?;
        let groupings = CourseGrouping::query()
            .filter(CourseGrouping::course_id.eq(course_id))
            .order_by(CourseGrouping::name)
            .order_by(CourseGrouping::id)
            .get()
            .await?;
        let members = db::query!(
            "SELECT m.course_group_id, m.user_id FROM course_group_members m
             JOIN course_groups g ON g.id = m.course_group_id WHERE g.course_id = {course_id}"
        )
        .select()
        .await?
        .into_iter()
        .map(|row| Ok((row.try_get("course_group_id")?, row.try_get("user_id")?)))
        .collect::<laravel::Result<Vec<(i64, i64)>>>()?;
        let links = db::query!(
            "SELECT gg.course_grouping_id, gg.course_group_id FROM course_grouping_groups gg
             JOIN course_groupings g ON g.id = gg.course_grouping_id WHERE g.course_id = {course_id}"
        )
        .select()
        .await?
        .into_iter()
        .map(|row| Ok((row.try_get("course_grouping_id")?, row.try_get("course_group_id")?)))
        .collect::<laravel::Result<Vec<(i64, i64)>>>()?;

        Ok(Self {
            groups,
            groupings,
            members,
            links,
        })
    }

    pub fn groups_of(&self, user_id: i64) -> Vec<i64> {
        self.members
            .iter()
            .filter(|(_, member)| *member == user_id)
            .map(|(group, _)| *group)
            .collect()
    }

    pub fn members_of(&self, group_id: i64) -> Vec<i64> {
        self.members
            .iter()
            .filter(|(group, _)| *group == group_id)
            .map(|(_, user)| *user)
            .collect()
    }

    pub fn grouping_members(&self) -> HashMap<i64, Vec<i64>> {
        let mut map: HashMap<i64, Vec<i64>> = HashMap::new();
        for (grouping, group) in &self.links {
            map.entry(*grouping).or_default().push(*group);
        }
        map
    }

    pub fn groups_in(&self, grouping_id: i64) -> Vec<i64> {
        self.links
            .iter()
            .filter(|(grouping, _)| *grouping == grouping_id)
            .map(|(_, group)| *group)
            .collect()
    }

    pub fn group_names(&self) -> HashMap<i64, String> {
        self.groups.iter().map(|group| (group.id, group.name.clone())).collect()
    }

    pub fn grouping_names(&self) -> HashMap<i64, String> {
        self.groupings
            .iter()
            .map(|grouping| (grouping.id, grouping.name.clone()))
            .collect()
    }
}

/// Which groups a user may see in a course under a group mode. `None` means every learner.
///
/// In separate-groups mode, learners and course teachers only see their own groups; staff with
/// `courses.manage` at the organisation level (and site admins) still see everyone.
pub async fn visible_groups(user: &User, course: &Course, mode: GroupMode) -> laravel::Result<Option<Vec<i64>>> {
    if mode != GroupMode::Separate || sees_all_groups(user, course).await? {
        return Ok(None);
    }

    let course_id = course.id;
    let user_id = user.id;
    let mine = db::query!(
        "SELECT m.course_group_id FROM course_group_members m
         JOIN course_groups g ON g.id = m.course_group_id
         WHERE g.course_id = {course_id} AND m.user_id = {user_id}"
    )
    .select_as::<i64>()
    .await?;

    Ok(Some(mine))
}

pub async fn sees_all_groups(user: &User, course: &Course) -> laravel::Result<bool> {
    if user.is_admin() {
        return Ok(true);
    }
    match course.organization_id {
        Some(organization_id) => {
            OrganizationMembership::has_capability(organization_id, user.id, "courses.manage").await
        }
        None => Ok(false),
    }
}

/// Learners in the given groups; for filtering participants, gradebooks and reports.
pub async fn members_in(group_ids: &[i64]) -> laravel::Result<Vec<i64>> {
    if group_ids.is_empty() {
        return Ok(Vec::new());
    }

    db::query!("SELECT DISTINCT user_id FROM course_group_members WHERE course_group_id IN ({...group_ids})")
        .select_as::<i64>()
        .await
}

/// Adds a learner (who must be enrolled) to a group, recording `group.member_added` once.
pub async fn add_member(
    actor: Option<&User>,
    course: &Course,
    group: &CourseGroup,
    user: &User,
) -> laravel::Result<bool> {
    if !Enrollment::has_access(user.id, course.id).await?
        && !user.can(crate::models::CoursePolicy::manage, course).await?
    {
        return Ok(false);
    }

    let (group_id, user_id) = (group.id, user.id);
    let added = db::query!(
        "INSERT INTO course_group_members (course_group_id, user_id, created_at, updated_at)
         VALUES ({group_id}, {user_id}, now(), now())
         ON CONFLICT (course_group_id, user_id) DO NOTHING"
    )
    .update()
    .await?
        > 0;

    if added {
        events::record(NewEvent {
            kind: "group.member_added",
            organization_id: course.organization_id,
            user_id: Some(user.id),
            course_id: Some(course.id),
            payload: json!({
                "user": { "id": user.id, "name": user.name, "email": user.email },
                "course": { "id": course.id, "title": course.title, "slug": course.slug },
                "group": { "id": group.id, "name": group.name },
                "added_by": actor.map(|actor| actor.id),
            }),
            idempotency_key: Some(format!(
                "group.member_added:{}:{}:{}",
                group.id,
                user.id,
                laravel::now().timestamp().as_second()
            )),
        })
        .await?;
    }

    Ok(added)
}

pub async fn remove_member(group: &CourseGroup, user_id: i64) -> laravel::Result<()> {
    CourseGroupMember::query()
        .filter(CourseGroupMember::course_group_id.eq(group.id) & CourseGroupMember::user_id.eq(user_id))
        .delete()
        .await?;
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Split {
    /// Make groups holding this many learners each.
    Size,
    /// Make this many groups.
    Count,
}

/// Auto-creates groups from the course's active learners, spreading them evenly in name order
/// (or shuffled), optionally only those not already in a group.
pub async fn auto_create(
    actor: &User,
    course: &Course,
    prefix: &str,
    split: Split,
    number: usize,
    shuffle: bool,
    ungrouped_only: bool,
) -> laravel::Result<usize> {
    let course_id = course.id;
    let mut learners = db::query!(
        "SELECT e.user_id FROM enrollments e JOIN users u ON u.id = e.user_id
         WHERE e.course_id = {course_id} AND e.status IN ('active', 'completed') AND e.role = 'student'
           AND ({ungrouped_only} = false OR NOT EXISTS (
               SELECT 1 FROM course_group_members m JOIN course_groups g ON g.id = m.course_group_id
               WHERE g.course_id = {course_id} AND m.user_id = e.user_id))
         ORDER BY lower(u.name), u.id"
    )
    .select_as::<i64>()
    .await?;
    if learners.is_empty() || number == 0 {
        return Ok(0);
    }
    if shuffle {
        shuffle_in_place(&mut learners);
    }

    let count = match split {
        Split::Count => number.min(learners.len()),
        Split::Size => learners.len().div_ceil(number),
    };
    let existing = CourseGroup::query()
        .filter(CourseGroup::course_id.eq(course.id))
        .pluck(CourseGroup::name)
        .await?;

    let mut created = 0;
    let mut suffix = 1;
    let mut buckets: Vec<Vec<i64>> = vec![Vec::new(); count];
    for (index, learner) in learners.into_iter().enumerate() {
        buckets[index % count].push(learner);
    }
    for bucket in buckets {
        let mut name = format!("{prefix} {suffix}");
        while existing.contains(&name) {
            suffix += 1;
            name = format!("{prefix} {suffix}");
        }
        suffix += 1;
        let group = create!(CourseGroup {
            course_id: course.id,
            name,
        })
        .await?;
        for user_id in bucket {
            if let Some(user) = User::find(user_id).await? {
                add_member(Some(actor), course, &group, &user).await?;
            }
        }
        created += 1;
    }

    Ok(created)
}

/// Imports `email,group` rows: creates missing groups and adds each enrolled learner. Returns the
/// number of memberships added and the lines it skipped with a reason.
pub async fn import_csv(actor: &User, course: &Course, csv: &str) -> laravel::Result<(usize, Vec<String>)> {
    let mut added = 0;
    let mut skipped = Vec::new();

    for (index, line) in csv.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut cells = line.splitn(2, ',').map(|cell| cell.trim().trim_matches('"').trim());
        let (Some(email), Some(group_name)) = (cells.next(), cells.next()) else {
            skipped.push(format!("Line {}: expected email,group", index + 1));
            continue;
        };
        if index == 0 && email.eq_ignore_ascii_case("email") {
            continue;
        }
        if group_name.is_empty() || group_name.len() > 255 {
            skipped.push(format!("Line {}: group name is missing or too long", index + 1));
            continue;
        }
        let Some(user) = User::first_where(User::email.eq(email.to_lowercase())).await? else {
            skipped.push(format!("Line {}: no account for {email}", index + 1));
            continue;
        };
        if !Enrollment::has_access(user.id, course.id).await? {
            skipped.push(format!("Line {}: {email} isn't enrolled", index + 1));
            continue;
        }

        let group = CourseGroup::first_or_create(
            CourseGroup::course_id.eq(course.id) & CourseGroup::name.eq(group_name),
            create!(CourseGroup {
                course_id: course.id,
                name: group_name,
            }),
        )
        .await?;
        if add_member(Some(actor), course, &group, &user).await? {
            added += 1;
        }
    }

    Ok((added, skipped))
}

pub async fn set_grouping_groups(grouping: &CourseGrouping, group_ids: &[i64]) -> laravel::Result<()> {
    let grouping_id = grouping.id;
    db::transaction(async |_| {
        CourseGroupingGroup::query()
            .filter(CourseGroupingGroup::course_grouping_id.eq(grouping_id))
            .delete()
            .await?;
        for group_id in group_ids {
            create!(CourseGroupingGroup {
                course_grouping_id: grouping_id,
                course_group_id: *group_id,
            })
            .await?;
        }
        Ok(())
    })
    .await
}

fn shuffle_in_place(items: &mut [i64]) {
    for index in (1..items.len()).rev() {
        let mut bytes = [0u8; 8];
        if getrandom::fill(&mut bytes).is_err() {
            return;
        }
        let swap = (u64::from_le_bytes(bytes) % (index as u64 + 1)) as usize;
        items.swap(index, swap);
    }
}

/// How a user relates to a course's discussions under its group mode.
#[derive(Clone, Debug, Serialize)]
pub struct DiscussionScope {
    pub mode: GroupMode,
    /// Groups whose threads the user can read; `None` means every group.
    pub readable: Option<Vec<i64>>,
    /// Groups the user may start threads and reply in; staff who see every group may post anywhere.
    pub postable: Option<Vec<i64>>,
    /// Groups to offer when starting a thread or filtering.
    pub choices: Vec<serde_json::Value>,
}

impl DiscussionScope {
    pub fn can_read(&self, group_id: Option<i64>) -> bool {
        match (group_id, &self.readable) {
            (None, _) | (_, None) => true,
            (Some(id), Some(ids)) => ids.contains(&id),
        }
    }

    pub fn can_post(&self, group_id: Option<i64>) -> bool {
        match (group_id, &self.postable) {
            (_, None) => true,
            (None, Some(_)) => self.mode == GroupMode::None,
            (Some(id), Some(ids)) => ids.contains(&id),
        }
    }

    /// Group ids for SQL `IN (...)` lists, with a sentinel so the list is never empty.
    pub fn readable_ids(&self) -> Vec<i64> {
        let mut ids = self.readable.clone().unwrap_or_default();
        ids.push(-1);
        ids
    }
}

/// Discussion visibility for a course's forum. With no groups mode everything is shared; with
/// separate groups learners (and teachers without organisation-wide rights) see course-wide
/// threads and their own groups; with visible groups everyone reads every group but only posts in
/// their own.
pub async fn discussion_scope(user: &User, course: &Course, manager: bool) -> laravel::Result<DiscussionScope> {
    let forum = CourseModule::query()
        .filter(CourseModule::course_id.eq(course.id) & CourseModule::kind.eq("forum"))
        .order_by(CourseModule::id)
        .first()
        .await?;
    let mode = effective_mode(course, forum.as_ref());
    let directory = Directory::load(course.id).await?;
    let mine = directory.groups_of(user.id);
    let everything = sees_all_groups(user, course).await?;

    let (readable, postable) = match mode {
        GroupMode::None => (None, None),
        _ if everything => (None, None),
        GroupMode::Separate => (Some(mine.clone()), Some(mine.clone())),
        GroupMode::Visible if manager => (None, None),
        GroupMode::Visible => (None, Some(mine.clone())),
    };
    let choices = directory
        .groups
        .iter()
        .filter(|group| readable.as_ref().is_none_or(|ids| ids.contains(&group.id)))
        .map(|group| serde_json::json!({ "id": group.id, "name": group.name, "mine": mine.contains(&group.id) }))
        .collect();

    Ok(DiscussionScope {
        mode,
        readable,
        postable,
        choices,
    })
}
