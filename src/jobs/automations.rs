use laravel::prelude::*;
use laravel::queue::{self, Attempt, Queueable, job};

use crate::actions::automations::{fanout, runs, scans};
use crate::actions::developer::webhooks;

/// Claims undispatched learning events, fans them out to automation runs and webhook deliveries,
/// and queues those. Scheduled every minute and dispatched after each recorded event.
#[derive(Queueable)]
pub struct DispatchLearningEvents;

#[job(name = "automations.dispatch_learning_events", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl DispatchLearningEvents {
    async fn handle(self) -> laravel::Result<()> {
        loop {
            let result = fanout::dispatch_pending(100).await?;
            if !result.runs.is_empty() {
                queue::bulk(result.runs.into_iter().map(|run_id| RunAutomation { run_id })).await?;
            }
            if !result.deliveries.is_empty() {
                queue::bulk(
                    result
                        .deliveries
                        .into_iter()
                        .map(|delivery_id| DeliverWebhook { delivery_id }),
                )
                .await?;
            }
            if result.events < 100 {
                break;
            }
        }

        Ok(())
    }
}

/// Picks up runs and deliveries whose retry time has arrived, or whose worker stopped mid-attempt.
#[derive(Queueable)]
pub struct RetryDueWork;

#[job(name = "automations.retry_due_work")]
impl RetryDueWork {
    async fn handle(self) -> laravel::Result<()> {
        let runs = runs::due(200).await?;
        if !runs.is_empty() {
            queue::bulk(runs.into_iter().map(|run_id| RunAutomation { run_id })).await?;
        }

        let deliveries = webhooks::due(200).await?;
        if !deliveries.is_empty() {
            queue::bulk(deliveries.into_iter().map(|delivery_id| DeliverWebhook { delivery_id })).await?;
        }

        Ok(())
    }
}

/// Executes one attempt of an automation run. A retryable failure releases the job back onto the
/// queue after the run's backoff; [`RetryDueWork`] is the backstop if a worker loses the job.
#[derive(Queueable)]
pub struct RunAutomation {
    pub run_id: i64,
}

#[job(
    name = "automations.run",
    tries = 5,
    backoff = [30.seconds(), 2.minutes()]
)]
impl RunAutomation {
    async fn handle(self, attempt: &Attempt) -> laravel::Result<()> {
        if let Some(delay) = runs::execute(self.run_id).await? {
            attempt.release(delay.seconds());
        }
        Ok(())
    }
}

/// Makes one signed attempt to deliver a webhook. A retryable failure releases the job back onto
/// the queue after the delivery's backoff; [`RetryDueWork`] is the backstop.
#[derive(Queueable)]
pub struct DeliverWebhook {
    pub delivery_id: i64,
}

#[job(
    name = "developer.deliver_webhook",
    timeout = 30.seconds(),
    tries = 8,
    backoff = [1.minutes(), 4.minutes()]
)]
impl DeliverWebhook {
    async fn handle(self, attempt: &Attempt) -> laravel::Result<()> {
        if let Some(delay) = webhooks::deliver(self.delivery_id).await? {
            attempt.release(delay.seconds());
        }
        Ok(())
    }
}

/// Deletes API request logs older than 30 days and expired idempotency records.
#[derive(Queueable)]
pub struct PurgeApiLogs;

#[job(name = "developer.purge_api_logs")]
impl PurgeApiLogs {
    async fn handle(self) -> laravel::Result<()> {
        crate::actions::developer::api_logs::purge().await?;
        Ok(())
    }
}

/// Daily scan recording `learner.inactive` events for learners idle past a rule's threshold.
#[derive(Queueable)]
pub struct ScanInactivity;

#[job(name = "automations.scan_inactivity")]
impl ScanInactivity {
    async fn handle(self) -> laravel::Result<()> {
        if scans::inactivity().await? > 0 {
            DispatchLearningEvents.dispatch().await?;
        }
        Ok(())
    }
}

/// Daily scan recording `enrollment.due_soon` events for enrolments approaching their due date.
#[derive(Queueable)]
pub struct DueDateReminders;

#[job(name = "automations.due_date_reminders")]
impl DueDateReminders {
    async fn handle(self) -> laravel::Result<()> {
        if scans::due_dates().await? > 0 {
            DispatchLearningEvents.dispatch().await?;
        }
        Ok(())
    }
}

/// Daily scan recording one `course.overdue` event per learner, course, and day past the due date.
#[derive(Queueable)]
pub struct OverdueScan;

#[job(name = "automations.overdue_scan")]
impl OverdueScan {
    async fn handle(self) -> laravel::Result<()> {
        if scans::overdue().await? > 0 {
            DispatchLearningEvents.dispatch().await?;
        }
        Ok(())
    }
}
