//! Team storage for group assignments. Everything outside this module asks these functions who
//! is on which team, so per-assessment teams can later be swapped for course groups in one place.

use laravel::db;
use laravel::model::{create, update};

use crate::models::{
    AssessmentTeam, AssessmentTeamMember, Cohort, CohortMembership, CourseGroup, CourseGroupMember, Enrollment,
};

#[derive(Clone, Debug, serde::Serialize)]
pub struct Team {
    pub id: i64,
    pub name: String,
    pub member_ids: Vec<i64>,
}

/// The learner's team for an assessment, if they are on one.
pub async fn team_for(assessment_id: i64, user_id: i64) -> laravel::Result<Option<Team>> {
    let Some(membership) = AssessmentTeamMember::query()
        .filter(AssessmentTeamMember::assessment_id.eq(assessment_id) & AssessmentTeamMember::user_id.eq(user_id))
        .first()
        .await?
    else {
        return Ok(None);
    };

    find(membership.team_id).await
}

pub async fn find(team_id: i64) -> laravel::Result<Option<Team>> {
    let Some(team) = AssessmentTeam::find(team_id).await? else {
        return Ok(None);
    };
    let member_ids = member_ids(team.id).await?;

    Ok(Some(Team {
        id: team.id,
        name: team.name,
        member_ids,
    }))
}

pub async fn teams(assessment_id: i64) -> laravel::Result<Vec<Team>> {
    let teams = AssessmentTeam::query()
        .filter(AssessmentTeam::assessment_id.eq(assessment_id))
        .order_by(AssessmentTeam::name.asc())
        .get()
        .await?;
    let members = AssessmentTeamMember::query()
        .filter(AssessmentTeamMember::assessment_id.eq(assessment_id))
        .get()
        .await?;

    Ok(teams
        .into_iter()
        .map(|team| Team {
            member_ids: members
                .iter()
                .filter(|member| member.team_id == team.id)
                .map(|member| member.user_id)
                .collect(),
            id: team.id,
            name: team.name,
        })
        .collect())
}

pub async fn member_ids(team_id: i64) -> laravel::Result<Vec<i64>> {
    AssessmentTeamMember::query()
        .filter(AssessmentTeamMember::team_id.eq(team_id))
        .order_by(AssessmentTeamMember::id.asc())
        .pluck(AssessmentTeamMember::user_id)
        .await
}

/// Creates a team, moving any listed learner off their previous team for this assessment.
/// Only enrolled learners are added.
pub async fn create_team(
    assessment_id: i64,
    course_id: i64,
    name: &str,
    user_ids: &[i64],
    cohort_id: Option<i64>,
) -> laravel::Result<AssessmentTeam> {
    db::transaction(async |_| {
        let team = create!(AssessmentTeam {
            assessment_id,
            name,
            cohort_id,
        })
        .await?;
        set_members(assessment_id, course_id, team.id, user_ids).await?;
        Ok(team)
    })
    .await
}

pub async fn set_members(assessment_id: i64, course_id: i64, team_id: i64, user_ids: &[i64]) -> laravel::Result<()> {
    let enrolled: Vec<i64> = Enrollment::query()
        .filter(Enrollment::course_id.eq(course_id) & Enrollment::user_id.is_in(user_ids.to_vec()))
        .pluck(Enrollment::user_id)
        .await?;

    AssessmentTeamMember::query()
        .filter(AssessmentTeamMember::team_id.eq(team_id))
        .delete()
        .await?;
    AssessmentTeamMember::query()
        .filter(AssessmentTeamMember::assessment_id.eq(assessment_id))
        .filter(AssessmentTeamMember::user_id.is_in(enrolled.clone()))
        .delete()
        .await?;
    for user_id in enrolled {
        create!(AssessmentTeamMember {
            assessment_id,
            team_id,
            user_id,
        })
        .await?;
    }

    Ok(())
}

/// One team per course cohort, so existing cohorts can submit together.
pub async fn create_from_cohorts(assessment_id: i64, course_id: i64) -> laravel::Result<usize> {
    let cohorts = Cohort::query()
        .filter(Cohort::course_id.eq(course_id))
        .order_by(Cohort::name.asc())
        .get()
        .await?;
    let existing: Vec<Option<i64>> = AssessmentTeam::query()
        .filter(AssessmentTeam::assessment_id.eq(assessment_id))
        .pluck(AssessmentTeam::cohort_id)
        .await?;

    let mut created = 0;
    for cohort in cohorts {
        if existing.contains(&Some(cohort.id)) {
            continue;
        }
        let members: Vec<i64> = CohortMembership::query()
            .filter(CohortMembership::cohort_id.eq(cohort.id))
            .pluck(CohortMembership::user_id)
            .await?;
        create_team(assessment_id, course_id, &cohort.name, &members, Some(cohort.id)).await?;
        created += 1;
    }

    Ok(created)
}

/// One team per course group (see course structure groups), skipping groups that already have a team.
pub async fn create_from_groups(assessment_id: i64, course_id: i64) -> laravel::Result<usize> {
    let groups = CourseGroup::query()
        .filter(CourseGroup::course_id.eq(course_id))
        .order_by(CourseGroup::name.asc())
        .get()
        .await?;
    let existing: Vec<Option<i64>> = AssessmentTeam::query()
        .filter(AssessmentTeam::assessment_id.eq(assessment_id))
        .pluck(AssessmentTeam::course_group_id)
        .await?;

    let mut created = 0;
    for group in groups {
        if existing.contains(&Some(group.id)) {
            continue;
        }
        let members: Vec<i64> = CourseGroupMember::query()
            .filter(CourseGroupMember::course_group_id.eq(group.id))
            .pluck(CourseGroupMember::user_id)
            .await?;
        let mut team = create_team(assessment_id, course_id, &group.name, &members, None).await?;
        update!(team {
            course_group_id: Some(group.id)
        })
        .await?;
        created += 1;
    }

    Ok(created)
}
