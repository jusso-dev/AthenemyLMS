use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::badges;
use crate::models::{BadgeClass, Enrollment, OrganizationMembership, User};

#[laravel::input]
#[validate(authenticated)]
pub struct ManualAward {
    #[validate(required)]
    pub user_id: i64,
    #[validate(required, max_length(1000))]
    pub reason: String,
}

/// Awards a badge by hand, with a reason that is kept on the award and in the audit log.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    badge: BadgeClass,
    Valid(form): Valid<ManualAward>,
) -> laravel::Result<Redirect> {
    if !badges::can_award(&user, &badge).await? {
        return Err(laravel::abort(404));
    }
    if !badge.is_active() {
        invalid!(user_id => "Activate the badge before awarding it.");
    }
    let Some(recipient) = User::find(form.user_id).await? else {
        invalid!(user_id => "Choose a learner.");
    };
    if !is_eligible(&badge, recipient.id).await? {
        invalid!(user_id => "That person isn't a learner in this badge's course or organisation.");
    }

    match badges::award(&badge, &recipient, "manual", Some(form.reason.trim()), Some(&user)).await? {
        Some(_) => inertia::flash("toast", format!("Awarded {} to {}.", badge.name, recipient.name))?,
        None => invalid!(user_id => "That learner already holds this badge."),
    }

    Ok(Redirect::back())
}

async fn is_eligible(badge: &BadgeClass, user_id: i64) -> laravel::Result<bool> {
    if let Some(course_id) = badge.course_id {
        return Enrollment::has_access(user_id, course_id).await;
    }
    match badge.organization_id {
        Some(organization_id) => Ok(OrganizationMembership::find_for(organization_id, user_id)
            .await?
            .is_some()),
        None => Ok(true),
    }
}
