use laravel::db;
use laravel::mail;
use laravel::model::update;
use serde_json::{Value, json};

use crate::actions::commerce::checkout::Product;
use crate::actions::enrollments;
use crate::actions::events::{self, NewEvent};
use crate::mail::commerce::PurchaseReceipt;
use crate::models::{CommerceCoupon, Payment, PaymentStatus, User};

/// Marks a pending purchase paid and grants access; replays are no-ops.
pub async fn fulfil(payment_id: i64, stripe_payment_id: Option<String>, raw_event: Value) -> laravel::Result<bool> {
    let fulfilled = db::transaction(async |_| {
        let Some(mut payment) = locked(payment_id).await? else {
            return Ok(false);
        };
        if !matches!(payment.status, PaymentStatus::Pending | PaymentStatus::Failed) {
            return Ok(false);
        }

        update!(payment {
            status: PaymentStatus::Paid,
            stripe_payment_id: stripe_payment_id.or(payment.stripe_payment_id.clone()),
            raw_event: Some(raw_event),
        })
        .await?;

        grant_access(&payment).await?;

        if let Some(coupon_id) = payment.coupon_id {
            update!(CommerceCoupon::query().filter(CommerceCoupon::id.eq(coupon_id)) { redemption_count += 1 }).await?;
        }

        let product = Product::for_payment(&payment).await?;
        events::record(NewEvent {
            kind: "payment.succeeded",
            organization_id: product.organization_id(),
            user_id: Some(payment.user_id),
            course_id: payment.course_id,
            payload: json!({
                "payment_id": payment.id,
                "amount_cents": payment.amount_cents,
                "currency": payment.currency,
                "product": product.title(),
                "bundle_id": payment.bundle_id,
            }),
            idempotency_key: Some(format!("payment.succeeded:{}", payment.id)),
        })
        .await?;

        Ok(true)
    })
    .await?;

    send_receipt(payment_id).await?;

    Ok(fulfilled)
}

/// Marks a pending purchase failed after an expired or declined checkout and records
/// `payment.failed` once per payment.
pub async fn fail(payment_id: i64) -> laravel::Result<()> {
    let changed =
        update!(Payment::query().filter(Payment::id.eq(payment_id) & Payment::status.eq(PaymentStatus::Pending)) {
            status: PaymentStatus::Failed,
        })
        .await?;
    if changed == 0 {
        return Ok(());
    }

    let payment = Payment::find_or_fail(payment_id).await?;
    let product = Product::for_payment(&payment).await?;
    events::record(NewEvent {
        kind: "payment.failed",
        organization_id: product.organization_id(),
        user_id: Some(payment.user_id),
        course_id: payment.course_id,
        payload: json!({
            "payment_id": payment.id,
            "amount_cents": payment.amount_cents,
            "currency": payment.currency,
            "product": product.title(),
            "bundle_id": payment.bundle_id,
        }),
        idempotency_key: Some(format!("payment.failed:{}", payment.id)),
    })
    .await
}

/// Queues the purchase receipt once; `receipt_sent_at` is claimed in the same transaction.
pub async fn send_receipt(payment_id: i64) -> laravel::Result<()> {
    db::transaction(async |_| {
        let claimed = update!(Payment::query().filter(
            Payment::id.eq(payment_id)
                & Payment::receipt_sent_at.is_null()
                & Payment::status.is_in([PaymentStatus::Paid, PaymentStatus::PartiallyRefunded])
        ) {
            receipt_sent_at: Some(laravel::now().timestamp()),
        })
        .await?;
        if claimed == 0 {
            return Ok(());
        }

        let payment = Payment::find_or_fail(payment_id).await?;
        let user = User::find_or_fail(payment.user_id).await?;
        let product = Product::for_payment(&payment).await?;
        let courses = product.courses().await?;

        mail::to(&user)
            .queue(PurchaseReceipt::new(&payment, &user, &product, &courses))
            .await?;

        Ok(())
    })
    .await
}

pub async fn locked(payment_id: i64) -> laravel::Result<Option<Payment>> {
    Payment::query()
        .filter(Payment::id.eq(payment_id))
        .lock_for_update()
        .first()
        .await
}

async fn grant_access(payment: &Payment) -> laravel::Result<()> {
    let user = User::find_or_fail(payment.user_id).await?;
    let product = Product::for_payment(payment).await?;

    for course in product.courses().await? {
        enrollments::enroll(&user, &course, "payment").await?;
    }

    Ok(())
}
