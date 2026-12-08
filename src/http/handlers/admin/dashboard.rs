use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{
    AdminPolicy, AuditLog, Course, CourseStatus, Enrollment, Organization, Payment, PaymentStatus, User,
};

#[derive(Serialize)]
struct PlatformStats {
    users: u64,
    suspended_users: u64,
    organizations: u64,
    courses: u64,
    published_courses: u64,
    enrollments: u64,
    paid_payments: u64,
    revenue_cents: i64,
}

pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(AdminPolicy::administer, ()).await?;

    let stats = stats().await?;
    let audit_logs = AuditLog::query()
        .with(AuditLog::actor)
        .latest(AuditLog::created_at)
        .order_by(AuditLog::id.desc())
        .limit(15)
        .get()
        .await?;
    let recent_users = User::query()
        .latest(User::created_at)
        .order_by(User::id.desc())
        .limit(5)
        .get()
        .await?;

    Ok(inertia::render(
        "admin/Dashboard",
        props! { stats, audit_logs, recent_users },
    ))
}

async fn stats() -> laravel::Result<PlatformStats> {
    let paid = [PaymentStatus::Paid, PaymentStatus::PartiallyRefunded];

    Ok(PlatformStats {
        users: User::query().count().await?,
        suspended_users: User::query().filter(User::suspended_at.is_not_null()).count().await?,
        organizations: Organization::query().count().await?,
        courses: Course::query().count().await?,
        published_courses: Course::query().filter(Course::status.eq(CourseStatus::Published)).count().await?,
        enrollments: Enrollment::query().count().await?,
        paid_payments: Payment::query().filter(Payment::status.is_in(paid)).count().await?,
        revenue_cents: laravel::db::query!(
            "SELECT COALESCE(SUM(amount_cents - refunded_amount_cents), 0)::bigint FROM payments WHERE status IN ('paid', 'partially_refunded')"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0),
    })
}
