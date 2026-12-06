use laravel::db::seeder;
use laravel::model::create;

use crate::models::{
    BillingInterval, CommerceCoupon, Course, CourseBundle, CourseBundleItem, CourseFunnel, CourseSection, CourseStatus,
    DiscountType, Lesson, Organization, SubscriptionPlan, User,
};

/// A welcome coupon and a starter bundle for the `academy` organisation, when it exists.
#[seeder]
pub async fn commerce() -> laravel::Result<()> {
    let Some(academy) = Organization::query()
        .filter(Organization::slug.eq("academy"))
        .first()
        .await?
    else {
        return Ok(());
    };

    if CommerceCoupon::find_code(academy.id, "WELCOME20").await?.is_none() {
        create!(CommerceCoupon {
            organization_id: academy.id,
            code: "WELCOME20",
            discount_type: DiscountType::Percent,
            percent_off: 20,
            currency: "usd",
            active: true,
        })
        .await?;
    }

    let exists = CourseBundle::query()
        .filter(CourseBundle::organization_id.eq(academy.id) & CourseBundle::slug.eq("starter-bundle"))
        .exists()
        .await?;
    let courses = Course::query()
        .filter(Course::organization_id.eq(academy.id) & Course::status.eq(CourseStatus::Published))
        .order_by(Course::id.asc())
        .limit(3)
        .get()
        .await?;
    if !exists && !courses.is_empty() {
        starter_bundle(&academy, &courses).await?;
    }

    growth_demo(&academy).await
}

async fn starter_bundle(academy: &Organization, courses: &[Course]) -> laravel::Result<()> {
    let list_price: i32 = courses.iter().map(|course| course.price_cents).sum();
    let bundle = create!(CourseBundle {
        organization_id: academy.id,
        title: "Starter bundle",
        slug: "starter-bundle",
        description: "Our most popular courses, together for less.",
        price_cents: (list_price * 3 / 4).max(1900),
        currency: courses[0].currency.as_str(),
        status: CourseStatus::Published,
    })
    .await?;
    for (position, course) in courses.iter().enumerate() {
        create!(CourseBundleItem {
            course_bundle_id: bundle.id,
            course_id: course.id,
            position: position as i32,
        })
        .await?;
    }

    Ok(())
}

/// A paid add-on with an order bump from Data Literacy, and an all-access monthly plan.
async fn growth_demo(academy: &Organization) -> laravel::Result<()> {
    let Some(main) = Course::first_where(Course::slug.eq("data-literacy-for-managers")).await? else {
        return Ok(());
    };
    let add_on = match Course::first_where(Course::slug.eq("dashboards-in-a-day")).await? {
        Some(existing) => existing,
        None => add_on_course(academy, main.instructor_id).await?,
    };

    if CourseFunnel::for_course(main.id).await?.is_none() {
        create!(CourseFunnel {
            course_id: main.id,
            bump_course_id: Some(add_on.id),
            bump_price_cents: Some(1500),
            bump_headline: "Add Dashboards in a Day",
        })
        .await?;
    }

    let has_plan = SubscriptionPlan::query()
        .filter(SubscriptionPlan::organization_id.eq(academy.id) & SubscriptionPlan::slug.eq("academy-all-access"))
        .exists()
        .await?;
    if !has_plan {
        create!(SubscriptionPlan {
            organization_id: academy.id,
            title: "Academy All Access",
            slug: "academy-all-access",
            description: "Every published academy course while you subscribe.",
            price_cents: 1900,
            currency: "usd",
            interval: BillingInterval::Month,
            all_courses: true,
            status: CourseStatus::Published,
        })
        .await?;
    }

    Ok(())
}

async fn add_on_course(academy: &Organization, instructor_id: i64) -> laravel::Result<Course> {
    let instructor = User::find_or_fail(instructor_id).await?;
    let course = create!(Course {
        instructor: &instructor,
        organization_id: Some(academy.id),
        title: "Dashboards in a Day",
        slug: "dashboards-in-a-day",
        subtitle: "Turn a spreadsheet into a dashboard your team reads.",
        description: "A focused workshop companion to Data Literacy for Managers.",
        price_cents: 2900,
        currency: "usd",
        status: CourseStatus::Published,
        published_at: laravel::now(),
        duration_minutes: 30,
    })
    .await?;
    let section = create!(CourseSection {
        course: &course,
        title: "Build it",
    })
    .await?;
    create!(Lesson {
        section: &section,
        title: "Pick three numbers",
        slug: "pick-three-numbers",
        content: "Choose the three numbers your team checks every week, and why.",
        duration_minutes: 30,
        preview: true,
    })
    .await?;

    Ok(course)
}
