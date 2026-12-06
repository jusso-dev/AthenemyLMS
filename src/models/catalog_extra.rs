use laravel::auth::{Access, Authorizable, policy};
use laravel::db::Condition;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Course, CoursePolicy, CourseStatus, CourseVisibility, Enrollment, OrganizationMembership, User};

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

/// Site admins manage global categories; organisation owners and admins manage their own.
pub struct CourseCategoryPolicy;

#[policy]
impl CourseCategoryPolicy {
    pub async fn manage(user: &User, category: &CourseCategory) -> laravel::Result<Access> {
        CourseCategoryPolicy::manage_scope(user, category.organization_id).await
    }
}

impl CourseCategoryPolicy {
    /// Whether the user may manage categories scoped to `organization_id` (`None` = global).
    pub async fn manage_scope(user: &User, organization_id: Option<i64>) -> laravel::Result<Access> {
        if user.is_admin() {
            return Ok(Access::allow());
        }

        Ok(match organization_id {
            Some(organization_id)
                if OrganizationMembership::can_manage_organization(organization_id, user.id).await? =>
            {
                Access::allow()
            }
            _ => Access::deny_as_not_found(),
        })
    }
}

#[factory(CourseCategory)]
pub struct CourseCategoryFactory;

impl CourseCategoryFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<CourseCategory> {
        create!(CourseCategory {
            name: fake.word(),
            slug: fake.unique().slug(),
        })
    }
}

impl Course {
    /// Published courses a viewer may find in the catalogue: public ones, plus organisation-only
    /// courses from organisations the viewer belongs to.
    pub fn listed_for(organization_ids: &[i64]) -> Condition {
        Course::status.eq(CourseStatus::Published)
            & (Course::visibility.eq(CourseVisibility::Public)
                | (Course::visibility.eq(CourseVisibility::Organization)
                    & Course::organization_id.is_in(organization_ids.to_vec())))
    }

    pub async fn is_listed_for(&self, user: Option<&User>) -> laravel::Result<bool> {
        if !self.is_published() {
            return Ok(false);
        }

        Ok(match self.visibility {
            CourseVisibility::Public => true,
            CourseVisibility::Hidden => false,
            CourseVisibility::Organization => match (user, self.organization_id) {
                (Some(user), Some(organization_id)) => OrganizationMembership::find_for(organization_id, user.id)
                    .await?
                    .is_some(),
                _ => false,
            },
        })
    }

    /// Whether the viewer may open the course page: listed courses, courses they are enrolled in,
    /// and courses they manage (so instructors can preview drafts).
    pub async fn is_viewable_by(&self, user: Option<&User>) -> laravel::Result<bool> {
        if self.is_listed_for(user).await? {
            return Ok(true);
        }

        let Some(user) = user else {
            return Ok(false);
        };

        Ok(Enrollment::has_access(user.id, self.id).await? || user.can(CoursePolicy::manage, self).await?)
    }
}

impl User {
    pub async fn organization_ids(&self) -> laravel::Result<Vec<i64>> {
        OrganizationMembership::query()
            .filter(OrganizationMembership::user_id.eq(self.id))
            .pluck(OrganizationMembership::organization_id)
            .await
    }
}
