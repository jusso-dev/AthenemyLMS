use laravel::queue::{Queueable, job};

use crate::actions::retention;

/// Applies each organisation's data-retention period. Scheduled daily.
#[derive(Queueable)]
pub struct PurgeExpiredData;

#[job(name = "retention.purge_expired_data")]
impl PurgeExpiredData {
    async fn handle(self) -> laravel::Result<()> {
        let purged = retention::purge_expired().await?;
        tracing::info!(?purged, "Purged data past its retention period");

        Ok(())
    }
}
