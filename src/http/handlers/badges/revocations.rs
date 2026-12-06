use laravel::inertia;
use laravel::prelude::*;

use crate::actions::badges;
use crate::models::{BadgeAward, BadgeClass, User};

#[laravel::input]
#[validate(authenticated)]
pub struct Revocation {
    #[validate(required, max_length(1000))]
    pub reason: String,
}

/// Revokes an award; its public assertion then answers `410 Gone` with the reason.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut award: BadgeAward,
    Valid(form): Valid<Revocation>,
) -> laravel::Result<Redirect> {
    let badge = BadgeClass::find_or_fail(award.badge_class_id).await?;
    if !badges::can_manage(&user, &badge).await? {
        return Err(laravel::abort(404));
    }

    badges::revoke(&mut award, &user, form.reason.trim()).await?;
    inertia::flash("toast", "Badge revoked.")?;

    Ok(Redirect::back())
}
