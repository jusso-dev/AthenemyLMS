use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::{ValidatesRequest, invalid};

use super::courses;
use crate::actions::authoring::{self, transfer};
use crate::models::{CourseAuthoringPolicy, Organization, User};

#[laravel::input]
pub struct ImportCourse {
    #[validate(required, extensions("json"), max_kilobytes(5120))]
    pub file: UploadedFile,
    #[validate(exists(Organization::id))]
    pub organization_id: Option<i64>,
}

impl ValidatesRequest for ImportCourse {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        let Some(user) = request.user::<User>().await? else {
            return Ok(false);
        };

        user.can(CourseAuthoringPolicy::create, ()).await
    }
}

pub async fn create(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(CourseAuthoringPolicy::create, ()).await?;

    let organizations = authoring::authorable_organizations(&user).await?;

    Ok(inertia::render(
        "authoring/Courses/Import",
        props! { organizations, format => transfer::FORMAT },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<ImportCourse>,
) -> laravel::Result<Redirect> {
    authoring::ensure_can_author_for(&user, input.organization_id).await?;

    let bytes = input.file.bytes().await?;
    let export: transfer::CourseExport = match serde_json::from_slice(&bytes) {
        Ok(export) => export,
        Err(error) => invalid!(file => format!("This file isn't a valid course export: {error}")),
    };

    let course = transfer::import(export, &user, input.organization_id).await?;
    inertia::flash("toast", "Course imported as a draft.")?;

    Ok(redirect!(courses::edit, &course))
}
