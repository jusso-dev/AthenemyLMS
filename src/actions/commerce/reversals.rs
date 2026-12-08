use laravel::OrAbort;
use laravel::db;
use laravel::model::update;
use serde_json::{Value, json};

use crate::actions::commerce::checkout::{self, Product};
use crate::actions::commerce::payments;
use crate::actions::events::{self, NewEvent};
use crate::models::{Course, Enrollment, EnrollmentStatus, Payment, PaymentStatus};

const TERMINAL_DISPUTES: [&str; 3] = ["won", "lost", "warning_closed"];
const SUSPENDING_DISPUTES: [&str; 3] = ["needs_response", "under_review", "lost"];

pub enum Reversal {
    /// `refunded_total` is the cumulative amount refunded on the charge.
    Refund { refunded_total: i32 },
    Dispute {
        id: String,
        status: String,
        amount: i32,
        created: i64,
    },
}

#[derive(Debug, thiserror::Error)]
pub enum ReversalError {
    #[error("the reversal currency does not match the payment")]
    CurrencyMismatch,
    #[error("the reversal amount exceeds the payment")]
    AmountMismatch,
}

/// Applies a refund or dispute to a paid purchase, suspending or restoring course access.
pub async fn apply(
    payment_id: i64,
    currency: &str,
    reversal: Reversal,
    raw_event: Value,
    idempotency_key: String,
) -> laravel::Result<()> {
    db::transaction(async |_| {
        let mut payment = payments::locked(payment_id).await?.or_abort(404)?;
        if !payment.currency.eq_ignore_ascii_case(currency) {
            return Err(laravel::Error::new(422, ReversalError::CurrencyMismatch));
        }
        if payment.status == PaymentStatus::Pending || payment.status == PaymentStatus::Failed {
            return Ok(());
        }

        let mut refunded = payment.refunded_amount_cents;
        let mut dispute_id = payment.stripe_dispute_id.clone();
        let mut dispute_status = payment.dispute_status.clone();
        let mut dispute_created = payment.dispute_event_created;
        let is_refund = matches!(reversal, Reversal::Refund { .. });

        match reversal {
            Reversal::Refund { refunded_total } => {
                if refunded_total > payment.amount_cents || refunded_total < 0 {
                    return Err(laravel::Error::new(422, ReversalError::AmountMismatch));
                }
                refunded = refunded.max(refunded_total);
            }
            Reversal::Dispute {
                id,
                status,
                amount,
                created,
            } => {
                if amount > payment.amount_cents {
                    return Err(laravel::Error::new(422, ReversalError::AmountMismatch));
                }
                if created < dispute_created {
                    return Ok(());
                }
                let settled = dispute_status
                    .as_deref()
                    .is_some_and(|current| TERMINAL_DISPUTES.contains(&current));
                if dispute_id.as_deref() == Some(id.as_str())
                    && settled
                    && dispute_status.as_deref() != Some(status.as_str())
                {
                    return Ok(());
                }
                dispute_id = Some(id);
                dispute_status = Some(status);
                dispute_created = created;
            }
        }

        let status = status_for(payment.amount_cents, refunded, dispute_status.as_deref());
        let was_disputed = payment.status == PaymentStatus::Disputed;
        let product = Product::for_payment(&payment).await?;
        let courses = if payment.subscription_id.is_some() {
            Vec::new()
        } else {
            checkout::payment_courses(&payment).await?
        };
        let suspended = match status {
            PaymentStatus::Refunded => revoke(&payment, &courses, EnrollmentStatus::Refunded).await?,
            PaymentStatus::Disputed => revoke(&payment, &courses, EnrollmentStatus::Suspended).await?,
            _ if was_disputed => restore(&payment, &courses).await?,
            _ => payment.suspended_enrollment_status.clone(),
        };

        update!(payment {
            status,
            refunded_amount_cents: refunded,
            stripe_dispute_id: dispute_id,
            dispute_status: dispute_status.clone(),
            dispute_event_created: dispute_created,
            suspended_enrollment_status: suspended,
            raw_event: Some(raw_event),
        })
        .await?;

        events::record(NewEvent {
            kind: if is_refund {
                "payment.refunded"
            } else {
                "payment.disputed"
            },
            organization_id: product.organization_id(),
            user_id: Some(payment.user_id),
            course_id: payment.course_id,
            payload: json!({
                "payment_id": payment.id,
                "status": status,
                "refunded_amount_cents": refunded,
                "dispute_status": dispute_status,
            }),
            idempotency_key: Some(idempotency_key),
        })
        .await?;

        Ok(())
    })
    .await
}

