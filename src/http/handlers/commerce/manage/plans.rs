use laravel::db;
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::actions::audit;
use crate::actions::commerce::subscriptions;
use crate::http::handlers::commerce::manage::coupons::back;
use crate::http::handlers::commerce::manage::{authorize, cents};
use crate::models::{BillingInterval, Course, CourseStatus, SubscriptionPlan, SubscriptionPlanCourse, User};

#[laravel::input]
#[validate(authenticated)]
pub struct PlanForm {
    #[validate(required)]
    pub organization_id: i64,
    #[validate(required, max_length(160))]
    pub title: String,
    #[validate(max_length(2000))]
    pub description: Option<String>,
    #[validate(required, min_value(1))]
    pub price: Decimal,
    #[transform(lowercase)]
    #[validate(required, min_length(3), max_length(3))]
    pub currency: String,
    #[validate(required)]
    pub interval: BillingInterval,
    #[validate(required)]
    pub status: CourseStatus,
    #[serde(default)]
    pub all_courses: bool,
    #[serde(default)]
    pub course_ids: Vec<i64>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<PlanForm>,
) -> laravel::Result<Redirect> {
    let organization = authorize(&user, form.organization_id).await?;
    let courses = plan_courses(organization.id, &form).await?;
    let price_cents = cents(&form.price)?;
    let slug = unique_slug(organization.id, &form.title).await?;

    let plan = db::transaction(async |_| {
        let plan = create!(SubscriptionPlan {
            organization_id: organization.id,
            title: form.title.as_str(),
            slug: slug.as_str(),
            description: form.description.clone(),
            price_cents,
            currency: form.currency.as_str(),
            interval: form.interval,
            all_courses: form.all_courses,
            status: form.status,
        })
        .await?;
        sync_courses(plan.id, &courses).await?;

        Ok(plan)
    })
    .await?;
    audit::log(
        Some(organization.id),
        Some(user.id),
        "commerce.plan.created",
        "subscription_plan",
        plan.id,
        json!({ "title": plan.title }),
    )
    .await?;

    Ok(back(organization.id).with("status", format!("Plan {} created.", plan.title)))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
    Valid(form): Valid<PlanForm>,
) -> laravel::Result<Redirect> {
    let mut plan = SubscriptionPlan::find(id).await?.or_abort(404)?;
    let organization = authorize(&user, plan.organization_id).await?;
    let courses = plan_courses(organization.id, &form).await?;
    let price_cents = cents(&form.price)?;

    db::transaction(async |_| {
        update!(plan {
            title: form.title.as_str(),
            description: form.description.clone(),
            price_cents,
            currency: form.currency.as_str(),
            interval: form.interval,
            all_courses: form.all_courses,
            status: form.status,
        })
        .await?;
        sync_courses(plan.id, &courses).await
    })
    .await?;
    subscriptions::sync_plan(&plan).await?;
    audit::log(
        Some(organization.id),
        Some(user.id),
        "commerce.plan.updated",
        "subscription_plan",
        plan.id,
        json!({ "title": plan.title }),
    )
    .await?;

    Ok(back(organization.id).with(
        "status",
        format!("Plan {} updated. Existing subscribers keep their price.", plan.title),
    ))
}

async fn plan_courses(organization_id: i64, form: &PlanForm) -> laravel::Result<Vec<i64>> {
    if form.all_courses {
        return Ok(Vec::new());
    }
    if form.course_ids.is_empty() {
        invalid!(course_ids => "Pick the courses this plan unlocks, or choose every course.");
    }

    let owned = Course::query()
        .filter(Course::organization_id.eq(organization_id) & Course::id.is_in(form.course_ids.clone()))
        .pluck(Course::id)
        .await?;
    if form.course_ids.iter().any(|id| !owned.contains(id)) {
        invalid!(course_ids => "Pick courses from this organisation.");
    }

    Ok(owned)
}

async fn unique_slug(organization_id: i64, title: &str) -> laravel::Result<String> {
    let base = title.slug();
    let mut slug = base.clone();
    let mut suffix = 2;
    while SubscriptionPlan::query()
        .filter(SubscriptionPlan::organization_id.eq(organization_id) & SubscriptionPlan::slug.eq(slug.as_str()))
        .exists()
        .await?
    {
        slug = format!("{base}-{suffix}");
        suffix += 1;
    }

    Ok(slug)
}

async fn sync_courses(plan_id: i64, course_ids: &[i64]) -> laravel::Result<()> {
    SubscriptionPlanCourse::query()
        .filter(SubscriptionPlanCourse::subscription_plan_id.eq(plan_id))
        .delete()
        .await?;
    for course_id in course_ids {
        create!(SubscriptionPlanCourse {
            subscription_plan_id: plan_id,
            course_id: *course_id,
        })
        .await?;
    }

    Ok(())
}
