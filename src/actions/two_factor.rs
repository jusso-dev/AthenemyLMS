use laravel::model::update;
use serde_json::json;

use crate::actions::audit;
use crate::models::{OrganizationMembership, OrganizationPrivacySettings, OrganizationRole, User};
use crate::support::two_factor;

/// Stores a fresh, unconfirmed secret; MFA only turns on once a code from it is confirmed.
pub async fn begin(user: &mut User) -> laravel::Result<()> {
    update!(user {
        two_factor_secret: two_factor::generate_secret(),
        two_factor_confirmed_at: None::<laravel::time::Timestamp>,
        two_factor_recovery_codes: None::<serde_json::Value>,
        two_factor_last_step: None::<i64>,
    })
    .await?;

    Ok(())
}

/// Confirms enrolment with a current code, returning the plain recovery codes to show once.
pub async fn confirm(user: &mut User, code: &str) -> laravel::Result<Option<Vec<String>>> {
    let Some(secret) = user.two_factor_secret.as_ref().map(|secret| secret.to_string()) else {
        return Ok(None);
    };
    let Some(step) = two_factor::verify(&secret, code, None) else {
        return Ok(None);
    };

    let codes = two_factor::generate_recovery_codes();
    let hashes: Vec<String> = codes.iter().map(|code| two_factor::hash_recovery_code(code)).collect();
    update!(user {
        two_factor_confirmed_at: laravel::now(),
        two_factor_recovery_codes: json!(hashes),
        two_factor_last_step: step,
    })
    .await?;
    audit::log(
        None,
        Some(user.id),
        "user.two_factor_enabled",
        "user",
        user.id,
        json!({}),
    )
    .await?;

    Ok(Some(codes))
}

pub async fn disable(user: &mut User) -> laravel::Result<()> {
    update!(user {
        two_factor_secret: None::<String>,
        two_factor_confirmed_at: None::<laravel::time::Timestamp>,
        two_factor_recovery_codes: None::<serde_json::Value>,
        two_factor_last_step: None::<i64>,
    })
    .await?;
    audit::log(
        None,
        Some(user.id),
        "user.two_factor_disabled",
        "user",
        user.id,
        json!({}),
    )
    .await?;

    Ok(())
}

/// Checks a challenge answer: a current authenticator code, or an unused recovery code (consumed).
pub async fn passes_challenge(user: &mut User, code: &str) -> laravel::Result<bool> {
    let Some(secret) = user.two_factor_secret.as_ref().map(|secret| secret.to_string()) else {
        return Ok(false);
    };

    if let Some(step) = two_factor::verify(&secret, code, user.two_factor_last_step) {
        update!(user {
            two_factor_last_step: step
        })
        .await?;
        return Ok(true);
    }

    let hash = two_factor::hash_recovery_code(code);
    let mut remaining = recovery_hashes(user);
    let Some(index) = remaining.iter().position(|stored| *stored == hash) else {
        return Ok(false);
    };
    remaining.remove(index);
    update!(user {
        two_factor_recovery_codes: json!(remaining)
    })
    .await?;
    audit::log(
        None,
        Some(user.id),
        "user.two_factor_recovery_code_used",
        "user",
        user.id,
        json!({ "remaining": remaining.len() }),
    )
    .await?;

    Ok(true)
}

pub fn recovery_codes_left(user: &User) -> usize {
    recovery_hashes(user).len()
}

fn recovery_hashes(user: &User) -> Vec<String> {
    user.two_factor_recovery_codes
        .as_ref()
        .and_then(|codes| serde_json::from_value(codes.clone()).ok())
        .unwrap_or_default()
}

/// Whether an organisation the user owns or administers requires MFA they haven't set up.
pub async fn enrolment_required(user: &User) -> laravel::Result<bool> {
    if user.has_two_factor() {
        return Ok(false);
    }

    let organization_ids = OrganizationMembership::query()
        .filter(OrganizationMembership::user_id.eq(user.id))
        .filter(OrganizationMembership::role.is_in([OrganizationRole::Owner, OrganizationRole::Admin]))
        .pluck(OrganizationMembership::organization_id)
        .await?;

    OrganizationPrivacySettings::query()
        .filter(OrganizationPrivacySettings::organization_id.is_in(organization_ids))
        .filter(OrganizationPrivacySettings::require_mfa_for_admins.eq(true))
        .exists()
        .await
}
