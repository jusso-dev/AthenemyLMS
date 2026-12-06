use laravel::db::seeder;
use laravel::model::create;

use crate::models::{CommerceCoupon, Course, CourseBundle, CourseBundleItem, CourseStatus, DiscountType, Organization};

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
    if exists || courses.is_empty() {
        return Ok(());
    }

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
