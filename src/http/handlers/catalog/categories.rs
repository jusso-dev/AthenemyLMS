use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::actions::authoring::slugify;
use crate::actions::catalog_categories::{self, MAX_DEPTH};
use crate::models::{
    Course, CourseCategory, CourseCategoryPolicy, Organization, OrganizationMembership, OrganizationRole, User,
};

#[laravel::query]
pub struct CategoryScope {
    pub organization_id: Option<i64>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct CategoryForm {
    #[validate(required, min_length(2), max_length(100))]
    pub name: String,
    #[validate(max_length(120), regex(r"\A[a-z0-9]+(?:-[a-z0-9]+)*\z").message("Use lowercase letters, numbers, and single dashes."))]
    pub slug: Option<String>,
    #[validate(max_length(500))]
    pub description: Option<String>,
    pub parent_id: Option<i64>,
    #[validate(min_value(0), max_value(10000))]
    pub position: Option<i32>,
    /// Only read on create; a category never moves between scopes.
    pub organization_id: Option<i64>,
}

#[derive(Serialize)]
struct ScopeOption {
    organization_id: Option<i64>,
    label: String,
}

#[derive(Serialize)]
struct CourseCount {
    category_id: i64,
    courses: i64,
}

/// Lists the categories in one scope (global for site admins, or an organisation the user
/// manages) as a tree, with forms to add, edit, reorder, and remove them.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(scope): Query<CategoryScope>,
) -> laravel::Result<Page> {
    let scopes = manageable_scopes(&user).await?;
    laravel::abort_if(scopes.is_empty(), 404)?;

    let organization_id = scope
        .organization_id
        .or_else(|| scopes.first().and_then(|scope| scope.organization_id));
    CourseCategoryPolicy::manage_scope(&user, organization_id)
        .await?
        .authorize()?;

    let categories = catalog_categories::tree(catalog_categories::in_scope(organization_id).await?);
    let ids: Vec<i64> = categories.iter().map(|category| category.id).collect();
    let assigned = Course::query()
        .filter(Course::category_id.is_in(ids))
        .pluck(Course::category_id)
        .await?;
    let counts: Vec<CourseCount> = categories
        .iter()
        .map(|category| CourseCount {
            category_id: category.id,
            courses: assigned.iter().filter(|id| **id == Some(category.id)).count() as i64,
        })
        .collect();

    Ok(inertia::render(
        "catalog/Categories",
        props! {
            categories,
            counts,
            scopes,
            organization_id,
            max_depth => MAX_DEPTH,
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<CategoryForm>,
) -> laravel::Result<Redirect> {
    let organization_id = form.organization_id;
    if let Some(id) = organization_id {
        Organization::find(id).await?.or_abort(404)?;
    }
    CourseCategoryPolicy::manage_scope(&user, organization_id)
        .await?
        .authorize()?;

    let siblings = catalog_categories::in_scope(organization_id).await?;
    ensure_parent(&siblings, form.parent_id, None)?;
    let slug = unique_slug(&siblings, form.slug.as_deref().unwrap_or(&form.name), None);
    let position = form
        .position
        .unwrap_or_else(|| next_position(&siblings, form.parent_id));

    create!(CourseCategory {
        organization_id,
        parent_id: form.parent_id,
        name: form.name.trim(),
        slug,
        description: form.description,
        position,
    })
    .await?;
    inertia::flash("toast", "Category added.")?;

    Ok(redirect!(index, organization_id = organization_id))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut course_category: CourseCategory,
    Valid(form): Valid<CategoryForm>,
) -> laravel::Result<Redirect> {
    user.authorize(CourseCategoryPolicy::manage, &course_category).await?;

    let organization_id = course_category.organization_id;
    let siblings = catalog_categories::in_scope(organization_id).await?;
    ensure_parent(&siblings, form.parent_id, Some(course_category.id))?;
    let slug = match form.slug.as_deref() {
        Some(slug) if slug != course_category.slug => {
            if siblings
                .iter()
                .any(|other| other.slug == slug && other.id != course_category.id)
            {
                invalid!(slug => "Another category already uses this slug.");
            }
            slug.to_owned()
        }
        _ => course_category.slug.clone(),
    };

    update!(course_category {
        parent_id: form.parent_id,
        name: form.name.trim(),
        slug,
        description: form.description,
        position: form.position.unwrap_or(course_category.position),
    })
    .await?;
    inertia::flash("toast", "Category saved.")?;

    Ok(redirect!(index, organization_id = organization_id))
}

/// Deletes a category. Its children move up to its parent and its courses become uncategorised.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    course_category: CourseCategory,
) -> laravel::Result<Redirect> {
    user.authorize(CourseCategoryPolicy::manage, &course_category).await?;

    let (id, parent_id, organization_id) = (
        course_category.id,
        course_category.parent_id,
        course_category.organization_id,
    );
    db::transaction(async |tx| {
        db::query!(
            tx,
            "UPDATE course_categories SET parent_id = {parent_id} WHERE parent_id = {id}"
        )
        .update()
        .await?;
        db::query!(tx, "UPDATE courses SET category_id = NULL WHERE category_id = {id}")
            .update()
            .await?;
        db::query!(tx, "DELETE FROM course_categories WHERE id = {id}")
            .update()
            .await?;
        Ok(())
    })
    .await?;
    inertia::flash("toast", "Category removed.")?;

    Ok(redirect!(index, organization_id = organization_id))
}

/// The global scope for site admins, then each organisation the user owns or administers.
async fn manageable_scopes(user: &User) -> laravel::Result<Vec<ScopeOption>> {
    let mut scopes = Vec::new();
    let organizations = if user.is_admin() {
        scopes.push(ScopeOption {
            organization_id: None,
            label: "All organisations (global)".into(),
        });
        Organization::query().order_by(Organization::name).get().await?
    } else {
        let ids = OrganizationMembership::query()
            .filter(OrganizationMembership::user_id.eq(user.id))
            .filter(OrganizationMembership::role.is_in([OrganizationRole::Owner, OrganizationRole::Admin]))
            .pluck(OrganizationMembership::organization_id)
            .await?;
        Organization::query()
            .filter(Organization::id.is_in(ids))
            .order_by(Organization::name)
            .get()
            .await?
    };

    scopes.extend(organizations.into_iter().map(|organization| ScopeOption {
        organization_id: Some(organization.id),
        label: organization.name,
    }));

    Ok(scopes)
}

/// A parent must be in the same scope, must not be the category itself or beneath it, and must
/// keep the tree within `MAX_DEPTH`.
fn ensure_parent(scope: &[CourseCategory], parent_id: Option<i64>, moving: Option<i64>) -> laravel::Result<()> {
    let Some(parent_id) = parent_id else {
        return Ok(());
    };

    if !scope.iter().any(|category| category.id == parent_id) {
        invalid!(parent_id => "Choose a parent category from the same scope.");
    }

    if let Some(moving) = moving {
        if catalog_categories::descendant_ids(moving, scope).contains(&parent_id) {
            invalid!(parent_id => "A category can't be nested inside itself.");
        }
        let depth = catalog_categories::depth_of(parent_id, scope) + 1 + catalog_categories::height_of(moving, scope);
        if depth > MAX_DEPTH {
            invalid!(parent_id => format!("Categories can be nested at most {MAX_DEPTH} levels deep."));
        }
    } else if catalog_categories::depth_of(parent_id, scope) + 1 > MAX_DEPTH {
        invalid!(parent_id => format!("Categories can be nested at most {MAX_DEPTH} levels deep."));
    }

    Ok(())
}

fn unique_slug(scope: &[CourseCategory], source: &str, ignore: Option<i64>) -> String {
    let base = slugify(source, "category");
    let taken = |slug: &str| scope.iter().any(|other| other.slug == slug && Some(other.id) != ignore);

    if !taken(&base) {
        return base;
    }

    (2..)
        .map(|suffix| format!("{base}-{suffix}"))
        .find(|slug| !taken(slug))
        .unwrap_or(base)
}

fn next_position(scope: &[CourseCategory], parent_id: Option<i64>) -> i32 {
    scope
        .iter()
        .filter(|category| category.parent_id == parent_id)
        .map(|category| category.position + 1)
        .max()
        .unwrap_or(0)
}
