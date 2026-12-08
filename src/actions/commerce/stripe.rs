use hmac::{Hmac, KeyInit, Mac};
use laravel::http::client::{self, PendingRequest};
use serde::Deserialize;
use serde_json::Value;
use sha2::Sha256;

use crate::config::stripe::Stripe;
use crate::models::User;

pub const SIGNATURE_TOLERANCE_SECONDS: i64 = 300;

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum SignatureError {
    #[error("the Stripe-Signature header is malformed")]
    Malformed,
    #[error("the Stripe webhook timestamp is outside the tolerance")]
    Expired,
    #[error("no Stripe webhook signature matches the payload")]
    Mismatch,
}

#[derive(Debug, Deserialize)]
pub struct Event {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub created: i64,
    pub data: EventData,
}

#[derive(Debug, Deserialize)]
pub struct EventData {
    pub object: Value,
}

impl Event {
    pub fn object(&self) -> &Value {
        &self.data.object
    }

    pub fn summary(&self) -> Value {
        serde_json::json!({ "id": self.id, "type": self.kind, "created": self.created })
    }
}

/// Verifies a `Stripe-Signature` header (`t=..,v1=..`) against the raw payload.
pub fn verify_signature(payload: &[u8], header: &str, secret: &str, now: i64) -> Result<(), SignatureError> {
    let mut timestamp = None;
    let mut signatures = Vec::new();

    for part in header.split(',') {
        match part.trim().split_once('=') {
            Some(("t", value)) => timestamp = value.parse::<i64>().ok(),
            Some(("v1", value)) => signatures.extend(hex::decode(value).ok()),
            _ => {}
        }
    }

    let timestamp = timestamp.ok_or(SignatureError::Malformed)?;
    if signatures.is_empty() {
        return Err(SignatureError::Malformed);
    }
    if (now - timestamp).abs() > SIGNATURE_TOLERANCE_SECONDS {
        return Err(SignatureError::Expired);
    }

    let expected = signer(payload, secret, timestamp);
    signatures
        .iter()
        .any(|signature| expected.clone().verify_slice(signature).is_ok())
        .then_some(())
        .ok_or(SignatureError::Mismatch)
}

/// Builds a `Stripe-Signature` header value, as Stripe would send it.
pub fn sign(payload: &[u8], secret: &str, timestamp: i64) -> String {
    let digest = signer(payload, secret, timestamp).finalize().into_bytes();

    format!("t={timestamp},v1={}", hex::encode(digest))
}

fn signer(payload: &[u8], secret: &str, timestamp: i64) -> Hmac<Sha256> {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC accepts keys of any length");
    mac.update(timestamp.to_string().as_bytes());
    mac.update(b".");
    mac.update(payload);
    mac
}

#[derive(Deserialize)]
struct Created {
    id: String,
    #[serde(default)]
    url: Option<String>,
}

pub struct CheckoutSession {
    pub id: String,
    pub url: String,
}

pub struct NewCheckoutSession<'a> {
    pub customer: &'a str,
    pub payment_id: i64,
    pub user_id: i64,
    pub product: (&'static str, i64),
    pub name: &'a str,
    pub description: Option<&'a str>,
    pub unit_amount: i32,
    pub add_on: Option<(&'a str, i32)>,
    pub currency: &'a str,
    pub success_url: String,
    pub cancel_url: String,
}

pub struct NewSubscriptionSession<'a> {
    pub customer: &'a str,
    pub subscription_id: i64,
    pub user_id: i64,
    pub plan_id: i64,
    pub name: &'a str,
    pub unit_amount: i32,
    pub interval: &'a str,
    pub currency: &'a str,
    pub success_url: String,
    pub cancel_url: String,
}

pub async fn create_customer(stripe: &Stripe, user: &User) -> laravel::Result<String> {
    let created: Created = api(stripe)?
        .post("/v1/customers")
        .header("idempotency-key", format!("customer-{}", user.id))
        .form(vec![
            ("email", user.email.clone()),
            ("name", user.name.clone()),
            ("metadata[user_id]", user.id.to_string()),
        ])
        .await?
        .json()?;

    Ok(created.id)
}

