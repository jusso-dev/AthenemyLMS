use laravel::queue::{Queueable, job};

use crate::actions::{backups, bulk_import, messaging};
use crate::models::{BulkImport, CourseBackup};

/// Commits a previewed CSV import in chunks, updating its progress as it goes.
#[derive(Queueable)]
pub struct RunBulkImport {
    pub import_id: i64,
}

#[job(timeout = 30.minutes(), tries = 1)]
impl RunBulkImport {
    async fn handle(self) -> laravel::Result<()> {
        let mut import = BulkImport::find_or_fail(self.import_id).await?;
        if import.status != "queued" {
            return Ok(());
        }
        bulk_import::commit(&mut import).await
    }

    async fn failed(self, error: &laravel::Error) -> laravel::Result<()> {
        if let Some(mut import) = BulkImport::find(self.import_id).await? {
            laravel::model::update!(import {
                status: "failed",
                errors: serde_json::json!([{ "row": 0, "message": error.to_string() }]),
            })
            .await?;
        }
        Ok(())
    }
}

/// Builds a course backup archive or restores one, off the request thread.
#[derive(Queueable)]
pub struct RunCourseBackup {
    pub backup_id: i64,
}

#[job(timeout = 30.minutes(), tries = 1)]
impl RunCourseBackup {
    async fn handle(self) -> laravel::Result<()> {
        let backup = CourseBackup::find_or_fail(self.backup_id).await?;
        backups::process(backup).await
    }

    async fn failed(self, error: &laravel::Error) -> laravel::Result<()> {
        if let Some(mut backup) = CourseBackup::find(self.backup_id).await? {
            laravel::model::update!(backup {
                status: "failed",
                error: Some(error.to_string())
            })
            .await?;
        }
        Ok(())
    }
}

/// Hourly email digest of unread messages.
#[derive(Queueable)]
pub struct SendMessageDigests;

#[job]
impl SendMessageDigests {
    async fn handle(self) -> laravel::Result<()> {
        messaging::send_digests().await?;
        Ok(())
    }
}

/// Keeps request logs to a fortnight.
#[derive(Queueable)]
pub struct PurgeRequestLogs;

#[job]
impl PurgeRequestLogs {
    async fn handle(self) -> laravel::Result<()> {
        crate::actions::site_reports::purge_request_logs().await?;
        Ok(())
    }
}
