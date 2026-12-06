pub mod achievements;

use laravel::event::{Event, listener};

use crate::events::ExampleEvent;

#[listener]
pub async fn handle_example(event: Event<ExampleEvent>) {
    tracing::info!(id = event.id, "Example event received");
}

/// Remembers when the scheduler last ran a task, for the site health dashboard.
#[listener]
pub async fn record_scheduler_heartbeat(
    _event: Event<laravel::schedule::events::ScheduledTaskFinished>,
) -> laravel::Result<()> {
    crate::actions::site_reports::scheduler_ran().await
}
