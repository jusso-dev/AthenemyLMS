use laravel::cookie::Cookie;
use laravel::http::{Next, Request, Response, middleware};
use laravel::prelude::*;

use crate::actions::commerce::affiliates;

/// Remembers an affiliate `?ref=CODE` for the attribution window. The latest valid referral wins;
/// the code is only checked against an affiliate at checkout.
#[middleware]
pub async fn capture_referral(request: Request, next: Next) -> Response {
    let code = request
        .uri()
        .query()
        .and_then(|query| {
            query
                .split('&')
                .filter_map(|pair| pair.split_once('='))
                .find(|(key, _)| *key == "ref")
                .map(|(_, value)| value.to_owned())
        })
        .filter(|code| affiliates::is_code(code))
        .map(|code| affiliates::normalize(&code));

    let response = next.run(request).await;

    match code {
        Some(code) => {
            response.with_cookie(Cookie::new(affiliates::COOKIE, code).max_age(affiliates::ATTRIBUTION_DAYS.days()))
        }
        None => response,
    }
}
