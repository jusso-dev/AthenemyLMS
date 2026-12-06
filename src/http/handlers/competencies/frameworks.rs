use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::json;

use super::authorize_framework;
use crate::actions::{audit, competencies};
use crate::http::handlers::organizations::{OrganizationScope, managed};
use crate::models::{CompetencyFramework, ProficiencyScale, ScaleLevel, User};

#[laravel::input]
#[validate(authenticated)]
pub struct FrameworkForm {
    #[validate(required, max_length(255))]
    pub name: String,
    #[validate(required, max_length(100))]
    pub id_number: String,
    #[validate(max_length(4000))]
    pub description: Option<String>,
    /// Comma-separated scale levels, lowest first; a trailing `*` marks a proficient level.
    #[validate(max_length(1000))]
    pub scale: Option<String>,
}

#[derive(Serialize, db::FromRow)]
struct FrameworkRow {
    id: i64,
    name: String,
    id_number: String,
    description: Option<String>,
    competencies: i64,
    courses: i64,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(scope): Query<OrganizationScope>,
) -> laravel::Result<Page> {
    let organization = managed(&user, scope.organization, "competencies.manage").await?;
    let organization_id = organization.id;
    let frameworks = db::query!(
        "SELECT f.id, f.name, f.id_number, f.description,
                (SELECT COUNT(*) FROM competencies c WHERE c.framework_id = f.id) AS competencies,
                (SELECT COUNT(DISTINCT cc.course_id) FROM course_competencies cc
                   JOIN competencies c ON c.id = cc.competency_id WHERE c.framework_id = f.id) AS courses
         FROM competency_frameworks f
         WHERE f.organization_id = {organization_id}
         ORDER BY f.name, f.id"
    )
    .select_as::<FrameworkRow>()
    .await?;

    Ok(inertia::render(
        "competencies/Frameworks",
        props! { organization, frameworks },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Query(scope): Query<OrganizationScope>,
    Valid(form): Valid<FrameworkForm>,
) -> laravel::Result<Redirect> {
    let organization = managed(&user, scope.organization, "competencies.manage").await?;
    if id_number_taken(organization.id, &form.id_number, None).await? {
        invalid!(id_number => "Another framework already uses this ID number.");
    }
    let scale = match form.scale.as_deref().map(str::trim).filter(|scale| !scale.is_empty()) {
        Some(text) => match parse_scale(text) {
            Ok((levels, default_rating)) => {
                competencies::create_scale(
                    Some(organization.id),
                    &format!("{} scale", form.name),
                    &levels,
                    default_rating,
                )
                .await?
            }
            Err(problem) => invalid!(scale => problem),
        },
        None => competencies::default_scale(organization.id).await?,
    };

    let framework = create!(CompetencyFramework {
        organization_id: organization.id,
        scale_id: scale.id,
        name: &form.name,
        id_number: form.id_number.trim(),
        description: form.description.as_deref(),
    })
    .await?;
    audit::log(
        Some(organization.id),
        Some(user.id),
        "competency_framework.created",
        "competency_framework",
        framework.id,
        json!({ "name": framework.name }),
    )
    .await?;

    inertia::flash("toast", "Framework created.")?;
    Ok(Redirect::to(format!("/dashboard/competencies/{}", framework.id)))
}

pub async fn show(Authenticated(user): Authenticated<User>, framework: CompetencyFramework) -> laravel::Result<Page> {
    let organization = authorize_framework(&user, &framework).await?;
    let competencies = competencies::tree(framework.id).await?;
    let scale = ProficiencyScale::find_or_fail(framework.scale_id).await?;
    let levels = scale.scale_levels();

    Ok(inertia::render(
        "competencies/Framework",
        props! { organization, framework, competencies, scale, levels },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut framework: CompetencyFramework,
    Valid(form): Valid<FrameworkForm>,
) -> laravel::Result<Redirect> {
    authorize_framework(&user, &framework).await?;
    if id_number_taken(framework.organization_id, &form.id_number, Some(framework.id)).await? {
        invalid!(id_number => "Another framework already uses this ID number.");
    }

    update!(framework {
        name: &form.name,
        id_number: form.id_number.trim(),
        description: form.description.as_deref(),
    })
    .await?;

    inertia::flash("toast", "Framework saved.")?;
    Ok(Redirect::back())
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    framework: CompetencyFramework,
) -> laravel::Result<Redirect> {
    let organization = authorize_framework(&user, &framework).await?;
    audit::log(
        Some(organization.id),
        Some(user.id),
        "competency_framework.deleted",
        "competency_framework",
        framework.id,
        json!({ "name": framework.name }),
    )
    .await?;
    framework.delete().await?;

    inertia::flash("toast", "Framework deleted.")?;
    Ok(Redirect::to("/dashboard/competencies"))
}

async fn id_number_taken(organization_id: i64, id_number: &str, except: Option<i64>) -> laravel::Result<bool> {
    let mut query = CompetencyFramework::query()
        .filter(CompetencyFramework::organization_id.eq(organization_id))
        .filter(CompetencyFramework::id_number.eq(id_number.trim()));
    if let Some(id) = except {
        query = query.filter(CompetencyFramework::id.ne(id));
    }

    query.exists().await
}

/// `Not yet, Competent*, Proficient*` → levels, with the first proficient level as the default rating.
fn parse_scale(text: &str) -> Result<(Vec<ScaleLevel>, i32), String> {
    let levels: Vec<ScaleLevel> = text
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .enumerate()
        .map(|(index, name)| ScaleLevel {
            value: index as i32 + 1,
            proficient: name.ends_with('*'),
            name: name.trim_end_matches('*').trim().to_owned(),
        })
        .collect();
    if levels.len() < 2 || levels.len() > 10 {
        return Err("A scale needs between 2 and 10 levels.".into());
    }
    let Some(default) = levels.iter().find(|level| level.proficient).map(|level| level.value) else {
        return Err("Mark at least one level as proficient with a trailing *.".into());
    };

    Ok((levels, default))
}
