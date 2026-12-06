use laravel::db::Condition;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::{Timestamp, civil::Date};
use laravel::validation::{ValidatesRequest, invalid};
use serde::Serialize;
use serde_json::json;

use super::{curriculum, start_of_day};
use crate::actions::authoring::{self, lifecycle, readiness};
use crate::models::{
    Course, CourseAuthoringPolicy, CourseCategory, CourseLifecycleEvent, CourseStatus, CourseVisibility, Organization,
    OrganizationMembership, OrganizationRole, User,
};

#[laravel::input]
pub struct CourseDetails {
    #[validate(required, min_length(3), max_length(255))]
    pub title: String,
    #[validate(max_length(140), regex(r"\A[a-z0-9]+(?:-[a-z0-9]+)*\z").message("Use lowercase letters, numbers, and single dashes."))]
    pub slug: Option<String>,
    #[validate(max_length(100))]
    pub short_name: Option<String>,
    #[validate(max_length(255))]
    pub subtitle: Option<String>,
    #[validate(max_length(20000))]
    pub description: Option<String>,
    #[validate(required, one_of("Beginner", "Intermediate", "Advanced", "All levels"))]
    pub level: String,
    #[validate(decimal(0, 2), min_value(0), max_value(100000))]
    pub price: Option<Decimal>,
    #[validate(required, one_of("usd", "aud", "nzd", "eur", "gbp", "cad"))]
    pub currency: String,
    #[validate(exists(CourseCategory::id))]
    pub category_id: Option<i64>,
    #[validate(exists(Organization::id))]
    pub organization_id: Option<i64>,
    pub visibility: CourseVisibility,
    #[validate(required, one_of("topics", "weekly", "single_activity"))]
    pub format: String,
    pub starts_on: Option<Date>,
    pub ends_on: Option<Date>,
    #[validate(url, max_length(2048))]
    pub thumbnail_url: Option<String>,
    #[validate(max_length(100))]
    pub enrollment_key: Option<String>,
    #[serde(default)]
    pub self_enrollment: bool,
    #[serde(default)]
    pub certificates_enabled: bool,
    #[serde(default)]
    pub completion_tracking: bool,
}

impl ValidatesRequest for CourseDetails {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        let Some(user) = request.user::<User>().await? else {
            return Ok(false);
        };

        if request.route("course").is_some() {
            let course: Course = request.model("course").await?;
            user.authorize(CourseAuthoringPolicy::manage, &course).await?;
            return Ok(true);
        }

        user.can(CourseAuthoringPolicy::create, ()).await
    }
}

#[laravel::query]
#[derive(Serialize)]
pub struct CourseFilters {
    pub status: Option<CourseStatus>,
    #[default]
    #[validate(max_length(100))]
    pub q: String,
}

#[derive(Serialize)]
struct CourseRow {
    id: i64,
    title: String,
    slug: String,
    status: CourseStatus,
    visibility: CourseVisibility,
    organization: Option<String>,
    instructor: String,
    price_cents: i32,
    currency: String,
    enrollments: u64,
    source_template_id: Option<String>,
    updated_at: Timestamp,
}

#[derive(Serialize)]
struct StatusCounts {
    all: u64,
    draft: u64,
    published: u64,
    archived: u64,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<CourseFilters>,
) -> laravel::Result<Page> {
    user.authorize(CourseAuthoringPolicy::create, ()).await?;

    let scope = manageable_by(&user).await?;
    let search = Some(filters.q.trim()).filter(|q| !q.is_empty());
    let base = || {
        Course::query()
            .filter(scope.clone())
            .filter(search.map(|q| Course::title.contains(q) | Course::slug.contains(q)))
    };

    let counts = StatusCounts {
        all: base().count().await?,
        draft: base().filter(Course::status.eq(CourseStatus::Draft)).count().await?,
        published: base()
            .filter(Course::status.eq(CourseStatus::Published))
            .count()
            .await?,
        archived: base().filter(Course::status.eq(CourseStatus::Archived)).count().await?,
    };

    let courses = base()
        .filter(filters.status.map(|status| Course::status.eq(status)))
        .with((Course::organization, Course::instructor))
        .with_count(Course::enrollments)
        .order_by(Course::updated_at.desc())
        .order_by(Course::id.desc())
        .paginate(20)
        .await?
        .map(|course| CourseRow {
            id: course.id,
            organization: course
                .organization
                .as_ref()
                .map(|organization| organization.name.clone()),
            instructor: course.instructor.name.clone(),
            enrollments: course.enrollments.count(),
            title: course.title,
            slug: course.slug,
            status: course.status,
            visibility: course.visibility,
            price_cents: course.price_cents,
            currency: course.currency,
            source_template_id: course.source_template_id,
            updated_at: course.updated_at,
        });

    Ok(inertia::render(
        "authoring/Courses/Index",
        props! { courses, filters, counts },
    ))
}

