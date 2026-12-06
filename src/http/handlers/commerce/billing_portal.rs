use laravel::config::Section;
use laravel::inertia::{self, HttpResponse};
use laravel::prelude::*;

use crate::actions::commerce::{checkout, stripe};
use crate::config::stripe::Stripe;
use crate::models::User;

pub async fn store(Authenticated(user): Authenticated<User>, config: Section<Stripe>) -> laravel::Result<HttpResponse> {
    if config.secret_key().is_none() {
        laravel::abort!(503, "Payments are not configured.");
    }

    let customer = checkout::customer_for(&config, &user).await?;
    let return_url = format!("{}/dashboard/billing", laravel::config().app.url.trim_end_matches('/'));
    let url = stripe::create_portal_session(&config, &customer, return_url).await?;

    inertia::location(url)
}
