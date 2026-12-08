use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{CommerceCoupon, CouponRedemption, Payment, RedemptionStatus};

/// How long an unpaid checkout may hold a coupon use; matches Stripe's default session expiry.
pub const HOLD_HOURS: i64 = 24;

/// Holds one use of the payment's coupon. The coupon row is locked so concurrent checkouts are
/// serialised and `redemption_count + reserved_count` can never exceed `max_redemptions`.
/// Must run inside the transaction that created the payment.
pub async fn reserve(payment: &Payment) -> laravel::Result<()> {
    let Some(coupon_id) = payment.coupon_id else {
        return Ok(());
    };

    let Some(coupon) = CommerceCoupon::query()
        .filter(CommerceCoupon::id.eq(coupon_id))
        .lock_for_update()
        .first()
        .await?
    else {
        invalid!(coupon_code => "That coupon code is not valid.");
    };
    if let Some(reason) = coupon.unavailable_reason(laravel::now().timestamp()) {
        invalid!(coupon_code => reason);
    }

    update!(CommerceCoupon::query().filter(CommerceCoupon::id.eq(coupon_id)) { reserved_count += 1 }).await?;
    create!(CouponRedemption {
        coupon_id,
        payment_id: payment.id,
        user_id: payment.user_id,
        status: RedemptionStatus::Pending,
        expires_at: (laravel::now() + HOLD_HOURS.hours()).timestamp(),
    })
    .await?;

    Ok(())
}

/// Turns the payment's held use into a redemption. Payments from before reservations existed
/// (no hold row) still count once.
pub async fn confirm(payment: &Payment) -> laravel::Result<()> {
    let Some(coupon_id) = payment.coupon_id else {
        return Ok(());
    };

    match transition(payment.id, &[RedemptionStatus::Pending], RedemptionStatus::Confirmed).await? {
        Some(RedemptionStatus::Pending) => {
            update!(CommerceCoupon::query().filter(CommerceCoupon::id.eq(coupon_id)) {
                redemption_count += 1,
                reserved_count -= 1,
            })
            .await?;
        }
        Some(RedemptionStatus::Released) => {
            transition(payment.id, &[RedemptionStatus::Released], RedemptionStatus::Confirmed).await?;
            update!(CommerceCoupon::query().filter(CommerceCoupon::id.eq(coupon_id)) { redemption_count += 1 }).await?;
        }
        Some(RedemptionStatus::Confirmed) => {}
        None => {
            update!(CommerceCoupon::query().filter(CommerceCoupon::id.eq(coupon_id)) { redemption_count += 1 }).await?;
        }
    }

    Ok(())
}

/// Gives a held use back after a failed, cancelled, or expired checkout. Idempotent.
pub async fn release(payment_id: i64) -> laravel::Result<()> {
    db::transaction(async |_| {
        let Some(redemption) = CouponRedemption::query()
            .filter(CouponRedemption::payment_id.eq(payment_id))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(());
        };
        if redemption.status != RedemptionStatus::Pending {
            return Ok(());
        }

        let mut redemption = redemption;
        update!(redemption {
            status: RedemptionStatus::Released
        })
        .await?;
        update!(CommerceCoupon::query().filter(CommerceCoupon::id.eq(redemption.coupon_id)) { reserved_count -= 1 })
            .await?;

        Ok(())
    })
    .await
}

/// Releases holds whose checkout outlived [`HOLD_HOURS`] without paying, failing their payments.
pub async fn release_expired() -> laravel::Result<usize> {
    let expired = CouponRedemption::query()
        .filter(CouponRedemption::status.eq(RedemptionStatus::Pending))
        .filter(CouponRedemption::expires_at.le(laravel::now()))
        .pluck(CouponRedemption::payment_id)
        .await?;

    for payment_id in &expired {
        crate::actions::commerce::payments::fail(*payment_id).await?;
    }

    Ok(expired.len())
}

/// Locks the payment's redemption and moves it to `to` when it is in one of `from`, returning the
/// status it had (or `None` when there is no redemption row).
async fn transition(
    payment_id: i64,
    from: &[RedemptionStatus],
    to: RedemptionStatus,
) -> laravel::Result<Option<RedemptionStatus>> {
    let Some(mut redemption) = CouponRedemption::query()
        .filter(CouponRedemption::payment_id.eq(payment_id))
        .lock_for_update()
        .first()
        .await?
    else {
        return Ok(None);
    };
    let previous = redemption.status;
    if from.contains(&previous) {
        update!(redemption { status: to }).await?;
    }

    Ok(Some(previous))
}
