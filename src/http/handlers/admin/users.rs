use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::json;

use crate::actions::audit;
use crate::models::{AdminPolicy, Role, User};

#[laravel::query]
#[derive(Serialize)]
pub struct UserFilters {
    #[validate(max_length(100))]
    pub search: Option<String>,
    pub role: Option<Role>,
    #[validate(one_of("active", "suspended"))]
    pub status: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateRole {
    role: Role,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<UserFilters>,
) -> laravel::Result<Page> {
    user.authorize(AdminPolicy::administer, ()).await?;

    let search = filters.search.as_deref().map(str::trim).filter(|term| !term.is_empty());
    let users = User::query()
        .filter(search.map(|term| User::name.contains(term) | User::email.contains(term)))
        .filter(filters.role.map(|role| User::role.eq(role)))
        .filter(filters.status.as_deref().map(|status| match status {
            "suspended" => User::suspended_at.is_not_null(),
            _ => User::suspended_at.is_null(),
        }))
        .order_by(User::name)
        .order_by(User::id)
        .paginate(25)
        .await?
        .appends(&filters);

    Ok(inertia::render("admin/Users", props! { users, filters }))
}

pub async fn update(
    Authenticated(admin): Authenticated<User>,
    mut user: User,
    Valid(form): Valid<UpdateRole>,
) -> laravel::Result<Redirect> {
    admin.authorize(AdminPolicy::administer, ()).await?;

    if user.id == admin.id && form.role != Role::Admin {
        invalid!(role => "You can't remove your own admin access.");
    }

    let before = user.role;
    update!(user { role: form.role }).await?;
    audit::log(
        None,
        Some(admin.id),
        "user.role_changed",
        "user",
        user.id,
        json!({ "email": user.email, "before": before, "after": user.role }),
    )
    .await?;

    let role = match user.role {
        Role::Student => "a student",
        Role::Instructor => "an instructor",
        Role::Admin => "a site admin",
    };

    Ok(Redirect::back().with("status", format!("{} is now {role}.", user.name)))
}
