use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;

use crate::actions::developer::webhooks;
use crate::jobs::automations::DeliverWebhook;
use crate::models::{User, WebhookDelivery, WebhookEndpoint};
use crate::support::developer::organizations;

/// Replays a delivery: same payload and event id, fresh signature, new retry budget.
pub async fn replay(Authenticated(user): Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    let mut delivery = WebhookDelivery::find(id).await?.or_abort(404)?;
    let endpoint = WebhookEndpoint::find_or_fail(delivery.webhook_endpoint_id).await?;
    organizations::ensure_manages(&user, endpoint.organization_id, organizations::DEVELOPER).await?;

    if delivery.status == "sending" {
        inertia::flash("toast", "That delivery is being sent right now.")?;
        return Ok(Redirect::to(format!("/dashboard/developer/webhooks/{}", endpoint.id)));
    }

    webhooks::replay(&user, &mut delivery, endpoint.organization_id).await?;
    DeliverWebhook {
        delivery_id: delivery.id,
    }
    .dispatch()
    .await?;
    inertia::flash("toast", "Delivery queued for replay.")?;

    Ok(Redirect::to(format!("/dashboard/developer/webhooks/{}", endpoint.id)))
}
