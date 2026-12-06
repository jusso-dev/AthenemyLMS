use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{Course, Payment, PaymentStatus, User};

#[derive(Serialize)]
struct PaymentRow {
    id: i64,
    amount_cents: i32,
    discount_cents: i32,
    refunded_amount_cents: i32,
    currency: String,
    status: PaymentStatus,
    created_at: laravel::time::Timestamp,
    course: Option<CourseSummary>,
}

#[derive(Serialize)]
struct CourseSummary {
    title: String,
    slug: String,
}

pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let payments: Vec<PaymentRow> = Payment::query()
        .filter(Payment::user_id.eq(user.id))
        .with(Payment::course)
        .latest(Payment::created_at)
        .order_by(Payment::id.desc())
        .limit(100)
        .get()
        .await?
        .into_iter()
        .map(|payment| {
            let course: Option<&Course> = payment.course.as_ref();
            PaymentRow {
                id: payment.id,
                amount_cents: payment.amount_cents,
                discount_cents: payment.discount_cents,
                refunded_amount_cents: payment.refunded_amount_cents,
                currency: payment.currency.clone(),
                status: payment.status,
                created_at: payment.created_at,
                course: course.map(|course| CourseSummary {
                    title: course.title.clone(),
                    slug: course.slug.clone(),
                }),
            }
        })
        .collect();
    let has_customer = user.stripe_customer_id.is_some();

    Ok(inertia::render("admin/Billing", props! { payments, has_customer }))
}
