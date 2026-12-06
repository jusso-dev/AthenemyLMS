use laravel::auth::Authorizable;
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
