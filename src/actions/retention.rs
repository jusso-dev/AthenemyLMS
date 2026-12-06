use laravel::time::{Dates, ToSpan};

use crate::models::{AuditLog, LearningEvent, NotificationDelivery, OrganizationPrivacySettings};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Purged {
    pub audit_logs: u64,
    pub learning_events: u64,
    pub notification_deliveries: u64,
}

/// Deletes audit logs, learning events and notification deliveries older than each organisation's
/// `data_retention_days`. Organisations without a retention period keep everything.
pub async fn purge_expired() -> laravel::Result<Purged> {
    let settings = OrganizationPrivacySettings::query()
        .filter(OrganizationPrivacySettings::data_retention_days.is_not_null())
        .get()
        .await?;

    let mut purged = Purged::default();
    for setting in settings {
        let Some(days) = setting.data_retention_days.filter(|days| *days > 0) else {
            continue;
        };
        let organization_id = setting.organization_id;
        let cutoff = laravel::now().minus(i64::from(days).days()).timestamp();

        purged.audit_logs += AuditLog::query()
            .filter(AuditLog::organization_id.eq(organization_id) & AuditLog::created_at.lt(cutoff))
            .delete()
            .await?;
        purged.learning_events += LearningEvent::query()
            .filter(LearningEvent::organization_id.eq(organization_id) & LearningEvent::created_at.lt(cutoff))
            .delete()
            .await?;
        purged.notification_deliveries += NotificationDelivery::query()
            .filter(
                NotificationDelivery::organization_id.eq(organization_id) & NotificationDelivery::created_at.lt(cutoff),
            )
            .delete()
            .await?;
    }

    Ok(purged)
}
