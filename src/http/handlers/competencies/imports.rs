use laravel::http::UploadedFile;
use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::actions::{audit, competencies};
use crate::http::handlers::organizations::{OrganizationScope, managed};
use crate::models::{CompetencyFramework, User};

#[laravel::input]
#[validate(authenticated)]
pub struct FrameworkImport {
    #[validate(required, extensions("csv"), max_kilobytes(2048))]
    pub file: UploadedFile,
}

/// Imports a framework from a Moodle competency framework CSV (`tool_lpimportcsv` layout).
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Query(scope): Query<OrganizationScope>,
    Valid(form): Valid<FrameworkImport>,
) -> laravel::Result<Redirect> {
    let organization = managed(&user, scope.organization, "competencies.manage").await?;
    let bytes = tokio::fs::read(form.file.path()).await?;
    let Ok(text) = String::from_utf8(bytes) else {
        invalid!(file => "Save the CSV as UTF-8 and try again.");
    };
    let imported = match competencies::parse_csv(&text) {
        Ok(imported) => imported,
        Err(problem) => invalid!(file => problem),
    };
    if CompetencyFramework::query()
        .filter(CompetencyFramework::organization_id.eq(organization.id))
        .filter(CompetencyFramework::id_number.eq(imported.id_number.as_str()))
        .exists()
        .await?
    {
        invalid!(file => format!("A framework with ID number \"{}\" already exists.", imported.id_number));
    }

    let count = imported.competencies.len();
    let framework = competencies::import(organization.id, imported).await?;
    audit::log(
        Some(organization.id),
        Some(user.id),
        "competency_framework.imported",
        "competency_framework",
        framework.id,
        json!({ "name": framework.name, "competencies": count }),
    )
    .await?;

    inertia::flash(
        "toast",
        format!("Imported {} with {count} competencies.", framework.name),
    )?;
    Ok(Redirect::to(format!("/dashboard/competencies/{}", framework.id)))
}
