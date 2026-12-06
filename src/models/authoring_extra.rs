use laravel::auth::{Access, policy};
use laravel::model::model;
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::models::{Course, CoursePolicy, OrganizationMembership, OrganizationRole, User};

#[model]
pub struct CourseTemplate {
    pub id: String,
    pub category: String,
    pub title: String,
    pub slug: String,
    pub summary: String,
    #[default]
    pub lessons: serde_json::Value,
    pub assessment: Option<serde_json::Value>,
    #[default]
    pub certificates_enabled: bool,
    #[default]
    pub suggested_duration_minutes: i32,
    #[default]
    pub version: i32,
    #[default]
    pub locale: String,
    #[default]
    pub tags: serde_json::Value,
    #[default]
    pub required_suggestion: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model(table = "course_categories")]
pub struct CourseCategory {
    pub id: i64,
    pub organization_id: Option<i64>,
    pub parent_id: Option<i64>,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    #[default]
    pub position: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct CourseLifecycleEvent {
    pub id: i64,
    pub course_id: Option<i64>,
    pub actor_id: Option<i64>,
    pub action: String,
    pub from_status: Option<String>,
    pub to_status: Option<String>,
    pub metadata: Option<serde_json::Value>,
    #[default]
    pub created_at: Timestamp,
}

pub struct CourseAuthoringPolicy;

#[policy]
impl CourseAuthoringPolicy {
    pub async fn create(user: &User) -> laravel::Result<bool> {
        if user.can_teach() {
            return Ok(true);
        }

        OrganizationMembership::query()
            .filter(OrganizationMembership::user_id.eq(user.id))
            .filter(OrganizationMembership::role.is_in([
                OrganizationRole::Owner,
                OrganizationRole::Admin,
                OrganizationRole::Instructor,
            ]))
            .exists()
            .await
    }

    pub async fn manage(user: &User, course: &Course) -> laravel::Result<Access> {
        Ok(if user.can(CoursePolicy::manage, course).await? {
            Access::allow()
        } else {
            Access::deny_as_not_found()
        })
    }
}
