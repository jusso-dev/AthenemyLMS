use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::invalid;

use super::{authorize_manage, cohort_in, cohorts};
use crate::actions::social::{self, MemberOutcome};
use crate::models::{Cohort, CohortMembership, Course, User};

#[laravel::input]
#[validate(authenticated)]
pub struct NewMember {
    #[validate(required)]
    user_id: i64,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    cohort: Cohort,
    Valid(form): Valid<NewMember>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    cohort_in(&cohort, &course)?;

    match social::add_member(&cohort, form.user_id).await? {
        MemberOutcome::Added => inertia::flash("toast", "Learner added to cohort.")?,
        MemberOutcome::AlreadyMember => inertia::flash("toast", "That learner is already in this cohort.")?,
        MemberOutcome::Full => invalid!(user_id => "This cohort is full."),
        MemberOutcome::NotEnrolled => invalid!(user_id => "Only learners enrolled in this course can join a cohort."),
    }

    Ok(redirect!(cohorts::index, &course))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    course: Course,
    cohort: Cohort,
    Params(params): Params<MemberParams>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;
    cohort_in(&cohort, &course)?;

    CohortMembership::query()
        .filter(CohortMembership::cohort_id.eq(cohort.id) & CohortMembership::user_id.eq(params.member))
        .delete()
        .await?;

    inertia::flash("toast", "Learner removed from cohort.")?;

    Ok(redirect!(cohorts::index, &course))
}

#[derive(serde::Deserialize)]
pub struct MemberParams {
    member: i64,
}
