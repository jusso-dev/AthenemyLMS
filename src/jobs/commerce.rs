use laravel::queue::{Queueable, job};

use crate::actions::commerce::redemptions;

/// Gives back coupon uses held by checkouts that were abandoned without Stripe telling us.
#[derive(Queueable)]
pub struct ReleaseExpiredCouponHolds;

#[job(name = "commerce.release_expired_coupon_holds")]
impl ReleaseExpiredCouponHolds {
    async fn handle(self) -> laravel::Result<()> {
        redemptions::release_expired().await?;
        Ok(())
    }
}
