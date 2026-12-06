use laravel::http::UploadedFile;
use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::{ValidatesRequest, invalid};

use super::courses;
use crate::actions::authoring::{self, presentations};
use crate::models::{CourseAuthoringPolicy, Organization, User};

/// The largest .pptx accepted, in megabytes.
pub const MAX_PRESENTATION_MEGABYTES: usize = 40;

#[laravel::input]
pub struct ImportPresentation {
    #[validate(required, extensions("pptx"), max_kilobytes(40960))]
    pub presentation: UploadedFile,
    #[validate(exists(Organization::id))]
    pub organization_id: Option<i64>,
}

impl ValidatesRequest for ImportPresentation {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        let Some(user) = request.user::<User>().await? else {
            return Ok(false);
        };

        user.can(CourseAuthoringPolicy::create, ()).await
    }
}

/// Creates a draft course from a PowerPoint deck, one lesson per slide.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<ImportPresentation>,
) -> laravel::Result<Redirect> {
    authoring::ensure_can_author_for(&user, input.organization_id).await?;

    let file = &input.presentation;
    let course = match presentations::import(file.path(), file.client_name(), &user, input.organization_id).await? {
        Ok(course) => course,
        Err(message) => invalid!(presentation => message),
    };
    inertia::flash("toast", "Presentation imported as a draft course.")?;

    Ok(redirect!(courses::edit, &course))
}
