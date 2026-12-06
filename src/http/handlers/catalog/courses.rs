use laravel::auth::Auth;
use laravel::db::col;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::http::handlers::learning::outline::{self, OutlineSection};
use crate::models::{Course, CourseCategory, Enrollment, EnrollmentStatus, User};

pub const LEVELS: [&str; 3] = ["Beginner", "Intermediate", "Advanced"];

#[laravel::query]
#[derive(Serialize)]
pub struct CourseFilters {
    #[validate(max_length(100))]
    search: Option<String>,
    category: Option<String>,
    #[validate(one_of("Beginner", "Intermediate", "Advanced"))]
    level: Option<String>,
    #[validate(one_of("free", "paid"))]
    price: Option<String>,
}

#[derive(Serialize)]
struct CourseSummary {
    id: i64,
    title: String,
    slug: String,
    subtitle: Option<String>,
    thumbnail_url: Option<String>,
    price_cents: i32,
    currency: String,
    level: String,
    duration_minutes: i32,
    instructor: Option<InstructorSummary>,
}

#[derive(Serialize)]
struct InstructorSummary {
    name: String,
    bio: Option<String>,
    image_url: Option<String>,
}

#[derive(Serialize)]
struct CategoryOption {
    name: String,
    slug: String,
}

pub async fn index(auth: Auth<User>, Query(filters): Query<CourseFilters>) -> laravel::Result<Page> {
    let organization_ids = match auth.user().await? {
        Some(user) => user.organization_ids().await?,
        None => Vec::new(),
    };

    let category_ids = match &filters.category {
        Some(slug) => Some(
            CourseCategory::query()
                .filter(CourseCategory::slug.eq(slug.as_str()))
                .pluck(CourseCategory::id)
                .await?,
        ),
        None => None,
    };

    let courses = Course::query()
        .filter(Course::listed_for(&organization_ids))
        .filter(
            filters
                .search
                .as_deref()
                .map(|term| Course::title.contains(term) | Course::subtitle.contains(term)),
        )
        .filter(category_ids.map(|ids| Course::category_id.is_in(ids)))
        .filter(filters.level.as_deref().map(|level| Course::level.eq(level)))
        .filter(filters.price.as_deref().map(|price| match price {
            "free" => Course::price_cents.eq(0),
            _ => Course::price_cents.gt(0),
        }))
        .with(Course::instructor)
        .order_by(col("published_at").desc())
        .order_by(Course::id.desc())
        .paginate(12)
        .await?
        .appends(&filters)
        .map(|course| CourseSummary {
            instructor: Some(InstructorSummary {
                name: course.instructor.name.clone(),
                bio: None,
                image_url: None,
            }),
            id: course.id,
            title: course.title,
            slug: course.slug,
            subtitle: course.subtitle,
            thumbnail_url: course.thumbnail_url,
            price_cents: course.price_cents,
            currency: course.currency,
            level: course.level,
            duration_minutes: course.duration_minutes,
        });

    let categories = categories_in_use(&organization_ids).await?;

    Ok(inertia::render(
        "catalog/Index",
        props! { courses, filters, categories, levels => LEVELS },
    ))
}

#[derive(Serialize)]
struct CourseDetail {
    id: i64,
    title: String,
    slug: String,
    subtitle: Option<String>,
    description: Option<String>,
    thumbnail_url: Option<String>,
    price_cents: i32,
    currency: String,
    level: String,
    duration_minutes: i32,
    certificates_enabled: bool,
    self_enrollment: bool,
    requires_key: bool,
    category: Option<String>,
    instructor: InstructorSummary,
}

#[derive(Serialize)]
struct Viewer {
    signed_in: bool,
    enrollment_status: Option<EnrollmentStatus>,
}

pub async fn show(auth: Auth<User>, course: Course) -> laravel::Result<Page> {
    let user = auth.user().await?;
    if !course.is_viewable_by(user.as_ref()).await? {
        laravel::abort!(404);
    }

    let enrollment = match &user {
        Some(user) => Enrollment::find_for(user.id, course.id).await?,
        None => None,
    };
    let sections: Vec<OutlineSection> = outline::for_course(&course, &[]).await?;
    let lesson_count = outline::lessons(&sections).count();
    let category = match course.category_id {
        Some(id) => CourseCategory::find(id).await?.map(|category| category.name),
        None => None,
    };
    let instructor = User::find_or_fail(course.instructor_id).await?;

    let detail = CourseDetail {
        requires_key: course.has_enrollment_key(),
        instructor: InstructorSummary {
            name: instructor.name,
            bio: instructor.bio,
            image_url: instructor.image_url,
        },
        category,
        id: course.id,
        title: course.title,
        slug: course.slug,
        subtitle: course.subtitle,
        description: course.description,
        thumbnail_url: course.thumbnail_url,
        price_cents: course.price_cents,
        currency: course.currency,
        level: course.level,
        duration_minutes: course.duration_minutes,
        certificates_enabled: course.certificates_enabled,
        self_enrollment: course.self_enrollment,
    };
    let viewer = Viewer {
        signed_in: user.is_some(),
        enrollment_status: enrollment.map(|enrollment| enrollment.status),
    };

    Ok(inertia::render(
        "catalog/Show",
        props! { course => detail, sections, lesson_count, viewer },
    ))
}

async fn categories_in_use(organization_ids: &[i64]) -> laravel::Result<Vec<CategoryOption>> {
    let listed = Course::query()
        .filter(Course::listed_for(organization_ids))
        .select_column(Course::category_id);

    CourseCategory::query()
        .filter(CourseCategory::id.is_in(listed))
        .order_by(CourseCategory::name)
        .order_by(CourseCategory::slug)
        .get()
        .await
        .map(|categories| {
            categories
                .into_iter()
                .map(|category| CategoryOption {
                    name: category.name,
                    slug: category.slug,
                })
                .collect()
        })
}
