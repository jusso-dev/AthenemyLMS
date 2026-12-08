mod achievements;
mod assessments;
mod authoring;
pub mod catalog;
mod collaboration;

pub use authoring::course_templates;
mod community;
pub mod organizations;

pub use community::community;
mod developer;
pub mod e2e;

use laravel::db::seeder;
use laravel::model::create;

use crate::models::{Role, User};

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    create!(User::factory() { name: "Ada Admin", email: "admin@athenemy.test", role: Role::Admin }).await?;
    create!(User::factory() { name: "Iris Instructor", email: "instructor@athenemy.test", role: Role::Instructor })
        .await?;
    create!(User::factory() { name: "Sam Student", email: "student@athenemy.test" }).await?;
    catalog::catalog().await?;
    course_templates().await?;
    organizations::seed().await?;
    commerce::commerce().await?;
    community().await?;
    assessments::assessments().await?;
    achievements::achievements().await?;
    collaboration::collaboration().await?;

    developer::developer().await?;
    e2e::e2e().await?;

    Ok(())
}

pub mod commerce;
