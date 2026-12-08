use laravel::auth::policy;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{CourseSection, Enrollment, Organization, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum CourseStatus {
    Draft,
    Published,
    Archived,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum CourseVisibility {
    Public,
    Organization,
    Hidden,
}

#[model(route_key = "slug")]
pub struct Course {
    pub id: i64,
    pub instructor_id: i64,
    pub organization_id: Option<i64>,
    pub category_id: Option<i64>,
    pub title: String,
    pub short_name: Option<String>,
    pub slug: String,
    pub subtitle: Option<String>,
    pub description: Option<String>,
    pub thumbnail_url: Option<String>,
    #[default]
    pub price_cents: i32,
    #[default]
    pub currency: String,
    #[default]
    pub status: CourseStatus,
    #[default]
    pub visibility: CourseVisibility,
    #[default]
    pub format: String,
    #[default]
    pub certificates_enabled: bool,
    #[default]
    pub completion_tracking: bool,
    #[default]
    pub level: String,
    #[default]
    pub duration_minutes: i32,
    pub starts_at: Option<Timestamp>,
    pub ends_at: Option<Timestamp>,
    #[serde(skip)]
    pub enrollment_key: Option<String>,
    #[default]
    pub self_enrollment: bool,
    pub published_at: Option<Timestamp>,
    pub archived_at: Option<Timestamp>,
    pub archived_by_id: Option<i64>,
    pub source_template_id: Option<String>,
    pub source_template_version: Option<i32>,
    pub template_category: Option<String>,
    #[default]
    pub required_for_members: bool,
    #[default]
    pub auto_enroll_members: bool,
    #[default]
    pub auto_enroll_future_members: bool,
    pub required_due_days: Option<i32>,
    #[default]
    pub target_roles: serde_json::Value,
    #[default]
    pub target_cohort_ids: serde_json::Value,
    #[default]
    pub group_mode: String,
    #[default]
    pub group_mode_forced: bool,
    pub completion_criteria: Option<serde_json::Value>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub instructor: BelongsTo<User>,
    #[belongs_to]
    pub organization: BelongsTo<Option<Organization>>,
    #[has_many(foreign_key = "course_id")]
    pub sections: HasMany<CourseSection>,
    #[has_many]
    pub enrollments: HasMany<Enrollment>,
}

impl Course {
    pub fn is_free(&self) -> bool {
        self.price_cents == 0
    }

    pub fn is_published(&self) -> bool {
        self.status == CourseStatus::Published
    }

    pub fn has_enrollment_key(&self) -> bool {
        self.enrollment_key.as_deref().is_some_and(|key| !key.is_empty())
    }
}

#[factory(Course)]
pub struct CourseFactory;

impl CourseFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Course> {
        create!(Course {
            instructor: User::factory().instructor(),
            title: fake.sentence(),
            slug: fake.unique().slug(),
            description: fake.paragraph(),
        })
    }

    pub fn published(self) -> Self {
        self.state(|course, _| course.status(CourseStatus::Published).published_at(laravel::now()))
    }

    pub fn priced(self, cents: i32) -> Self {
        self.state(move |course, _| course.price_cents(cents))
    }
}

pub struct CoursePolicy;

#[policy]
impl CoursePolicy {
    pub async fn manage(user: &User, course: &Course) -> laravel::Result<bool> {
        if user.is_admin() || course.instructor_id == user.id {
            return Ok(true);
        }

        let Some(organization_id) = course.organization_id else {
            return Ok(false);
        };

        crate::models::OrganizationMembership::has_capability(organization_id, user.id, "courses.manage").await
    }
}
