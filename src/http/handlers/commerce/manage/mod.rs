pub mod affiliates;
pub mod bundles;
pub mod coupons;
pub mod funnels;
pub mod plans;
pub mod refunds;

use std::collections::HashMap;

use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::actions::commerce::{affiliates as affiliate_sales, checkout};
use crate::actions::confirmations;
use crate::models::{
    CommerceCoupon, CommercePolicy, Course, CourseBundle, CourseBundleItem, CourseFunnel, Organization,
    OrganizationMembership, OrganizationRole, Payment, PaymentStatus, SubscriptionPlan, SubscriptionPlanCourse, User,
};

#[laravel::query]
pub struct PaymentFilters {
    pub organization: Option<i64>,
    pub status: Option<PaymentStatus>,
    pub search: Option<String>,
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u32,
}

#[derive(Serialize)]
struct OrganizationOption {
    id: i64,
    name: String,
    slug: String,
}

#[derive(Serialize, db::FromRow)]
struct Revenue {
    currency: String,
    payments: i64,
    gross_cents: i64,
    refunded_cents: i64,
    net_cents: i64,
}

#[derive(Serialize)]
struct PaymentRow {
    id: i64,
    customer: String,
    email: String,
    product: String,
    status: PaymentStatus,
    amount_cents: i32,
    discount_cents: i32,
    refunded_amount_cents: i32,
    currency: String,
    dispute_status: Option<String>,
    created_at: laravel::time::Timestamp,
    refundable: bool,
}

#[derive(Serialize)]
struct BundleRow {
    #[serde(flatten)]
    bundle: CourseBundle,
    course_ids: Vec<i64>,
}

#[derive(Serialize)]
struct PlanRow {
    #[serde(flatten)]
    plan: SubscriptionPlan,
    course_ids: Vec<i64>,
    subscribers: i64,
}

#[derive(Serialize)]
struct CourseOption {
    id: i64,
    title: String,
    price_cents: i32,
    currency: String,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<PaymentFilters>,
) -> laravel::Result<Page> {
    let organizations = manageable_organizations(&user).await?;
    laravel::abort_if(organizations.is_empty(), 403)?;

    let organization = filters
        .organization
        .and_then(|id| organizations.iter().find(|organization| organization.id == id))
        .unwrap_or(&organizations[0])
        .clone();

    let courses = Course::query()
        .filter(Course::organization_id.eq(organization.id))
        .order_by(Course::title.asc())
        .get()
        .await?;
    let bundles = CourseBundle::query()
        .filter(CourseBundle::organization_id.eq(organization.id))
        .order_by(CourseBundle::updated_at.desc())
        .get()
        .await?;
    let coupons = CommerceCoupon::query()
        .filter(CommerceCoupon::organization_id.eq(organization.id))
        .order_by(CommerceCoupon::updated_at.desc())
        .get()
        .await?;

    let course_ids: Vec<i64> = courses.iter().map(|course| course.id).collect();
    let funnels = CourseFunnel::query()
        .filter(CourseFunnel::course_id.is_in(course_ids))
        .get()
        .await?;
    let course_titles: HashMap<i64, String> = courses.iter().map(|course| (course.id, course.title.clone())).collect();
    let bundle_titles: HashMap<i64, String> = bundles.iter().map(|bundle| (bundle.id, bundle.title.clone())).collect();
    let payments = payments_for(&organization, &filters)
        .await?
        .map(|payment| payment_row(payment, &course_titles, &bundle_titles));

    Ok(inertia::render(
        "commerce/Index",
        props! {
            organizations => organizations
                .iter()
                .map(|organization| OrganizationOption {
                    id: organization.id,
                    name: organization.name.clone(),
                    slug: organization.slug.clone(),
                })
                .collect::<Vec<_>>(),
            organization => OrganizationOption {
                id: organization.id,
                name: organization.name.clone(),
                slug: organization.slug.clone(),
            },
            revenue => revenue(organization.id).await?,
            payments,
            filters => serde_json::json!({ "status": filters.status, "search": filters.search }),
            coupons,
            bundles => bundle_rows(bundles).await?,
            courses => courses
                .into_iter()
                .map(|course| CourseOption { id: course.id, title: course.title, price_cents: course.price_cents, currency: course.currency })
                .collect::<Vec<_>>(),
            payments_available => checkout::payments_available(),
            plans => plan_rows(organization.id).await?,
            affiliates => affiliate_sales::report(organization.id).await?,
            funnels,
            email_settings => serde_json::json!({
                "enrollment_emails_enabled": organization.enrollment_emails_enabled,
                "automation_sends_welcome": confirmations::automation_sends_welcome(organization.id).await?,
            }),
            app_url => laravel::config().app.url.trim_end_matches('/').to_owned(),
        },
    ))
}