pub async fn create_checkout_session(
    stripe: &Stripe,
    session: NewCheckoutSession<'_>,
) -> laravel::Result<CheckoutSession> {
    let (product_key, product_id) = session.product;
    let mut form = vec![
        ("mode", "payment".to_owned()),
        ("customer", session.customer.to_owned()),
        ("client_reference_id", session.payment_id.to_string()),
        ("success_url", session.success_url),
        ("cancel_url", session.cancel_url),
        ("metadata[payment_id]", session.payment_id.to_string()),
        ("metadata[user_id]", session.user_id.to_string()),
        (product_metadata_key(product_key), product_id.to_string()),
        (
            "payment_intent_data[metadata][payment_id]",
            session.payment_id.to_string(),
        ),
        ("line_items[0][quantity]", "1".to_owned()),
        ("line_items[0][price_data][currency]", session.currency.to_owned()),
        (
            "line_items[0][price_data][unit_amount]",
            session.unit_amount.to_string(),
        ),
        ("line_items[0][price_data][product_data][name]", session.name.to_owned()),
    ];
    if let Some(description) = session.description.filter(|text| !text.is_empty()) {
        form.push((
            "line_items[0][price_data][product_data][description]",
            description.to_owned(),
        ));
    }
    if let Some((name, amount)) = session.add_on {
        form.extend([
            ("line_items[1][quantity]", "1".to_owned()),
            ("line_items[1][price_data][currency]", session.currency.to_owned()),
            ("line_items[1][price_data][unit_amount]", amount.to_string()),
            ("line_items[1][price_data][product_data][name]", name.to_owned()),
        ]);
    }

    let created: Created = api(stripe)?
        .post("/v1/checkout/sessions")
        .header("idempotency-key", format!("checkout-{}", session.payment_id))
        .form(form)
        .await?
        .json()?;

    let url = created
        .url
        .ok_or_else(|| laravel::Error::msg("Stripe returned a checkout session without a URL"))?;

    Ok(CheckoutSession { id: created.id, url })
}

pub async fn create_subscription_session(
    stripe: &Stripe,
    session: NewSubscriptionSession<'_>,
) -> laravel::Result<CheckoutSession> {
    let subscription_id = session.subscription_id.to_string();
    let form = vec![
        ("mode", "subscription".to_owned()),
        ("customer", session.customer.to_owned()),
        ("client_reference_id", subscription_id.clone()),
        ("success_url", session.success_url),
        ("cancel_url", session.cancel_url),
        ("metadata[subscription_id]", subscription_id.clone()),
        ("metadata[user_id]", session.user_id.to_string()),
        ("metadata[plan_id]", session.plan_id.to_string()),
        ("subscription_data[metadata][subscription_id]", subscription_id),
        ("line_items[0][quantity]", "1".to_owned()),
        ("line_items[0][price_data][currency]", session.currency.to_owned()),
        (
            "line_items[0][price_data][unit_amount]",
            session.unit_amount.to_string(),
        ),
        (
            "line_items[0][price_data][recurring][interval]",
            session.interval.to_owned(),
        ),
        ("line_items[0][price_data][product_data][name]", session.name.to_owned()),
    ];

    let created: Created = api(stripe)?
        .post("/v1/checkout/sessions")
        .header(
            "idempotency-key",
            format!("subscription-checkout-{}", session.subscription_id),
        )
        .form(form)
        .await?
        .json()?;

    let url = created
        .url
        .ok_or_else(|| laravel::Error::msg("Stripe returned a checkout session without a URL"))?;

    Ok(CheckoutSession { id: created.id, url })
}

pub async fn create_portal_session(stripe: &Stripe, customer: &str, return_url: String) -> laravel::Result<String> {
    let created: Created = api(stripe)?
        .post("/v1/billing_portal/sessions")
        .form(vec![("customer", customer.to_owned()), ("return_url", return_url)])
        .await?
        .json()?;

    created
        .url
        .ok_or_else(|| laravel::Error::msg("Stripe returned a portal session without a URL"))
}

pub async fn create_refund(
    stripe: &Stripe,
    payment_intent: &str,
    amount_cents: i32,
    idempotency_key: String,
) -> laravel::Result<()> {
    api(stripe)?
        .post("/v1/refunds")
        .header("idempotency-key", idempotency_key)
        .form(vec![
            ("payment_intent", payment_intent.to_owned()),
            ("amount", amount_cents.to_string()),
        ])
        .await?;

    Ok(())
}

fn api(stripe: &Stripe) -> laravel::Result<PendingRequest> {
    let key = stripe
        .secret_key()
        .ok_or_else(|| laravel::abort_with(503, "Payments are not configured."))?;

    Ok(client::base_url(&stripe.api_base).token(key).ensure_successful())
}

fn product_metadata_key(product: &str) -> &'static str {
    match product {
        "bundle" => "metadata[bundle_id]",
        _ => "metadata[course_id]",
    }
}
