use laravel::model::update;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::audit;
use crate::models::{Organization, OrganizationPolicy, User};
use crate::support::i18n;

#[laravel::input]
#[validate(authenticated)]
pub struct LocaleForm {
    #[validate(max_length(12))]
    locale: Option<String>,
}

/// The user's own language; empty means "use my organisation's default".
pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<LocaleForm>,
) -> laravel::Result<Redirect> {
    let locale = form.locale.filter(|code| !code.is_empty());
    if let Some(code) = &locale
        && !i18n::is_supported(code)
    {
        laravel::validation::invalid!(locale => "Choose one of the listed languages.");
    }
    update!(user {
        locale: locale.as_deref()
    })
    .await?;
    let message = i18n::t(&i18n::resolve(&user).await?, "settings.language.saved", &[]);

    Ok(Redirect::back().with("status", message))
}

/// An organisation's default language for members who haven't picked one.
pub async fn organization_update(
    Authenticated(user): Authenticated<User>,
    mut organization: Organization,
    Valid(form): Valid<LocaleForm>,
) -> laravel::Result<Redirect> {
    OrganizationPolicy::require(&user, &organization, "organization.manage").await?;
    let locale = form.locale.filter(|code| !code.is_empty());
    if let Some(code) = &locale
        && !i18n::is_supported(code)
    {
        laravel::validation::invalid!(locale => "Choose one of the listed languages.");
    }
    let before = organization.default_locale.clone();
    update!(organization {
        default_locale: locale.as_deref()
    })
    .await?;
    audit::log(
        Some(organization.id),
        Some(user.id),
        "organization.locale_changed",
        "organization",
        organization.id,
        json!({ "before": before, "after": locale }),
    )
    .await?;

    Ok(Redirect::back().with("status", "Default language saved."))
}