async fn plan_rows(organization_id: i64) -> laravel::Result<Vec<PlanRow>> {
    let plans = SubscriptionPlan::query()
        .filter(SubscriptionPlan::organization_id.eq(organization_id))
        .order_by(SubscriptionPlan::created_at.desc())
        .get()
        .await?;

    let mut rows = Vec::with_capacity(plans.len());
    for plan in plans {
        let plan_id = plan.id;
        let course_ids = SubscriptionPlanCourse::query()
            .filter(SubscriptionPlanCourse::subscription_plan_id.eq(plan_id))
            .pluck(SubscriptionPlanCourse::course_id)
            .await?;
        let subscribers = db::query!(
            "SELECT COUNT(*) FROM subscriptions
             WHERE subscription_plan_id = {plan_id} AND status IN ('active', 'trialing', 'past_due')"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
        rows.push(PlanRow {
            plan,
            course_ids,
            subscribers,
        });
    }

    Ok(rows)
}

/// Resolves an organisation the user may manage commerce for; others look missing.
pub(crate) async fn authorize(user: &User, organization_id: i64) -> laravel::Result<Organization> {
    let organization = Organization::find(organization_id).await?.or_abort(404)?;
    laravel::abort_unless(user.can(CommercePolicy::manage, &organization).await?, 404)?;

    Ok(organization)
}

async fn manageable_organizations(user: &User) -> laravel::Result<Vec<Organization>> {
    if user.is_admin() {
        return Organization::query().order_by(Organization::name.asc()).get().await;
    }

    let ids = OrganizationMembership::query()
        .filter(
            OrganizationMembership::user_id.eq(user.id)
                & OrganizationMembership::role.is_in([OrganizationRole::Owner, OrganizationRole::Admin]),
        )
        .pluck(OrganizationMembership::organization_id)
        .await?;

    Organization::query()
        .filter(Organization::id.is_in(ids))
        .order_by(Organization::name.asc())
        .get()
        .await
}

async fn payments_for(
    organization: &Organization,
    filters: &PaymentFilters,
) -> laravel::Result<laravel::pagination::Paginator<Payment>> {
    let organization_id = organization.id;
    let mut query = Payment::query()
        .filter(Payment::status.ne(PaymentStatus::Pending))
        .filter(
            Payment::course_id.is_in(
                Course::query()
                    .filter(Course::organization_id.eq(organization_id))
                    .select_column(Course::id),
            ) | Payment::bundle_id.is_in(
                CourseBundle::query()
                    .filter(CourseBundle::organization_id.eq(organization_id))
                    .select_column(CourseBundle::id),
            ) | Payment::subscription_id.is_in(
                crate::models::Subscription::query()
                    .filter(
                        crate::models::Subscription::subscription_plan_id.is_in(
                            SubscriptionPlan::query()
                                .filter(SubscriptionPlan::organization_id.eq(organization_id))
                                .select_column(SubscriptionPlan::id),
                        ),
                    )
                    .select_column(crate::models::Subscription::id),
            ),
        )
        .with(Payment::user)
        .order_by(Payment::created_at.desc())
        .order_by(Payment::id.desc());

    if let Some(status) = filters.status {
        query = query.filter(Payment::status.eq(status));
    }
    if let Some(search) = filters
        .search
        .as_deref()
        .map(str::trim)
        .filter(|search| !search.is_empty())
    {
        query = query.filter(
            Payment::user_id.is_in(
                User::query()
                    .filter(User::email.contains(search) | User::name.contains(search))
                    .select_column(User::id),
            ),
        );
    }

    query.paginate(25).await
}

fn payment_row(payment: Payment, courses: &HashMap<i64, String>, bundles: &HashMap<i64, String>) -> PaymentRow {
    let product = payment
        .course_id
        .and_then(|id| courses.get(&id))
        .or_else(|| payment.bundle_id.and_then(|id| bundles.get(&id)))
        .cloned()
        .or_else(|| payment.subscription_id.map(|_| "Subscription invoice".to_owned()))
        .unwrap_or_default();
    let refundable = matches!(payment.status, PaymentStatus::Paid | PaymentStatus::PartiallyRefunded)
        && payment.stripe_payment_id.is_some()
        && payment.refunded_amount_cents < payment.amount_cents;
    let user: &User = &payment.user;

    PaymentRow {
        id: payment.id,
        customer: user.name.clone(),
        email: user.email.clone(),
        product,
        status: payment.status,
        amount_cents: payment.amount_cents,
        discount_cents: payment.discount_cents,
        refunded_amount_cents: payment.refunded_amount_cents,
        currency: payment.currency.clone(),
        dispute_status: payment.dispute_status.clone(),
        created_at: payment.created_at,
        refundable,
    }
}

async fn revenue(organization_id: i64) -> laravel::Result<Vec<Revenue>> {
    db::query!(
        "SELECT p.currency,
                COUNT(*)::bigint AS payments,
                COALESCE(SUM(p.amount_cents), 0)::bigint AS gross_cents,
                COALESCE(SUM(p.refunded_amount_cents), 0)::bigint AS refunded_cents,
                COALESCE(SUM(p.amount_cents - p.refunded_amount_cents), 0)::bigint AS net_cents
         FROM payments p
         LEFT JOIN courses c ON c.id = p.course_id
         LEFT JOIN course_bundles b ON b.id = p.bundle_id
         LEFT JOIN subscriptions s ON s.id = p.subscription_id
         LEFT JOIN subscription_plans sp ON sp.id = s.subscription_plan_id
         WHERE COALESCE(c.organization_id, b.organization_id, sp.organization_id) = {organization_id}
           AND p.status IN ('paid', 'partially_refunded', 'refunded', 'disputed')
         GROUP BY p.currency
         ORDER BY p.currency"
    )
    .select_as::<Revenue>()
    .await
}

async fn bundle_rows(bundles: Vec<CourseBundle>) -> laravel::Result<Vec<BundleRow>> {
    let ids: Vec<i64> = bundles.iter().map(|bundle| bundle.id).collect();
    let items = CourseBundleItem::query()
        .filter(CourseBundleItem::course_bundle_id.is_in(ids))
        .order_by(CourseBundleItem::position.asc())
        .get()
        .await?;

    Ok(bundles
        .into_iter()
        .map(|bundle| BundleRow {
            course_ids: items
                .iter()
                .filter(|item| item.course_bundle_id == bundle.id)
                .map(|item| item.course_id)
                .collect(),
            bundle,
        })
        .collect())
}

/// Converts a major-unit price like `49.90` to cents.
pub(crate) fn cents(amount: &laravel::numeric::Decimal) -> laravel::Result<i32> {
    (amount.clone() * laravel::numeric::Decimal::from(100))
        .round(0)
        .to_i64()
        .and_then(|cents| i32::try_from(cents).ok())
        .ok_or_else(|| laravel::abort(422))
}
