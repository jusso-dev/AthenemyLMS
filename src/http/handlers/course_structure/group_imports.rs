use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::ValidatesRequest;

use super::{authorize_request, groups};
use crate::actions::groups as group_actions;
use crate::models::{Course, User};

#[laravel::input]
pub struct GroupImport {
    #[validate(required, max_length(200000))]
    pub csv: String,
}

impl ValidatesRequest for GroupImport {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        authorize_request(request).await
    }
}

/// Imports group memberships from `email,group` lines, creating groups as needed.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Valid(input): Valid<GroupImport>,
) -> laravel::Result<Redirect> {
    let (added, skipped) = group_actions::import_csv(&user, &course, &input.csv).await?;
    let mut message = format!("Imported {added} membership{}.", if added == 1 { "" } else { "s" });
    if !skipped.is_empty() {
        message.push_str(&format!(" Skipped {}: {}", skipped.len(), skipped.join("; ")));
    }
    inertia::flash("toast", message)?;

    Ok(redirect!(groups::index, &course))
}
