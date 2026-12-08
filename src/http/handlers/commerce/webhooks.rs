use laravel::config::Section;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::commerce::{stripe, webhooks};
use crate::config::stripe::Stripe;

pub async fn store(config: Section<Stripe>, request: Request) -> laravel::Result<Json<serde_json::Value>> {
    let Some(secret) = config.webhook_secret() else {
        laravel::abort!(503, "Payment processing is not configured.");
    };
    let payload = request.content().or_abort(400)?;
    let header = request.header("stripe-signature").or_abort(400)?;

    if let Err(error) = stripe::verify_signature(payload, header, secret, laravel::now().timestamp().as_second()) {
        laravel::abort!(400, "{error}");
    }

    let event: stripe::Event = serde_json::from_slice(payload).map_err(|_| laravel::abort(400))?;
    webhooks::handle(&event).await?;

    Ok(Json(json!({ "received": true })))
}
