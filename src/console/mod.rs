mod inspire;
mod openapi;

use laravel::schedule::{self, Schedule};

use crate::jobs::automations::{
    DispatchLearningEvents, DueDateReminders, OverdueScan, PurgeApiLogs, RetryDueWork, ScanInactivity,
};
use crate::jobs::commerce::ReleaseExpiredCouponHolds;
use crate::jobs::platform_admin::{PurgeRequestLogs, SendMessageDigests};
use crate::jobs::retention::PurgeExpiredData;

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();

    schedule.job(DispatchLearningEvents).every_minute();
    schedule.job(RetryDueWork).every_minute();
    schedule.job(ScanInactivity).daily_at("02:00");
    schedule.job(DueDateReminders).daily_at("07:00");
    schedule.job(PurgeExpiredData).daily_at("03:00");
    schedule.job(PurgeApiLogs).daily_at("03:15");
    schedule.job(OverdueScan).daily_at("07:30");
    schedule.job(ReleaseExpiredCouponHolds).hourly();
    schedule.job(SendMessageDigests).hourly();
    schedule.job(PurgeRequestLogs).daily_at("03:30");
}