/// Refunds are keyed by cumulative amount so a local refund and Stripe's event record once.
pub fn refund_key(payment_id: i64, refunded_total: i32) -> String {
    format!("payment.refunded:{payment_id}:{refunded_total}")
}

pub fn status_for(amount_cents: i32, refunded_cents: i32, dispute_status: Option<&str>) -> PaymentStatus {
    if refunded_cents >= amount_cents {
        PaymentStatus::Refunded
    } else if dispute_status.is_some_and(|status| SUSPENDING_DISPUTES.contains(&status)) {
        PaymentStatus::Disputed
    } else if refunded_cents > 0 {
        PaymentStatus::PartiallyRefunded
    } else {
        PaymentStatus::Paid
    }
}

/// Removes access the purchase granted, unless another live purchase still grants it.
async fn revoke(payment: &Payment, courses: &[Course], target: EnrollmentStatus) -> laravel::Result<Option<String>> {
    let mut suspended = payment.suspended_enrollment_status.clone();

    for course in courses {
        let Some(mut enrollment) = Enrollment::find_for(payment.user_id, course.id).await? else {
            continue;
        };

        if enrollment.status.grants_access() {
            suspended = Some(status_name(enrollment.status));
            if !other_purchase_grants(payment, course.id).await? {
                update!(enrollment { status: target }).await?;
            }
        } else if enrollment.status == EnrollmentStatus::Suspended && target == EnrollmentStatus::Refunded {
            update!(enrollment { status: target }).await?;
        }
    }

    Ok(suspended)
}

/// Restores access a dispute suspended; manual cancellations are never undone.
async fn restore(payment: &Payment, courses: &[Course]) -> laravel::Result<Option<String>> {
    for course in courses {
        let Some(mut enrollment) = Enrollment::find_for(payment.user_id, course.id).await? else {
            continue;
        };
        if enrollment.status != EnrollmentStatus::Suspended {
            continue;
        }

        let was_completed = payment.suspended_enrollment_status.as_deref() == Some("completed") && courses.len() == 1;
        let restored = if was_completed || enrollment.completed_at.is_some() {
            EnrollmentStatus::Completed
        } else {
            EnrollmentStatus::Active
        };
        update!(enrollment { status: restored }).await?;
    }

    Ok(None)
}

async fn other_purchase_grants(payment: &Payment, course_id: i64) -> laravel::Result<bool> {
    let (payment_id, user_id) = (payment.id, payment.user_id);
    let paid = [PaymentStatus::Paid, PaymentStatus::PartiallyRefunded].map(status_name);
    let (paid, partially) = (&paid[0], &paid[1]);

    let count = db::query!(
        "SELECT COUNT(*) FROM payments p
         WHERE p.id <> {payment_id} AND p.user_id = {user_id} AND p.status IN ({paid}, {partially})
           AND (p.course_id = {course_id} OR p.bump_course_id = {course_id}
                OR p.bundle_id IN (SELECT course_bundle_id FROM course_bundle_items WHERE course_id = {course_id}))"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);

    Ok(count > 0)
}

fn status_name(status: impl serde::Serialize) -> String {
    serde_json::to_value(status)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default()
}
