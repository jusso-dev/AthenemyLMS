use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::badges;
use crate::models::{BadgeAward, BadgeClass, User};
use crate::support::badges as open_badges;

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let awards = badges::summaries_for(user.id, None).await?;

    Ok(inertia::render("badges/MyBadges", props! { awards }))
}

/// One of the learner's own badges, with share links and downloads.
pub async fn show(Authenticated(user): Authenticated<User>, award: BadgeAward) -> laravel::Result<Page> {
    if award.user_id != user.id {
        return Err(laravel::abort(404));
    }
    let badge = BadgeClass::find_or_fail(award.badge_class_id).await?;
    let criteria = open_badges::criteria_narrative(&badge);
    let award = badges::summary(award, &badge).await?;

    Ok(inertia::render("badges/MyBadge", props! { award, criteria }))
}
