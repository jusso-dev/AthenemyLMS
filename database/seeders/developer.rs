use laravel::db::seeder;
use laravel::model::create;
use serde_json::json;

use crate::models::{AutomationRule, Organization};

/// Sample automation for the `academy` organisation: welcome email on enrolment.
#[seeder]
pub async fn developer() -> laravel::Result<()> {
    let Some(academy) = Organization::query()
        .filter(Organization::slug.eq("academy"))
        .first()
        .await?
    else {
        return Ok(());
    };

    let exists = AutomationRule::query()
        .filter(AutomationRule::organization_id.eq(academy.id))
        .filter(AutomationRule::event_type.eq("enrollment.created"))
        .filter(AutomationRule::action_type.eq("send_email"))
        .exists()
        .await?;
    if exists {
        return Ok(());
    }

    create!(AutomationRule {
        organization_id: academy.id,
        name: "Welcome new learners",
        event_type: "enrollment.created",
        action_type: "send_email",
        enabled: true,
        config: json!({ "template": "welcome" }),
    })
    .await?;

    Ok(())
}
