use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use super::{authorize_framework, competency_in};
use crate::models::{Competency, CompetencyFramework, User};

#[laravel::input]
#[validate(authenticated)]
pub struct CompetencyForm {
    #[validate(required, max_length(255))]
    pub short_name: String,
    #[validate(required, max_length(100))]
    pub id_number: String,
    #[validate(max_length(4000))]
    pub description: Option<String>,
    pub parent_id: Option<i64>,
    #[serde(default)]
    pub complete_when_children_proficient: bool,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    framework: CompetencyFramework,
    Valid(form): Valid<CompetencyForm>,
) -> laravel::Result<Redirect> {
    authorize_framework(&user, &framework).await?;
    check(&framework, &form, None).await?;
    let position = Competency::query()
        .filter(Competency::framework_id.eq(framework.id))
        .count()
        .await? as i32;

    create!(Competency {
        framework_id: framework.id,
        parent_id: form.parent_id,
        short_name: form.short_name.trim(),
        id_number: form.id_number.trim(),
        description: form.description.as_deref(),
        complete_when_children_proficient: form.complete_when_children_proficient,
        position,
    })
    .await?;

    inertia::flash("toast", "Competency added.")?;
    Ok(Redirect::back())
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    framework: CompetencyFramework,
    mut competency: Competency,
    Valid(form): Valid<CompetencyForm>,
) -> laravel::Result<Redirect> {
    authorize_framework(&user, &framework).await?;
    competency_in(&competency, &framework)?;
    check(&framework, &form, Some(&competency)).await?;

    update!(competency {
        parent_id: form.parent_id,
        short_name: form.short_name.trim(),
        id_number: form.id_number.trim(),
        description: form.description.as_deref(),
        complete_when_children_proficient: form.complete_when_children_proficient,
    })
    .await?;

    inertia::flash("toast", "Competency saved.")?;
    Ok(Redirect::back())
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    framework: CompetencyFramework,
    competency: Competency,
) -> laravel::Result<Redirect> {
    authorize_framework(&user, &framework).await?;
    competency_in(&competency, &framework)?;
    competency.delete().await?;

    inertia::flash("toast", "Competency deleted with its children.")?;
    Ok(Redirect::back())
}

async fn check(
    framework: &CompetencyFramework,
    form: &CompetencyForm,
    current: Option<&Competency>,
) -> laravel::Result<()> {
    let mut taken = Competency::query()
        .filter(Competency::framework_id.eq(framework.id))
        .filter(Competency::id_number.eq(form.id_number.trim()));
    if let Some(current) = current {
        taken = taken.filter(Competency::id.ne(current.id));
    }
    if taken.exists().await? {
        invalid!(id_number => "Another competency in this framework uses this ID number.");
    }

    let Some(parent_id) = form.parent_id else {
        return Ok(());
    };
    let Some(parent) = Competency::find(parent_id)
        .await?
        .filter(|parent| parent.framework_id == framework.id)
    else {
        invalid!(parent_id => "Choose a parent from this framework.");
    };
    if let Some(current) = current
        && is_descendant_or_self(&parent, current.id).await?
    {
        invalid!(parent_id => "A competency can't sit under itself or one of its children.");
    }

    Ok(())
}

async fn is_descendant_or_self(candidate: &Competency, ancestor_id: i64) -> laravel::Result<bool> {
    let mut next = Some(candidate.clone());
    let mut hops = 0;
    while let Some(node) = next {
        if node.id == ancestor_id {
            return Ok(true);
        }
        hops += 1;
        if hops > 50 {
            return Ok(true);
        }
        next = match node.parent_id {
            Some(id) => Competency::find(id).await?,
            None => None,
        };
    }

    Ok(false)
}