pub async fn create(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(CourseAuthoringPolicy::create, ()).await?;

    let organizations = authoring::authorable_organizations(&user).await?;
    let categories = categories_for(&organizations).await?;

    Ok(inertia::render(
        "authoring/Courses/Create",
        props! { organizations, categories },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<CourseDetails>,
) -> laravel::Result<Redirect> {
    authoring::ensure_can_author_for(&user, input.organization_id).await?;
    ensure_category_fits(input.category_id, input.organization_id).await?;
    let (starts_at, ends_at) = schedule(&input)?;

    let slug = match input.slug.as_deref() {
        Some(slug) => {
            ensure_slug_free(slug, None).await?;
            slug.to_owned()
        }
        None => authoring::unique_course_slug(&input.title).await?,
    };

    let course = create!(Course {
        instructor_id: user.id,
        organization_id: input.organization_id,
        category_id: input.category_id,
        title: input.title.trim(),
        slug: &slug,
        short_name: input.short_name.clone(),
        subtitle: input.subtitle.clone(),
        description: input.description.clone(),
        level: &input.level,
        price_cents: cents(input.price.as_ref())?,
        currency: &input.currency,
        visibility: input.visibility,
        format: &input.format,
        starts_at,
        ends_at,
        thumbnail_url: input.thumbnail_url.clone(),
        enrollment_key: input.enrollment_key.clone(),
        self_enrollment: input.self_enrollment,
        certificates_enabled: input.certificates_enabled,
        completion_tracking: input.completion_tracking,
        status: CourseStatus::Draft,
    })
    .await?;

    lifecycle::record(&course, &user, "created", None, Some(CourseStatus::Draft), json!({})).await?;
    inertia::flash(
        "toast",
        "Course created. Add sections and lessons to build the outline.",
    )?;

    Ok(redirect!(curriculum::show, &course))
}

pub async fn edit(Authenticated(user): Authenticated<User>, course: Course) -> laravel::Result<Page> {
    user.authorize(CourseAuthoringPolicy::manage, &course).await?;

    let mut organizations = authoring::authorable_organizations(&user).await?;
    if let Some(current) = course.organization_id
        && !organizations.iter().any(|organization| organization.id == current)
    {
        let organization = Organization::find_or_fail(current).await?;
        organizations.push(authoring::OrganizationOption {
            id: organization.id,
            name: organization.name,
        });
    }

    let categories = categories_for(&organizations).await?;
    let readiness = readiness::evaluate(&course).await?;
    let deletion_blocker = lifecycle::deletion_blocker(&course).await?;
    let enrollment_key = course.enrollment_key.clone();
    let history = CourseLifecycleEvent::query()
        .filter(CourseLifecycleEvent::course_id.eq(course.id))
        .latest(CourseLifecycleEvent::created_at)
        .order_by(CourseLifecycleEvent::id.desc())
        .limit(10)
        .get()
        .await?;

    let template_update = match course.source_template_id.as_deref() {
        Some(id) => crate::models::CourseTemplate::find(id.to_owned())
            .await?
            .map(|template| template.version)
            .filter(|version| course.source_template_version.is_none_or(|current| *version > current)),
        None => None,
    };
    let cohorts = match course.organization_id {
        Some(organization_id) => cohort_options(organization_id).await?,
        None => Vec::new(),
    };

    Ok(inertia::render(
        "authoring/Courses/Edit",
        props! {
            course, enrollment_key, organizations, categories, readiness, deletion_blocker, history,
            template_update, cohorts,
        },
    ))
}

#[derive(serde::Serialize, laravel::db::FromRow)]
struct CohortOption {
    id: i64,
    name: String,
}

async fn cohort_options(organization_id: i64) -> laravel::Result<Vec<CohortOption>> {
    laravel::db::query!(
        "SELECT ch.id, ch.name || ' (' || c.title || ')' AS name
         FROM cohorts ch JOIN courses c ON c.id = ch.course_id
         WHERE ch.organization_id = {organization_id} OR c.organization_id = {organization_id}
         ORDER BY ch.name, ch.id"
    )
    .select_as::<CohortOption>()
    .await
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut course: Course,
    Valid(input): Valid<CourseDetails>,
) -> laravel::Result<Redirect> {
    if input.organization_id != course.organization_id {
        authoring::ensure_can_author_for(&user, input.organization_id).await?;
        if !user.is_admin() && course.instructor_id != user.id {
            invalid!(organization_id => "Only the course owner or a site admin can move it to another organisation.");
        }
    }
    ensure_category_fits(input.category_id, input.organization_id).await?;
    let (starts_at, ends_at) = schedule(&input)?;

    let slug = input.slug.clone().unwrap_or_else(|| course.slug.clone());
    if slug != course.slug {
        ensure_slug_free(&slug, Some(course.id)).await?;
    }

    update!(course {
        organization_id: input.organization_id,
        category_id: input.category_id,
        title: input.title.trim(),
        slug: &slug,
        short_name: input.short_name.clone(),
        subtitle: input.subtitle.clone(),
        description: input.description.clone(),
        level: &input.level,
        price_cents: cents(input.price.as_ref())?,
        currency: &input.currency,
        visibility: input.visibility,
        format: &input.format,
        starts_at,
        ends_at,
        thumbnail_url: input.thumbnail_url.clone(),
        enrollment_key: input.enrollment_key.clone(),
        self_enrollment: input.self_enrollment,
        certificates_enabled: input.certificates_enabled,
        completion_tracking: input.completion_tracking,
    })
    .await?;

    inertia::flash("toast", "Course settings saved.")?;

    Ok(redirect!(edit, &course))
}

#[laravel::input]
#[validate(authenticated)]
pub struct DeleteCourse {
    #[validate(required)]
    pub confirm_title: String,
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Valid(input): Valid<DeleteCourse>,
) -> laravel::Result<Redirect> {
    user.authorize(CourseAuthoringPolicy::manage, &course).await?;

    if input.confirm_title.trim() != course.title {
        invalid!(confirm_title => "Type the course title exactly to confirm deletion.");
    }
    if let Some(reason) = lifecycle::deletion_blocker(&course).await? {
        invalid!(confirm_title => reason);
    }

    lifecycle::delete(course, &user).await?;
    inertia::flash("toast", "Course deleted.")?;

    Ok(redirect!(index))
}

/// Courses the user may manage: everything for admins, otherwise their own and their teaching orgs'.
async fn manageable_by(user: &User) -> laravel::Result<Option<Condition>> {
    if user.is_admin() {
        return Ok(None);
    }

    let organization_ids = OrganizationMembership::query()
        .filter(OrganizationMembership::user_id.eq(user.id))
        .filter(OrganizationMembership::role.is_in([
            OrganizationRole::Owner,
            OrganizationRole::Admin,
            OrganizationRole::Instructor,
        ]))
        .pluck(OrganizationMembership::organization_id)
        .await?;

    Ok(Some(
        Course::instructor_id.eq(user.id) | Course::organization_id.is_in(organization_ids),
    ))
}

#[derive(Serialize)]
struct CategoryOption {
    id: i64,
    name: String,
    organization_id: Option<i64>,
}

async fn categories_for(organizations: &[authoring::OrganizationOption]) -> laravel::Result<Vec<CategoryOption>> {
    let ids: Vec<i64> = organizations.iter().map(|organization| organization.id).collect();

    Ok(CourseCategory::query()
        .filter(CourseCategory::organization_id.is_null() | CourseCategory::organization_id.is_in(ids))
        .order_by(CourseCategory::position)
        .order_by(CourseCategory::name)
        .get()
        .await?
        .into_iter()
        .map(|category| CategoryOption {
            id: category.id,
            name: category.name,
            organization_id: category.organization_id,
        })
        .collect())
}

async fn ensure_category_fits(category_id: Option<i64>, organization_id: Option<i64>) -> laravel::Result<()> {
    let Some(category_id) = category_id else {
        return Ok(());
    };

    let category = CourseCategory::find_or_fail(category_id).await?;
    if category.organization_id.is_some() && category.organization_id != organization_id {
        invalid!(category_id => "Choose a category from the course's organisation.");
    }

    Ok(())
}

async fn ensure_slug_free(slug: &str, ignore: Option<i64>) -> laravel::Result<()> {
    let taken = Course::query()
        .filter(Course::slug.eq(slug))
        .filter(ignore.map(|id| Course::id.ne(id)))
        .exists()
        .await?;

    if taken {
        invalid!(slug => "Another course already uses this URL.");
    }

    Ok(())
}

fn schedule(input: &CourseDetails) -> laravel::Result<(Option<Timestamp>, Option<Timestamp>)> {
    if let (Some(starts), Some(ends)) = (input.starts_on, input.ends_on)
        && ends < starts
    {
        invalid!(ends_on => "The end date must be on or after the start date.");
    }

    Ok((start_of_day(input.starts_on)?, start_of_day(input.ends_on)?))
}

fn cents(price: Option<&Decimal>) -> laravel::Result<i32> {
    let Some(price) = price else {
        return Ok(0);
    };

    let cents = (price * &Decimal::from(100_i64)).round(0).to_i64().unwrap_or(0);

    Ok(i32::try_from(cents).unwrap_or(0))
}
